//! `eui-android`：Android JNI 薄层（cdylib，产物 `libeui_android.so`）。
//!
//! Kotlin 壳（`android-rust/`）通过 `System.loadLibrary("eui_android")` 调用本库；
//! 本库负责「网络实例 + FFI host + Android VPN 聚合/通知桥 + 本地 HTTP 控制面」。
//!
//! 命名约定：Kotlin 侧 `object NativeBridge`（包 `com.easytier.eui`）`external fun` 一一对应，
//! 方法名即 `Java_com_easytier_eui_NativeBridge_<method>`。
//!
//! 线程/内存规则（对齐 `06-android.md` §3）：JNI 函数短小、低频、捕获 panic 转错误串返回，
//! 不跨 JNI 边界抛 unwind；字符串经 `env` 复制，不持有 JVM 引用。

mod adapter;
mod http_runtime;
mod jni_bridge;
mod vpn;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use eui_et::models::{LogQuery, PeerQuery};
use eui_et::EtFacade;
use eui_et_ffi::FfiAdapter;
use http_runtime::{HttpRuntimeConfig, ManagedHttp, ANDROID_HTTP_PORT};
use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jint, jlong, jstring};
use jni::JNIEnv;
use serde_json::Value;

use adapter::{AndroidFfiAdapter, VpnBridge};

/// 进程内单例 facade（Android 恒 FFI 后端）。
static FACADE: OnceLock<Arc<EtFacade>> = OnceLock::new();

/// Kotlin `configurePaths(filesDir, externalFilesDir)` 注入的 Android 布局根目录。
static ANDROID_PATHS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

/// 当前运行的本地 HTTP 控制面（同端口重启通过重启句柄替换）。
static HTTP_RUNTIME: Mutex<Option<ManagedHttp>> = Mutex::new(None);

/// 后置启动线程每进程仅执行一次（对齐 Python `_post_setup` 的 `services.start_all` + STUN）。
static POST_AUTOSTART_ONCE: OnceLock<()> = OnceLock::new();
static POST_STUN_ONCE: OnceLock<()> = OnceLock::new();

/// 由 frontendDir 推导 Android `Layout`：
/// `frontendDir` 为 `<filesDir>/frontend`，`filesDir` 下放 `data/`、`libs/`、`frontend/`，
/// `externalFilesDir` 下放 `config/`、`logs/`（对齐 `PlatformPaths` Android 分支）。
fn layout_for_android(
    frontend_dir: &str,
    override_paths: Option<(&Path, &Path)>,
) -> eui_config::Layout {
    let (data_root, external_root) = match override_paths {
        Some((d, e)) => (d.to_path_buf(), e.to_path_buf()),
        None => {
            let front = Path::new(frontend_dir);
            let files_dir = front
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf();
            let external = std::env::var_os("ANDROID_EXTERNAL_DIR")
                .filter(|v| !v.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| files_dir.clone());
            (files_dir, external)
        }
    };
    eui_config::Layout::android(data_root, external_root)
}

fn stored_layout() -> Option<Layout> {
    let (data, external) = ANDROID_PATHS.get()?;
    Some(Layout::android(data.clone(), external.clone()))
}

fn configure_android_paths(data_dir: &str, external_dir: &str) -> Result<(), CoreError> {
    let data = PathBuf::from(data_dir);
    let external = PathBuf::from(external_dir);
    if data.as_os_str().is_empty() || external.as_os_str().is_empty() {
        return Err(CoreError::ProfileInvalid(
            "dataDir/externalDir must not be empty".into(),
        ));
    }
    if ANDROID_PATHS.get().is_some() {
        return Ok(());
    }
    let _ = ANDROID_PATHS.set((data, external));
    Ok(())
}

// ── 纯逻辑（可单测，不依赖 JVM）──────────────────────────────

/// FFI 库候选路径顺序：手动安装目录（`filesDir/libs`，内核安装落点）→
/// `nativeLibraryDir` → 裸 soname（走应用命名空间/APK 未压缩库）。
fn ffi_lib_candidates(native_lib_dir: &str) -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    if let Some((data, _)) = ANDROID_PATHS.get() {
        candidates.push(
            data.join("libs")
                .join(eui_service::et_core::ffi_lib_name_for(std::env::consts::OS)),
        );
    }
    if !native_lib_dir.trim().is_empty() {
        let dir = Path::new(native_lib_dir);
        let p = dir.join(eui_service::et_core::ffi_lib_name_for(std::env::consts::OS));
        if !candidates.contains(&p) {
            candidates.push(p);
        }
    }
    let soname = PathBuf::from(eui_service::et_core::ffi_lib_name_for(std::env::consts::OS));
    if !candidates.contains(&soname) {
        candidates.push(soname);
    }
    candidates
}

fn load_ffi_adapter(native_lib_dir: &str) -> Result<FfiAdapter, CoreError> {
    let mut last_err = None;
    for candidate in ffi_lib_candidates(native_lib_dir) {
        match FfiAdapter::load(&candidate) {
            Ok(adapter) => return Ok(adapter),
            Err(e) => last_err = Some(e),
        }
    }
    Err(last_err
        .unwrap_or_else(|| CoreError::FfiCallFailed("no ffi library candidate found".into())))
}

fn init_facade(native_lib_dir: &str) -> Result<(), CoreError> {
    // 幂等：App.initNative 与 MainActivity.startNativeBackend 可能先后各调一次。
    if FACADE.get().is_some() {
        return Ok(());
    }
    let adapter = load_ffi_adapter(native_lib_dir)?;
    let bridge: Arc<dyn VpnBridge> = Arc::new(jni_bridge::JniAndroidBridge);
    let facade = Arc::new(EtFacade::new(Box::new(AndroidFfiAdapter::new(
        adapter, bridge,
    ))));
    // 并发下若已被其它线程初始化，视为成功（已就绪）。
    let _ = FACADE.set(facade);
    Ok(())
}

fn facade_arc() -> Result<Arc<EtFacade>, CoreError> {
    FACADE
        .get()
        .cloned()
        .ok_or_else(|| CoreError::Unsupported("native bridge not initialized".into()))
}

fn do_start(facade: &EtFacade, toml_path: &str, instance_name: &str) -> Result<(), CoreError> {
    let id = InstanceId::from_profile(instance_name)?;
    facade.start_network(Path::new(toml_path), &id)
}

fn do_stop(facade: &EtFacade, instance_name: &str) -> Result<(), CoreError> {
    let id = InstanceId::from_profile(instance_name)?;
    facade.stop_network(&id)
}

fn do_status(facade: &EtFacade, instance_name: &str) -> Result<bool, CoreError> {
    let id = InstanceId::from_profile(instance_name)?;
    facade.status(&id)
}

fn do_get_peers(
    facade: &EtFacade,
    instance_name: &str,
    relay_path: bool,
    proxy_info: bool,
) -> Result<String, CoreError> {
    let id = InstanceId::from_profile(instance_name)?;
    let peers = facade.get_peers(
        &id,
        PeerQuery {
            relay_path,
            proxy_info,
        },
    )?;
    serde_json::to_string(&peers).map_err(|e| CoreError::FfiCallFailed(e.to_string()))
}

fn do_check_peers(
    facade: &EtFacade,
    uris_json: &str,
    max_wait_second: u64,
) -> Result<String, CoreError> {
    let uris: Vec<String> = serde_json::from_str(uris_json)
        .map_err(|e| CoreError::FfiCallFailed(format!("parse uris: {e}")))?;
    let result = facade.check_peers(uris, std::time::Duration::from_secs(max_wait_second))?;
    serde_json::to_string(&result).map_err(|e| CoreError::FfiCallFailed(e.to_string()))
}

fn do_get_logs(facade: &EtFacade, lines: u32, offset: u64) -> Result<String, CoreError> {
    let page = facade.get_logs(LogQuery { lines, offset })?;
    serde_json::to_string(&page).map_err(|e| CoreError::FfiCallFailed(e.to_string()))
}

fn do_get_version(facade: &EtFacade) -> Result<String, CoreError> {
    facade.get_version()
}

fn do_set_tun_fd_all(facade: &EtFacade, fd: i32) -> Result<(), CoreError> {
    let tun = facade.tun().ok_or_else(|| {
        tracing::warn!("current adapter is not FfiAdapter, cannot set_tun_fd_all");
        CoreError::Unsupported("tun injection unavailable".into())
    })?;
    tun.set_tun_fd_all(fd)
}

fn do_detach_tun_fd_all(facade: &EtFacade) -> Result<(), CoreError> {
    let tun = facade.tun().ok_or_else(|| {
        tracing::warn!("current adapter is not FfiAdapter, cannot detach_tun_fd_all");
        CoreError::Unsupported("tun injection unavailable".into())
    })?;
    tun.detach_tun_fd_all()
}

fn do_start_auto_networks() -> Result<bool, CoreError> {
    let facade = facade_arc()?;
    let layout = stored_layout()
        .ok_or_else(|| CoreError::ProfileInvalid("android paths not configured".into()))?;
    let svc = eui_service::InstanceService::new(&layout, &facade);
    let started = svc.start_all()?;
    Ok(!started.is_empty())
}

fn do_stop_all_networks() -> Result<(), CoreError> {
    let facade = facade_arc()?;
    let layout = stored_layout()
        .ok_or_else(|| CoreError::ProfileInvalid("android paths not configured".into()))?;
    let svc = eui_service::InstanceService::new(&layout, &facade);
    svc.stop_all()?;
    // 兜底：即使实例集合已为空/未触发最后一次 stop_network，也通知 Kotlin 停止 VPN 服务。
    jni_bridge::stop_vpn(false);
    Ok(())
}

fn do_is_any_network_running() -> Result<bool, CoreError> {
    let facade = facade_arc()?;
    let layout = stored_layout()
        .ok_or_else(|| CoreError::ProfileInvalid("android paths not configured".into()))?;
    let svc = eui_service::InstanceService::new(&layout, &facade);
    for id in svc.list_instances()? {
        if facade.status(&id).unwrap_or(false) {
            return Ok(true);
        }
    }
    Ok(false)
}

fn bool_value(v: &Value, default: bool) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::String(s) => s.eq_ignore_ascii_case("true"),
        Value::Number(n) => n.as_i64().map(|x| x != 0).unwrap_or(default),
        _ => default,
    }
}

fn on_settings_hook(key: &str, params: &Value) {
    match key {
        "set_log_level" => {
            let level = params
                .get("log_level")
                .and_then(|v| v.as_str())
                .unwrap_or("info");
            jni_bridge::set_log_level(level);
        }
        "set_webview_debug" => {
            let enabled = params
                .get("enabled")
                .map(|v| bool_value(v, false))
                .unwrap_or(false);
            jni_bridge::set_webview_debug(enabled);
        }
        "set_ignore_ssl_errors" => {
            let enabled = params
                .get("enabled")
                .map(|v| bool_value(v, false))
                .unwrap_or(false);
            jni_bridge::set_ignore_ssl_errors(enabled);
        }
        _ => {}
    }
}

fn build_android_dispatcher(
    layout: &Layout,
    frontend_dir: &str,
    base_uri: &str,
    facade: Arc<EtFacade>,
) -> eui_http::dispatcher::Dispatcher {
    let router = eui_service::ActionRouter::from_arc(layout.clone(), facade)
        .with_restart_hook(Arc::new(restart_http_server))
        .with_settings_hook(Arc::new(on_settings_hook));
    eui_http::dispatcher::Dispatcher::new(
        frontend_dir.to_string(),
        base_uri.to_string(),
        Arc::new(router),
    )
}

fn build_android_http_server(
    layout: &Layout,
    frontend_dir: &str,
    base_uri: &str,
    facade: Arc<EtFacade>,
) -> io::Result<(eui_http::HttpServer, bool)> {
    // 对齐 Python `_configure_tls`：按当前 setting.json 的 https_enabled 配置 TLS，
    // 证书生成/加载失败时回退纯 HTTP（保持可用）。
    let https_requested = eui_config::settings::AppSettings::load(&layout.setting_file())
        .map(|s| s.https_enabled.unwrap_or(false))
        .unwrap_or(false);
    if https_requested {
        let opts = eui_service::settings_service::https_cert_options();
        match eui_http::https_cert::ensure_cert(
            &layout.https_cert_file(),
            &layout.https_key_file(),
            &opts,
            false,
        ) {
            Ok(_) => match eui_http::HttpServer::with_cert_files(
                build_android_dispatcher(layout, frontend_dir, base_uri, Arc::clone(&facade)),
                &layout.https_cert_file(),
                &layout.https_key_file(),
            ) {
                Ok(server) => return Ok((server, true)),
                Err(e) => {
                    tracing::warn!("android https server init failed, fallback http: {e}");
                }
            },
            Err(e) => {
                tracing::warn!("android https cert failed, fallback http: {e}");
            }
        }
    }
    Ok((
        eui_http::HttpServer::new(build_android_dispatcher(
            layout,
            frontend_dir,
            base_uri,
            facade,
        )),
        false,
    ))
}

/// `settings.restart_web` 注入回调：停止旧监听并按最新设置同端口重建。
fn restart_http_server() {
    let mut guard = match HTTP_RUNTIME.lock() {
        Ok(g) => g,
        Err(_) => return,
    };
    let Some(runtime) = guard.as_mut() else {
        return;
    };
    let config = runtime.config().clone();
    let Some(layout) = stored_layout() else {
        return;
    };
    let Ok(facade) = facade_arc() else {
        return;
    };
    let frontend = config.frontend_dir.clone();
    let base = config.base_uri.clone();
    let build = move || build_android_http_server(&layout, &frontend, &base, Arc::clone(&facade));
    if let Err(e) = runtime.restart(build) {
        tracing::error!("重启 Web 服务失败: {e}");
    }
    jni_bridge::set_https_enabled(runtime.https_enabled());
}

fn spawn_post_start_tasks(layout: Layout, facade: Arc<EtFacade>) {
    if POST_AUTOSTART_ONCE.set(()).is_ok() {
        let layout = layout.clone();
        let facade = Arc::clone(&facade);
        let _ = std::thread::Builder::new()
            .name("async-vpn-startup".to_string())
            .spawn(move || {
                let svc = eui_service::InstanceService::new(&layout, &facade);
                if let Err(e) = svc.start_all() {
                    tracing::error!("android post-start start_all failed: {e}");
                }
            });
    }
    if POST_STUN_ONCE.set(()).is_ok() {
        let _ = std::thread::Builder::new()
            .name("stun-startup".to_string())
            .spawn(move || {
                eui_service::stun::StunService::new(&layout).start_enable();
            });
    }
}

/// 启动本地 HTTP 控制面（对齐 `main_noui.start_server`）：优先固定 `0.0.0.0:15666`，
/// 被占用时回退随机端口；读 setting.json 决定 HTTP/HTTPS；成功后后台线程执行
/// `services.start_all` + STUN 自启。
fn do_start_http_server(frontend_dir: &str, base_uri: &str, host: &str) -> Result<u16, CoreError> {
    let facade = facade_arc()?;
    let layout = layout_for_android(
        frontend_dir,
        ANDROID_PATHS.get().map(|(d, e)| (d.as_path(), e.as_path())),
    );
    let host = host.trim();
    let host = if host.is_empty() { "0.0.0.0" } else { host };
    let config = HttpRuntimeConfig {
        frontend_dir: frontend_dir.to_string(),
        base_uri: base_uri.to_string(),
        host: host.to_string(),
        port: ANDROID_HTTP_PORT,
        fallback_to_random_port: true,
    };
    let server_layout = layout.clone();
    let frontend = frontend_dir.to_string();
    let base = base_uri.to_string();
    let facade_for_build = Arc::clone(&facade);
    let build = move || {
        build_android_http_server(
            &server_layout,
            &frontend,
            &base,
            Arc::clone(&facade_for_build),
        )
    };
    let runtime = ManagedHttp::start(config, build).map_err(CoreError::from)?;
    let port = runtime.port();
    let https = runtime.https_enabled();
    {
        let mut guard = match HTTP_RUNTIME.lock() {
            Ok(g) => g,
            Err(_) => {
                return Err(CoreError::FfiCallFailed(
                    "http runtime lock poisoned".into(),
                ))
            }
        };
        if let Some(mut old) = guard.take() {
            old.stop();
        }
        *guard = Some(runtime);
    }
    jni_bridge::set_https_enabled(https);
    spawn_post_start_tasks(layout, facade);
    Ok(port)
}

// ── JNI 辅助 ────────────────────────────────────────────────

fn jstr(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s)
        .map(|js| js.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn new_jstring(env: &mut JNIEnv, s: &str) -> jstring {
    env.new_string(s)
        .map(|js| js.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

/// 把 `Result<(), CoreError>` 映射为 JString：成功返回空串，失败返回错误消息。
fn result_jstring(env: &mut JNIEnv, r: Result<(), CoreError>) -> jstring {
    match r {
        Ok(()) => new_jstring(env, ""),
        Err(e) => new_jstring(env, &e.to_string()),
    }
}

/// 把 `Result<String, CoreError>` 映射为 JString：成功返回数据，失败返回 `{"error":...}`。
fn data_jstring(env: &mut JNIEnv, r: Result<String, CoreError>) -> jstring {
    match r {
        Ok(s) => new_jstring(env, &s),
        Err(e) => new_jstring(env, &format!("{{\"error\":\"{e}\"}}")),
    }
}

// ── JNI 导出 ────────────────────────────────────────────────

/// `init(nativeLibDir: String): Boolean`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_init(
    mut env: JNIEnv,
    _class: JClass,
    native_lib_dir: JString,
) -> jboolean {
    jni_bridge::capture_jvm(&mut env);
    let dir = jstr(&mut env, &native_lib_dir);
    match init_facade(&dir) {
        Ok(()) => jni::sys::JNI_TRUE,
        Err(e) => {
            let _ = env.throw_new("java/lang/RuntimeException", e.to_string());
            jni::sys::JNI_FALSE
        }
    }
}

/// `startNetwork(tomlPath: String, instanceName: String): String`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_startNetwork(
    mut env: JNIEnv,
    _class: JClass,
    toml_path: JString,
    instance_name: JString,
) -> jstring {
    let toml = jstr(&mut env, &toml_path);
    let name = jstr(&mut env, &instance_name);
    let r = (|| {
        let f = facade_arc()?;
        do_start(&f, &toml, &name)
    })();
    result_jstring(&mut env, r)
}

/// `stopNetwork(instanceName: String): String`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_stopNetwork(
    mut env: JNIEnv,
    _class: JClass,
    instance_name: JString,
) -> jstring {
    let name = jstr(&mut env, &instance_name);
    let r = (|| {
        let f = facade_arc()?;
        do_stop(&f, &name)
    })();
    result_jstring(&mut env, r)
}

/// `status(instanceName: String): Boolean`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_status(
    mut env: JNIEnv,
    _class: JClass,
    instance_name: JString,
) -> jboolean {
    let name = jstr(&mut env, &instance_name);
    let r = (|| {
        let f = facade_arc()?;
        do_status(&f, &name)
    })();
    match r {
        Ok(true) => jni::sys::JNI_TRUE,
        _ => jni::sys::JNI_FALSE,
    }
}

/// `getPeers(instanceName: String, relayPath: Boolean, proxyInfo: Boolean): String`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_getPeers(
    mut env: JNIEnv,
    _class: JClass,
    instance_name: JString,
    relay_path: jboolean,
    proxy_info: jboolean,
) -> jstring {
    let name = jstr(&mut env, &instance_name);
    let r = (|| {
        let f = facade_arc()?;
        do_get_peers(&f, &name, relay_path != 0, proxy_info != 0)
    })();
    data_jstring(&mut env, r)
}

/// `checkPeers(urisJson: String, maxWaitSecond: Long): String`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_checkPeers(
    mut env: JNIEnv,
    _class: JClass,
    uris_json: JString,
    max_wait_second: jlong,
) -> jstring {
    let uris = jstr(&mut env, &uris_json);
    let r = (|| {
        let f = facade_arc()?;
        do_check_peers(&f, &uris, max_wait_second as u64)
    })();
    data_jstring(&mut env, r)
}

/// `getLogs(lines: Int, offset: Long): String`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_getLogs(
    mut env: JNIEnv,
    _class: JClass,
    lines: jint,
    offset: jlong,
) -> jstring {
    let r = (|| {
        let f = facade_arc()?;
        do_get_logs(&f, lines as u32, offset as u64)
    })();
    data_jstring(&mut env, r)
}

/// `getVersion(): String`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_getVersion(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let r = (|| {
        let f = facade_arc()?;
        do_get_version(&f)
    })();
    data_jstring(&mut env, r)
}

/// `setTunFdAll(fd: Int): String`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_setTunFdAll(
    mut env: JNIEnv,
    _class: JClass,
    fd: jint,
) -> jstring {
    let r = (|| {
        let f = facade_arc()?;
        do_set_tun_fd_all(&f, fd)
    })();
    result_jstring(&mut env, r)
}

/// `detachTunFdAll(): String`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_detachTunFdAll(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let r = (|| {
        let f = facade_arc()?;
        do_detach_tun_fd_all(&f)
    })();
    result_jstring(&mut env, r)
}

/// `configurePaths(dataDir: String, externalDir: String): String`（空串成功；幂等）
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_configurePaths(
    mut env: JNIEnv,
    _class: JClass,
    data_dir: JString,
    external_dir: JString,
) -> jstring {
    let data = jstr(&mut env, &data_dir);
    let external = jstr(&mut env, &external_dir);
    result_jstring(&mut env, configure_android_paths(&data, &external))
}

/// `startHttpServer(frontendDir: String, baseUri: String, host: String): Int`
/// （优先固定端口 `15666`，被占用时回退随机端口并返回实际端口，0=失败）
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_startHttpServer(
    mut env: JNIEnv,
    _class: JClass,
    frontend_dir: JString,
    base_uri: JString,
    host: JString,
) -> jint {
    let fd = jstr(&mut env, &frontend_dir);
    let bu = jstr(&mut env, &base_uri);
    let h = jstr(&mut env, &host);
    match do_start_http_server(&fd, &bu, &h) {
        Ok(port) => port as jint,
        Err(_) => 0,
    }
}

/// `isHttpsEnabled(): Boolean`（当前 HTTP 控制面是否已启用 HTTPS）
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_isHttpsEnabled(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    let enabled = HTTP_RUNTIME
        .lock()
        .ok()
        .and_then(|g| g.as_ref().map(|r| r.https_enabled()))
        .unwrap_or(false);
    if enabled {
        jni::sys::JNI_TRUE
    } else {
        jni::sys::JNI_FALSE
    }
}

/// `startAutoNetworks(): Boolean`（磁贴/启动重连：走 `InstanceService::start_all` 尊重 autostart）
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_startAutoNetworks(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    match do_start_auto_networks() {
        Ok(true) => jni::sys::JNI_TRUE,
        _ => jni::sys::JNI_FALSE,
    }
}

/// `isAnyNetworkRunning(): Boolean`
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_isAnyNetworkRunning(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    match do_is_any_network_running() {
        Ok(true) => jni::sys::JNI_TRUE,
        _ => jni::sys::JNI_FALSE,
    }
}

/// `stopAllNetworks(): String`（空串成功，否则错误消息）
#[no_mangle]
pub extern "system" fn Java_com_easytier_eui_NativeBridge_stopAllNetworks(
    mut env: JNIEnv,
    _class: JClass,
) -> jstring {
    let r = do_stop_all_networks();
    result_jstring(&mut env, r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::time::Duration;

    use eui_et::adapter::EtAdapter;
    use eui_et::models::{LogLevel, LogPage, PeerCheckResult, PeerView};
    use eui_et::CoreBackend;

    /// 测试用 mock adapter（记录 running 状态）。
    struct MockAdapter {
        running: std::sync::Mutex<std::collections::HashSet<String>>,
    }

    impl EtAdapter for MockAdapter {
        fn backend(&self) -> CoreBackend {
            CoreBackend::Ffi
        }
        fn get_version(&self) -> Result<String, CoreError> {
            Ok("2.7.1".into())
        }
        fn start_network(&self, _: &Path, instance: &InstanceId) -> Result<(), CoreError> {
            self.running
                .lock()
                .unwrap()
                .insert(instance.profile().to_string());
            Ok(())
        }
        fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
            self.running.lock().unwrap().remove(instance.profile());
            Ok(())
        }
        fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
            Ok(self.running.lock().unwrap().contains(instance.profile()))
        }
        fn get_peers(&self, _: &InstanceId, _: PeerQuery) -> Result<Vec<PeerView>, CoreError> {
            Ok(vec![])
        }
        fn check_peers(&self, _: Vec<String>, _: Duration) -> Result<PeerCheckResult, CoreError> {
            Ok(PeerCheckResult {
                success: BTreeMap::new(),
                fail: vec![],
            })
        }
        fn change_log_level(&self, _: LogLevel) -> Result<(), CoreError> {
            Ok(())
        }
        fn get_logs(&self, _: LogQuery) -> Result<LogPage, CoreError> {
            Ok(LogPage {
                lines: String::new(),
                offset: 0,
                appending: false,
            })
        }
    }

    fn mock_facade() -> EtFacade {
        EtFacade::new(Box::new(MockAdapter {
            running: std::sync::Mutex::new(Default::default()),
        }))
    }

    #[test]
    fn start_stop_status_roundtrip() {
        let f = mock_facade();
        assert!(!do_status(&f, "a").unwrap());
        do_start(&f, "/config/a.toml", "a").unwrap();
        assert!(do_status(&f, "a").unwrap());
        do_stop(&f, "a").unwrap();
        assert!(!do_status(&f, "a").unwrap());
    }

    #[test]
    fn get_peers_returns_json_array() {
        let f = mock_facade();
        let json = do_get_peers(&f, "a", false, true).unwrap();
        assert_eq!(json, "[]");
    }

    #[test]
    fn get_version_ok() {
        let f = mock_facade();
        assert_eq!(do_get_version(&f).unwrap(), "2.7.1");
    }

    #[test]
    fn invalid_profile_rejected() {
        let f = mock_facade();
        assert!(do_start(&f, "/x", "a/b").is_err());
    }

    #[test]
    fn ffi_lib_candidates_prefers_manual_libs_then_native_dir_then_soname() {
        let candidates = ffi_lib_candidates("/data/app/lib/arm64");
        let name = eui_service::et_core::ffi_lib_name_for(std::env::consts::OS);
        assert!(candidates.iter().any(|p| p.ends_with(&name)));
        assert_eq!(candidates.last().unwrap(), &PathBuf::from(&name));
        let native_idx = candidates
            .iter()
            .position(|p| p == &Path::new("/data/app/lib/arm64").join(&name))
            .unwrap();
        let soname_idx = candidates
            .iter()
            .position(|p| p == &PathBuf::from(&name))
            .unwrap();
        assert!(native_idx < soname_idx);
    }

    #[test]
    fn settings_hook_reads_bool_variants() {
        assert!(bool_value(&serde_json::json!(true), false));
        assert!(!bool_value(&serde_json::json!(false), true));
        assert!(bool_value(&serde_json::json!("true"), false));
        assert!(!bool_value(&serde_json::json!("false"), true));
        assert!(bool_value(&serde_json::json!(1), false));
        assert!(!bool_value(&serde_json::json!(0), true));
        assert!(!bool_value(&Value::Null, false));
    }

    #[test]
    fn android_layout_maps_frontend_settings_config_and_logs() {
        let files = std::env::temp_dir().join("eui-android-test-files");
        let external = std::env::temp_dir().join("eui-android-test-external");
        let frontend = files.join("frontend");
        let layout = layout_for_android(
            &frontend.to_string_lossy(),
            Some((files.as_path(), external.as_path())),
        );
        // `<filesDir>/data/setting.json`（Kotlin MainActivity/AppLogger 读取路径）
        assert_eq!(layout.setting_file(), files.join("data/setting.json"));
        // Kotlin 把配置放 external/config，日志放 external/logs
        assert_eq!(layout.config_dir(), external.join("config"));
        assert_eq!(layout.log_dir(), external.join("logs"));
        assert_eq!(layout.core_dir(), files.join("libs"));
        assert_eq!(layout.frontend_dir(), files.join("frontend"));
        // 未注入路径时：从 `<filesDir>/frontend` 反推 filesDir，配置/日志回落到 filesDir。
        let fallback = layout_for_android(&frontend.to_string_lossy(), None);
        assert_eq!(fallback.data_dir(), files.join("data"));
        assert_eq!(fallback.frontend_dir(), files.join("frontend"));
    }

    #[test]
    fn configure_paths_rejects_empty() {
        assert!(configure_android_paths("", "/x").is_err());
        assert!(configure_android_paths("/x", "").is_err());
    }

    #[test]
    fn build_android_http_server_honors_https_setting() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "eui-android-http-build-test-{}-{nanos}",
            std::process::id()
        ));
        let frontend = dir.join("frontend");
        let data = dir.join("data");
        std::fs::create_dir_all(&frontend).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(frontend.join("index.html"), "<html>ok</html>").unwrap();
        let layout = Layout::with_dirs(
            dir.join("base"),
            dir.join("config"),
            dir.join("core"),
            data.clone(),
            dir.join("logs"),
            frontend.clone(),
        );
        let facade = Arc::new(mock_facade());
        let frontend_str = frontend.to_string_lossy().into_owned();

        std::fs::write(layout.setting_file(), r#"{"https_enabled":true}"#).unwrap();
        let (server, https) =
            build_android_http_server(&layout, &frontend_str, "/", Arc::clone(&facade)).unwrap();
        assert!(https);
        assert!(server.https_enabled());
        assert!(layout.https_cert_file().exists());

        std::fs::write(layout.setting_file(), r#"{"https_enabled":false}"#).unwrap();
        let (server2, https2) =
            build_android_http_server(&layout, &frontend_str, "/", facade).unwrap();
        assert!(!https2);
        assert!(!server2.https_enabled());

        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-android-http-build-test-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
