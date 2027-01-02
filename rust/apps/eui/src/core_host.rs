//! 共享 `core-host` 启动逻辑（`eui core-host` 与桌面 `--core-host` 子进程复用）。

use eui_config::Layout;

fn endpoint_from_override(s: String) -> eui_core_host::Endpoint {
    #[cfg(windows)]
    {
        eui_core_host::Endpoint::named_pipe(s)
    }
    #[cfg(unix)]
    {
        eui_core_host::Endpoint::unix_socket(std::path::PathBuf::from(s))
    }
}

fn ffi_candidates(layout: &Layout, explicit: Option<String>) -> Vec<std::path::PathBuf> {
    if let Some(p) = explicit {
        return vec![std::path::PathBuf::from(p)];
    }
    let ext = if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    };
    let core_path = layout.resolve_core_file(&format!("easytier-core{ext}"));
    let mut out = vec![crate::compose::ffi_lib_path(&core_path)];
    // 契约目录：`core/<version>/<target-triple>/libeasytier_ffi.*`（按版本/三元组排序取最后可用）。
    if let Ok(entries) = std::fs::read_dir(layout.core_dir()) {
        let mut version_dirs: Vec<std::path::PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        version_dirs.sort();
        for vdir in version_dirs {
            if let Ok(triples) = std::fs::read_dir(&vdir) {
                let mut triple_dirs: Vec<std::path::PathBuf> = triples
                    .flatten()
                    .map(|e| e.path())
                    .filter(|p| p.is_dir())
                    .collect();
                triple_dirs.sort();
                for tdir in triple_dirs {
                    let candidate = tdir.join(crate::compose::ffi_lib_name());
                    if candidate.exists() {
                        out.push(candidate);
                    }
                }
            }
        }
    }
    out.reverse();
    out
}

/// 按显式参数/环境变量启动 `core-host`，阻塞直到收到退出信号或 `shutdown` 请求。
pub fn run_core_host_with(
    layout: &Layout,
    explicit_lib: Option<String>,
    endpoint_override: Option<String>,
) -> Result<(), String> {
    let settings =
        eui_config::settings::AppSettings::load(&layout.setting_file()).unwrap_or_default();
    eui_platform::logging::init_logging_default(
        &layout.log_dir(),
        &crate::config::resolve_log_level(settings.log_level.as_deref()),
    );
    std::fs::create_dir_all(layout.data_dir())
        .map_err(|e| format!("core-host prepare data dir error: {e}"))?;
    let _instance_lock = match eui_platform::single_instance::SingleInstanceGuard::acquire(
        &layout.data_dir().join("core-host.lock"),
    ) {
        Ok(Some(guard)) => guard,
        Ok(None) => return Err("another instance is already running".to_string()),
        Err(e) => return Err(format!("core-host lock error: {e}")),
    };
    let explicit = explicit_lib
        .filter(|s| !s.is_empty())
        .or_else(|| std::env::var("EUI_FFI_LIB").ok().filter(|s| !s.is_empty()));
    let candidates = ffi_candidates(layout, explicit);
    let ffi = eui_et_ffi::FfiAdapter::load_first(&candidates)
        .map_err(|e| format!("core-host ffi load error: {e}"))?;
    let endpoint_override = endpoint_override.filter(|s| !s.is_empty()).or_else(|| {
        std::env::var("EUI_CORE_HOST_ENDPOINT")
            .ok()
            .filter(|s| !s.is_empty())
    });
    let endpoint = match endpoint_override {
        Some(s) => endpoint_from_override(s),
        None => eui_core_host::Endpoint::for_data_dir(&layout.data_dir()),
    };
    let host = std::sync::Arc::new(eui_core_host::CoreHost::new(std::sync::Arc::new(ffi)));
    tracing::info!("core-host 启动，开始提供 FFI IPC 服务");
    eui_platform::signal::install_shutdown_handler().ok();
    let watcher_host = std::sync::Arc::clone(&host);
    let watcher_endpoint = endpoint.clone();
    let watcher = std::thread::spawn(move || {
        while !watcher_host.is_shutdown() {
            if eui_platform::signal::shutdown_requested() {
                watcher_host.request_shutdown();
                // 主动连接一次，唤醒阻塞在 accept（Windows ConnectNamedPipe）上的服务循环。
                if let Ok(wake) = eui_core_host::ipc::connect(&watcher_endpoint) {
                    drop(wake);
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    });
    let result = std::sync::Arc::clone(&host).serve(endpoint);
    // serve 可能因监听失败提前返回；通知 watcher 退出，避免 join 永久阻塞。
    host.request_shutdown();
    let _ = watcher.join();
    result.map_err(|e| format!("core-host serve error: {e}"))
}

/// 仅按环境变量启动（`eui core-host` / 桌面隐藏子命令）。
pub fn run_core_host(layout: &Layout) -> Result<(), String> {
    run_core_host_with(layout, None, None)
}

/// 当前布局对应的 FFI 宿主 IPC 端点是否已就绪（桌面端等待子进程使用）。
pub fn endpoint_available_for(layout: &Layout) -> bool {
    eui_core_host::endpoint_available(&eui_core_host::Endpoint::for_data_dir(&layout.data_dir()))
}

/// 当前设置是否请求 `et_mode = "ffi"`（桌面端据此启动 `--core-host` 子进程）。
pub fn wants_core_host(layout: &Layout) -> bool {
    let settings =
        eui_config::settings::AppSettings::load(&layout.setting_file()).unwrap_or_default();
    settings.et_mode.as_deref() == Some("ffi")
}
