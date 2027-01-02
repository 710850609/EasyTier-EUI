//! 共享后端启动逻辑：`eui serve` / `eui cgi` 与桌面壳进程内服务复用。
//!
//! 前端来源规则（见 `docs/plans/rust/16-embed-frontend-single-binary.md`）：
//! 1. 显式 `EUI_FRONTEND_DIR` → 磁盘；
//! 2. 编译启用 `embed-frontend` 且内嵌表非空 → 内嵌（fnOS 新包同样内嵌）；
//! 3. fnOS → 外置 `layout.frontend_dir()`（旧包兼容）；
//! 4. 其他 → 磁盘 `layout.frontend_dir()`。

use std::path::PathBuf;
use std::process::ExitCode;
#[cfg(all(feature = "serve", unix))]
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
#[cfg(feature = "serve")]
use std::time::Duration;

use eui_config::Layout;
use eui_domain::CoreError;
use eui_http::dispatcher::Dispatcher;
use eui_http::static_files::FrontendSource;

pub use crate::layout::layout_from_env;

/// 默认应用路由前缀（对齐 `backend/main_noui.py` 的 `BASE_URI`）。
pub const DEFAULT_BASE_URI: &str = "/cgi/ThirdParty/EasyTier-EUI/index.cgi";

/// 读取 `eui.toml` 并应用 `EUI_*` 环境变量覆盖。
pub fn load_file_config(layout: &Layout) -> crate::config::ServerFileConfig {
    crate::config::ServerFileConfig::read(&layout.base().join("eui.toml"))
        .with_env_overrides(&|k| std::env::var(k).ok())
}

#[cfg(feature = "embed-frontend")]
fn embedded_frontend_available() -> bool {
    eui_http::static_files::embedded_available()
}

#[cfg(not(feature = "embed-frontend"))]
fn embedded_frontend_available() -> bool {
    false
}

/// 纯选择逻辑（便于单测）：显式目录 > 内嵌（含 fnOS 新包）> fnOS 外置兼容 > 磁盘回退。
pub fn select_frontend_source(
    layout: &Layout,
    explicit_dir: Option<PathBuf>,
    is_fnos: bool,
    has_embedded: bool,
) -> FrontendSource {
    if let Some(dir) = explicit_dir {
        return FrontendSource::Disk(dir);
    }
    if has_embedded {
        return FrontendSource::Embedded;
    }
    if is_fnos {
        return FrontendSource::Disk(layout.frontend_dir());
    }
    FrontendSource::Disk(layout.frontend_dir())
}

/// 运行期前端来源解析。
pub fn resolve_frontend_source(layout: &Layout) -> FrontendSource {
    let explicit = std::env::var_os("EUI_FRONTEND_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    select_frontend_source(
        layout,
        explicit,
        eui_platform::env::is_fn_system(),
        embedded_frontend_available(),
    )
}

/// 组合根：构造统一 dispatcher（HTTP/CGI/桌面进程内共用）。
pub fn build_dispatcher(layout: &Layout, base_uri: &str) -> Result<Dispatcher, CoreError> {
    build_dispatcher_with_restart(layout, base_uri, None)
}

/// 组合根（可注入 `settings.restart_web` 重启回调）。
pub fn build_dispatcher_with_restart(
    layout: &Layout,
    base_uri: &str,
    restart_hook: Option<Arc<dyn Fn() + Send + Sync>>,
) -> Result<Dispatcher, CoreError> {
    let ext = if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    };
    let cli = layout.resolve_core_file(&format!("easytier-cli{ext}"));
    let core = layout.resolve_core_file(&format!("easytier-core{ext}"));
    let facade = crate::compose::compose_auto(layout, &cli, &core)?;
    let mut router = eui_service::ActionRouter::new(layout.clone(), facade);
    if let Some(hook) = restart_hook {
        router = router.with_restart_hook(hook);
    }
    Ok(Dispatcher::with_frontend(
        resolve_frontend_source(layout),
        base_uri,
        Arc::new(router),
    ))
}

/// 按当前 `setting.json` 初始化应用日志（供桌面壳在 HTTP 服务启动前记录启动/降级日志）。
pub fn init_logging_for_layout(layout: &Layout) {
    let settings = load_settings(layout);
    eui_platform::logging::init_logging_default(
        &layout.log_dir(),
        &crate::config::resolve_log_level(settings.log_level.as_deref()),
    );
}

/// 运行期设置 HTTPS 能力（桌面壳进程内纯 HTTP 服务调用置为 false）。
pub fn set_https_runtime_supported(supported: bool) {
    eui_service::settings_service::set_https_runtime_supported(supported);
}

/// 进程内 HTTP 启动选项。
#[derive(Debug, Clone)]
pub struct ServeOptions {
    pub host: String,
    pub port: u16,
    pub base_uri: String,
    pub https: bool,
    pub acquire_lock: bool,
    pub recover_tasks: bool,
    pub init_logging: bool,
    /// 固定端口被占用时回退到系统分配的随机端口（桌面/Android 启用，无头 CLI 保持 fail-fast）。
    pub fallback_to_random_port: bool,
}

impl Default for ServeOptions {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 5666,
            base_uri: DEFAULT_BASE_URI.to_string(),
            https: false,
            acquire_lock: true,
            recover_tasks: true,
            init_logging: true,
            fallback_to_random_port: false,
        }
    }
}

#[cfg(feature = "serve")]
struct ActiveServer {
    server: eui_http::HttpServer,
    shutdown: Option<eui_http::ServerShutdown>,
    https_enabled: bool,
    addr: std::net::SocketAddr,
}

#[cfg(feature = "serve")]
struct ServerRuntime {
    layout: Layout,
    options: ServeOptions,
    state: std::sync::Mutex<Option<ActiveServer>>,
}

#[cfg(feature = "serve")]
impl ServerRuntime {
    fn build_dispatcher(self: &Arc<Self>) -> Result<Dispatcher, CoreError> {
        let weak = Arc::downgrade(self);
        let hook: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            if let Some(runtime) = weak.upgrade() {
                if let Err(err) = runtime.restart() {
                    tracing::error!("重启 Web 服务失败: {err}");
                }
            }
        });
        build_dispatcher_with_restart(&self.layout, &self.options.base_uri, Some(hook))
    }

    fn stop(&self) {
        if let Ok(mut guard) = self.state.lock() {
            if let Some(mut active) = guard.take() {
                if let Some(shutdown) = active.shutdown.take() {
                    shutdown.stop();
                }
            }
        }
    }

    fn https_enabled(&self) -> bool {
        self.state
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|active| active.https_enabled))
            .unwrap_or(false)
    }

    fn restart(self: &Arc<Self>) -> Result<(), String> {
        let mut guard = self
            .state
            .lock()
            .map_err(|_| "server state lock poisoned".to_string())?;
        let Some(old) = guard.take() else {
            return Err("server is not running".to_string());
        };
        // 先按最新配置构建新服务；失败时保留旧监听。
        let (new_server, new_https) = match self.build_restart_server() {
            Ok(pair) => pair,
            Err(err) => {
                *guard = Some(old);
                return Err(err);
            }
        };
        let old_server = old.server.clone();
        let old_https = old.https_enabled;
        let old_addr = old.addr;
        let mut old = old;
        if let Some(shutdown) = old.shutdown.take() {
            shutdown.stop();
        }
        let host = self.options.host.clone();
        let port = old_addr.port();
        match bind_with_retry(&new_server, &host, port) {
            Ok((addr, shutdown)) => {
                *guard = Some(ActiveServer {
                    server: new_server,
                    shutdown: Some(shutdown),
                    https_enabled: new_https,
                    addr,
                });
                Ok(())
            }
            Err(new_err) => {
                // 新监听绑定失败：回滚旧监听，避免服务彻底不可用。
                match bind_with_retry(&old_server, &host, port) {
                    Ok((addr, shutdown)) => {
                        *guard = Some(ActiveServer {
                            server: old_server,
                            shutdown: Some(shutdown),
                            https_enabled: old_https,
                            addr,
                        });
                        Err(format!(
                            "restart bind failed: {new_err} (rolled back to previous listener)"
                        ))
                    }
                    Err(rollback_err) => Err(format!(
                        "restart bind failed: {new_err}; rollback failed: {rollback_err}"
                    )),
                }
            }
        }
    }

    fn build_restart_server(self: &Arc<Self>) -> Result<(eui_http::HttpServer, bool), String> {
        let dispatcher =
            ServerRuntime::build_dispatcher(self).map_err(|e| format!("serve init error: {e}"))?;
        if self.options.init_logging {
            let settings = load_settings(&self.layout);
            let _ = eui_platform::logging::set_log_level(&crate::config::resolve_log_level(
                settings.log_level.as_deref(),
            ));
        }
        build_http_server(&self.layout, &self.options, dispatcher)
    }
}

fn load_settings(layout: &Layout) -> eui_config::settings::AppSettings {
    eui_config::settings::AppSettings::load(&layout.setting_file()).unwrap_or_default()
}

#[cfg(feature = "serve")]
fn resolve_https_requested(layout: &Layout, options: &ServeOptions) -> bool {
    if !eui_service::settings_service::https_supported_now() {
        return false;
    }
    let file_cfg = load_file_config(layout);
    let settings = load_settings(layout);
    file_cfg
        .https
        .unwrap_or_else(|| settings.https_enabled.unwrap_or(options.https))
}

#[cfg(feature = "serve")]
fn build_http_server(
    layout: &Layout,
    options: &ServeOptions,
    dispatcher: Dispatcher,
) -> Result<(eui_http::HttpServer, bool), String> {
    if resolve_https_requested(layout, options) {
        let cert_opts = eui_service::settings_service::https_cert_options();
        match eui_http::https_cert::ensure_cert(
            &layout.https_cert_file(),
            &layout.https_key_file(),
            &cert_opts,
            false,
        ) {
            Ok(_) => match eui_http::HttpServer::with_cert_files(
                dispatcher.clone(),
                &layout.https_cert_file(),
                &layout.https_key_file(),
            ) {
                Ok(server) => return Ok((server, true)),
                Err(err) => {
                    tracing::warn!("serve https init failed, fallback http: {err}");
                }
            },
            Err(err) => {
                tracing::warn!("serve https cert failed, fallback http: {err}");
            }
        }
    }
    Ok((eui_http::HttpServer::new(dispatcher), false))
}

#[cfg(feature = "serve")]
fn bind_with_retry(
    server: &eui_http::HttpServer,
    host: &str,
    port: u16,
) -> Result<(std::net::SocketAddr, eui_http::ServerShutdown), String> {
    const ATTEMPTS: u32 = 30;
    let delay = Duration::from_millis(50);
    let mut last_err = String::new();
    for attempt in 0..ATTEMPTS {
        match server.clone().start_managed(host, port) {
            Ok(pair) => return Ok(pair),
            Err(err) => {
                last_err = err.to_string();
                if attempt + 1 < ATTEMPTS {
                    std::thread::sleep(delay);
                }
            }
        }
    }
    Err(last_err)
}

#[cfg(feature = "serve")]
struct ServeLockGuard {
    _pid_guard: crate::instance::PidFilesGuard,
    _lock: eui_platform::single_instance::SingleInstanceGuard,
}

#[cfg(feature = "serve")]
pub struct RunningServer {
    pub addr: std::net::SocketAddr,
    runtime: Arc<ServerRuntime>,
    _lock: Option<ServeLockGuard>,
}

#[cfg(feature = "serve")]
impl RunningServer {
    pub fn stop(self) {
        self.runtime.stop();
    }

    /// 按最新 `setting.json`/`eui.toml` 同端口重建监听（应用 HTTPS / 日志配置）。
    pub fn restart(&self) -> Result<(), String> {
        self.runtime.restart()
    }

    pub fn https_enabled(&self) -> bool {
        self.runtime.https_enabled()
    }
}

#[cfg(feature = "serve")]
fn log_runtime_layout(layout: &Layout) {
    tracing::info!("FRONTEND_PATH: {}", layout.frontend_dir().display());
    tracing::info!("CORE_DIR: {}", layout.core_dir().display());
    tracing::info!("CONFIG_DIR: {}", layout.config_dir().display());
    tracing::info!("DATA_DIR: {}", layout.data_dir().display());
    tracing::info!("LOG_DIR: {}", layout.log_dir().display());
}

#[cfg(feature = "serve")]
fn prepare_runtime(
    layout: &Layout,
    acquire_lock: bool,
    recover_tasks: bool,
) -> Result<Option<ServeLockGuard>, String> {
    std::fs::create_dir_all(layout.data_dir())
        .map_err(|e| format!("serve prepare data dir error: {e}"))?;
    let lock = if acquire_lock {
        let guard = match eui_platform::single_instance::SingleInstanceGuard::acquire_in(
            &layout.data_dir(),
        ) {
            Ok(Some(guard)) => guard,
            Ok(None) => return Err("another instance is already running".to_string()),
            Err(e) => return Err(format!("serve lock error: {e}")),
        };
        let pid_guard = crate::instance::PidFilesGuard::create(&layout.server_pid_file())?;
        Some(ServeLockGuard {
            _pid_guard: pid_guard,
            _lock: guard,
        })
    } else {
        None
    };
    if recover_tasks {
        let _ = eui_service::download::recover_interrupted_tasks(layout);
    }
    Ok(lock)
}

/// `eui stop`：仅停止当前 base 目录下的 `eui serve` HTTP 服务进程，不停止组网实例。
#[cfg(feature = "serve")]
pub fn run_stop_cli() -> ExitCode {
    let layout = layout_from_env();
    let pid_file = layout.server_pid_file();
    let Some(pid) = crate::instance::verified_pid(&pid_file) else {
        crate::instance::cleanup_pid_files(&pid_file);
        println!("EasyTier-EUI 服务未运行");
        return ExitCode::SUCCESS;
    };

    if let Err(err) = eui_platform::signal::terminate_process(pid) {
        if !eui_process::pid::is_alive(pid) {
            crate::instance::cleanup_pid_files(&pid_file);
            println!("EasyTier-EUI 服务已停止");
            return ExitCode::SUCCESS;
        }
        eprintln!("停止 EasyTier-EUI 服务失败: {err}");
        return ExitCode::FAILURE;
    }

    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    while std::time::Instant::now() < deadline {
        if crate::instance::verified_pid(&pid_file).is_none() {
            crate::instance::cleanup_pid_files(&pid_file);
            println!("EasyTier-EUI 服务已停止");
            return ExitCode::SUCCESS;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    eprintln!("停止 EasyTier-EUI 服务超时");
    ExitCode::FAILURE
}

/// 启动受管 HTTP/HTTPS 服务（进程内，可停止/重启）。`port = 0` 时返回系统分配的随机端口。
#[cfg(feature = "serve")]
pub fn start_http_server(layout: Layout, options: ServeOptions) -> Result<RunningServer, String> {
    let settings = load_settings(&layout);
    if options.init_logging {
        eui_platform::logging::init_logging_default(
            &layout.log_dir(),
            &crate::config::resolve_log_level(settings.log_level.as_deref()),
        );
        log_runtime_layout(&layout);
    }
    let lock = prepare_runtime(&layout, options.acquire_lock, options.recover_tasks)?;
    let runtime = Arc::new(ServerRuntime {
        layout,
        options,
        state: std::sync::Mutex::new(None),
    });
    let dispatcher = runtime
        .build_dispatcher()
        .map_err(|e| format!("serve init error: {e}"))?;
    let (server, https_enabled) = build_http_server(&runtime.layout, &runtime.options, dispatcher)?;
    let (addr, shutdown) = server
        .clone()
        .start_managed_with_fallback(
            &runtime.options.host,
            runtime.options.port,
            runtime.options.fallback_to_random_port,
        )
        .map_err(|e| format!("serve error: {e}"))?;
    tracing::info!(
        "EUI 服务已启动: {}://{}{}",
        if https_enabled { "https" } else { "http" },
        addr,
        runtime.options.base_uri
    );
    let urls = eui_platform::access::access_urls(addr, &runtime.options.base_uri, https_enabled);
    tracing::info!(
        "访问地址: {}",
        eui_platform::access::format_access_info(&urls)
    );
    tracing::debug!(
        "数据目录: {}，日志目录: {}",
        runtime.layout.data_dir().display(),
        runtime.layout.log_dir().display()
    );
    {
        let mut guard = runtime
            .state
            .lock()
            .map_err(|_| "server state lock poisoned".to_string())?;
        *guard = Some(ActiveServer {
            server,
            shutdown: Some(shutdown),
            https_enabled,
            addr,
        });
    }
    Ok(RunningServer {
        addr,
        runtime,
        _lock: lock,
    })
}

#[cfg(feature = "serve")]
pub fn run_serve_cli() -> ExitCode {
    let layout = layout_from_env();
    if let Err(e) = layout.ensure_runtime_dirs() {
        eprintln!("eui serve: prepare runtime dirs error: {e}");
    }
    let file_cfg = load_file_config(&layout);
    let settings =
        eui_config::settings::AppSettings::load(&layout.setting_file()).unwrap_or_default();
    eui_platform::logging::init_logging_default(
        &layout.log_dir(),
        &crate::config::resolve_log_level(settings.log_level.as_deref()),
    );
    log_runtime_layout(&layout);
    let _instance_lock = match prepare_runtime(&layout, true, true) {
        Ok(guard) => guard,
        Err(e) => {
            tracing::error!("eui serve: {e}");
            eprintln!("eui serve: {e}");
            return ExitCode::FAILURE;
        }
    };
    eui_platform::signal::install_shutdown_handler().ok();

    // 可选 Unix Socket 网关（`eui.toml` `[server].socket` 或 `EUI_SOCKET`）。
    // OpenWrt UDS-only 形态：启用 UDS 后等待退出，不再监听任何 TCP 端口。
    #[cfg(unix)]
    if let Some(sock) = file_cfg.socket.clone() {
        let base_uri = file_cfg.base_uri.clone().unwrap_or_else(|| {
            if eui_platform::env::is_fn_system() {
                layout.gateway_prefix()
            } else {
                "/cgi-bin/easytier-eui".to_string()
            }
        });
        let dispatcher = match build_dispatcher(&layout, &base_uri) {
            Ok(d) => d,
            Err(e) => {
                tracing::error!("serve init error: {e}");
                eprintln!("serve init error: {e}");
                return ExitCode::FAILURE;
            }
        };
        crate::lifecycle_cli::spawn_start_all(layout.clone());
        let shutdown = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&shutdown);
        let watcher = std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                if eui_platform::signal::shutdown_requested() {
                    flag.store(true, Ordering::SeqCst);
                    break;
                }
                std::thread::sleep(Duration::from_millis(30));
            }
        });
        let server = eui_http::UnixHttpServer::new(dispatcher);
        let result = server.serve(std::path::Path::new(&sock), shutdown);
        let _ = watcher.join();
        return match result {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                tracing::error!("serve unix error: {e}");
                eprintln!("serve unix error: {e}");
                ExitCode::FAILURE
            }
        };
    }
    #[cfg(not(unix))]
    if file_cfg.socket.is_some() {
        tracing::error!("serve error: Unix socket gateway is not supported on this platform");
        eprintln!("serve error: Unix socket gateway is not supported on this platform");
        return ExitCode::FAILURE;
    }

    let base_uri = file_cfg
        .base_uri
        .clone()
        .unwrap_or_else(|| DEFAULT_BASE_URI.to_string());
    let host = file_cfg
        .host
        .clone()
        .unwrap_or_else(|| "127.0.0.1".to_string());
    let port = file_cfg.port.unwrap_or(5666);
    let https_enabled = eui_service::settings_service::https_supported_now()
        && file_cfg
            .https
            .unwrap_or_else(|| settings.https_enabled.unwrap_or(false));
    let access_base_uri = base_uri.clone();
    let startup_layout = layout.clone();
    match start_http_server(
        layout,
        ServeOptions {
            host,
            port,
            base_uri,
            https: https_enabled,
            acquire_lock: false,
            recover_tasks: false,
            init_logging: false,
            fallback_to_random_port: false,
        },
    ) {
        Ok(server) => {
            crate::lifecycle_cli::spawn_start_all(startup_layout);
            println!("eui serve listening on {}", server.addr);
            let actual_https = server.https_enabled();
            let urls =
                eui_platform::access::access_urls(server.addr, &access_base_uri, actual_https);
            tracing::info!(
                "访问地址: {}",
                eui_platform::access::format_access_info(&urls)
            );
            println!("{}", eui_platform::access::format_access_info(&urls));
            tracing::info!("按 Ctrl+C 停止服务");
            while !eui_platform::signal::shutdown_requested() {
                std::thread::sleep(Duration::from_millis(50));
            }
            tracing::info!("正在停止 EUI 服务");
            server.stop();
            ExitCode::SUCCESS
        }
        Err(e) => {
            tracing::error!("HTTP 服务启动失败: {e}");
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(feature = "cgi")]
pub fn run_cgi_cli() -> ExitCode {
    let layout = layout_from_env();
    if let Err(e) = layout.ensure_runtime_dirs() {
        eprintln!("eui cgi: prepare runtime dirs error: {e}");
    }
    let file_cfg = load_file_config(&layout);
    let settings =
        eui_config::settings::AppSettings::load(&layout.setting_file()).unwrap_or_default();
    eui_platform::logging::init_logging_default(
        &layout.log_dir(),
        &crate::config::resolve_log_level(settings.log_level.as_deref()),
    );
    let base_uri = file_cfg.base_uri.unwrap_or_else(|| {
        if eui_platform::env::is_fn_system() {
            let app = std::env::var("TRIM_APPNAME")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "EasyTier-EUI".to_string());
            format!("/cgi/ThirdParty/{app}/index.cgi")
        } else {
            DEFAULT_BASE_URI.to_string()
        }
    });
    let dispatcher = match build_dispatcher(&layout, &base_uri) {
        Ok(d) => d,
        Err(e) => {
            tracing::error!("cgi init error: {e}");
            eprintln!("cgi init error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let handler = eui_http::CgiHandler::new(dispatcher);
    match handler.run_from_env() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tracing::error!("cgi error: {e}");
            eprintln!("cgi error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontend_source_priority_matches_design() {
        let layout = Layout::new("/tmp/eui-layout");
        let explicit = PathBuf::from("/custom/frontend");

        assert_eq!(
            select_frontend_source(&layout, Some(explicit.clone()), false, true),
            FrontendSource::Disk(explicit.clone())
        );
        assert_eq!(
            select_frontend_source(&layout, Some(explicit.clone()), true, true),
            FrontendSource::Disk(explicit)
        );
        // 新 fnOS 包内嵌前端；只有旧包/未启用 embed-frontend 时才读外置。
        assert_eq!(
            select_frontend_source(&layout, None, true, true),
            FrontendSource::Embedded
        );
        assert_eq!(
            select_frontend_source(&layout, None, true, false),
            FrontendSource::Disk(layout.frontend_dir())
        );
        // 默认优先内嵌。
        assert_eq!(
            select_frontend_source(&layout, None, false, true),
            FrontendSource::Embedded
        );
        // 无内嵌表时回退磁盘。
        assert_eq!(
            select_frontend_source(&layout, None, false, false),
            FrontendSource::Disk(layout.frontend_dir())
        );
    }

    #[cfg(feature = "serve")]
    fn rebind_released_port(addr: std::net::SocketAddr) -> std::io::Result<std::net::TcpListener> {
        // 并行测试或系统回收端口存在短暂竞态，短暂重试以区分“未释放”与“瞬时占用”。
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            match std::net::TcpListener::bind(addr) {
                Ok(listener) => return Ok(listener),
                Err(err)
                    if err.kind() == std::io::ErrorKind::AddrInUse
                        && std::time::Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(err) => return Err(err),
            }
        }
    }

    #[cfg(feature = "serve")]
    #[test]
    fn start_http_server_binds_random_port_and_stops() {
        let dir = std::env::temp_dir().join(format!(
            "eui-serve-lib-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let layout = Layout::new(dir.clone());
        let server = start_http_server(
            layout,
            ServeOptions {
                host: "127.0.0.1".to_string(),
                port: 0,
                base_uri: "/".to_string(),
                https: false,
                acquire_lock: false,
                recover_tasks: false,
                init_logging: false,
                fallback_to_random_port: false,
            },
        )
        .unwrap();
        let addr = server.addr;
        let mut stream = std::net::TcpStream::connect(addr).unwrap();
        use std::io::{Read, Write};
        write!(
            stream,
            "GET /api/settings/sys_info?keys=build_version HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut resp = String::new();
        stream.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
        assert!(resp.contains("\"code\":0"), "{resp}");
        drop(stream);
        server.stop();
        let rebound = rebind_released_port(addr);
        assert!(
            rebound.is_ok(),
            "stop 后端口应可重新绑定: {:?}",
            rebound.err()
        );
        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-serve-lib-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[cfg(feature = "serve")]
    #[test]
    fn start_http_server_falls_back_to_random_port_when_requested_port_in_use() {
        let dir = std::env::temp_dir().join(format!(
            "eui-serve-fallback-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let layout = Layout::new(dir.clone());
        let blocker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let occupied = blocker.local_addr().unwrap().port();

        let err = match start_http_server(
            layout.clone(),
            ServeOptions {
                host: "127.0.0.1".to_string(),
                port: occupied,
                base_uri: "/".to_string(),
                https: false,
                acquire_lock: false,
                recover_tasks: false,
                init_logging: false,
                fallback_to_random_port: false,
            },
        ) {
            Ok(_) => panic!("固定端口被占用且禁用回退时不应成功"),
            Err(err) => err,
        };
        assert!(err.contains("serve error:"), "{err}");

        let server = start_http_server(
            layout,
            ServeOptions {
                host: "127.0.0.1".to_string(),
                port: occupied,
                base_uri: "/".to_string(),
                https: false,
                acquire_lock: false,
                recover_tasks: false,
                init_logging: false,
                fallback_to_random_port: true,
            },
        )
        .unwrap();
        assert_ne!(server.addr.port(), occupied);
        let mut stream = std::net::TcpStream::connect(server.addr).unwrap();
        use std::io::{Read, Write};
        write!(
            stream,
            "GET /api/settings/sys_info?keys=build_version HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut resp = String::new();
        stream.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");

        server.stop();
        drop(blocker);
        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-serve-fallback-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[cfg(feature = "serve")]
    #[test]
    fn restart_rebinds_same_port_and_applies_https_setting() {
        let dir = std::env::temp_dir().join(format!(
            "eui-serve-restart-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let layout = Layout::new(dir.clone());
        layout.ensure_runtime_dirs().unwrap();
        let setting_file = layout.setting_file();
        let server = start_http_server(
            layout,
            ServeOptions {
                host: "127.0.0.1".to_string(),
                port: 0,
                base_uri: "/".to_string(),
                https: false,
                acquire_lock: false,
                recover_tasks: false,
                init_logging: false,
                fallback_to_random_port: false,
            },
        )
        .unwrap();
        let addr = server.addr;

        let http_get = |addr: std::net::SocketAddr| -> String {
            use std::io::{Read, Write};
            let mut stream = std::net::TcpStream::connect(addr).unwrap();
            write!(
                stream,
                "GET /api/settings/sys_info?keys=build_version HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            let mut resp = String::new();
            stream.read_to_string(&mut resp).unwrap();
            resp
        };
        let resp = http_get(addr);
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
        assert!(!server.https_enabled());

        // 开启 HTTPS 后同端口重建：明文请求被 301 到 https。
        std::fs::write(&setting_file, r#"{"https_enabled":true}"#).unwrap();
        server.restart().unwrap();
        assert_eq!(server.addr, addr);
        assert!(server.https_enabled());
        let resp = http_get(addr);
        assert!(resp.starts_with("HTTP/1.1 301 Moved Permanently"), "{resp}");

        // 关闭 HTTPS 后再次重建：同端口恢复纯 HTTP。
        std::fs::write(&setting_file, r#"{"https_enabled":false}"#).unwrap();
        server.restart().unwrap();
        assert_eq!(server.addr, addr);
        assert!(!server.https_enabled());
        let resp = http_get(addr);
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");

        server.stop();
        let rebound = rebind_released_port(addr);
        assert!(
            rebound.is_ok(),
            "stop 后端口应可重新绑定: {:?}",
            rebound.err()
        );
        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-serve-restart-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
