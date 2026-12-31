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
    let ext = if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    };
    let cli = layout.resolve_core_file(&format!("easytier-cli{ext}"));
    let core = layout.resolve_core_file(&format!("easytier-core{ext}"));
    let facade = crate::compose::compose_auto(layout, &cli, &core)?;
    let router = eui_service::ActionRouter::new(layout.clone(), facade);
    Ok(Dispatcher::with_frontend(
        resolve_frontend_source(layout),
        base_uri,
        Arc::new(router),
    ))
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
        }
    }
}

#[cfg(feature = "serve")]
pub struct RunningServer {
    pub addr: std::net::SocketAddr,
    shutdown: Option<eui_http::ServerShutdown>,
    _lock: Option<eui_platform::single_instance::SingleInstanceGuard>,
}

#[cfg(feature = "serve")]
impl RunningServer {
    pub fn stop(mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            shutdown.stop();
        }
    }
}

#[cfg(feature = "serve")]
fn prepare_runtime(
    layout: &Layout,
    acquire_lock: bool,
    recover_tasks: bool,
) -> Result<Option<eui_platform::single_instance::SingleInstanceGuard>, String> {
    std::fs::create_dir_all(layout.data_dir())
        .map_err(|e| format!("serve prepare data dir error: {e}"))?;
    let lock = if acquire_lock {
        match eui_platform::single_instance::SingleInstanceGuard::acquire_in(&layout.data_dir()) {
            Ok(Some(guard)) => Some(guard),
            Ok(None) => return Err("another instance is already running".to_string()),
            Err(e) => return Err(format!("serve lock error: {e}")),
        }
    } else {
        None
    };
    if recover_tasks {
        let _ = eui_service::download::recover_interrupted_tasks(layout);
    }
    Ok(lock)
}

/// 启动受管 HTTP/HTTPS 服务（进程内，可停止）。`port = 0` 时返回系统分配的随机端口。
#[cfg(feature = "serve")]
pub fn start_http_server(layout: Layout, options: ServeOptions) -> Result<RunningServer, String> {
    let settings =
        eui_config::settings::AppSettings::load(&layout.setting_file()).unwrap_or_default();
    if options.init_logging {
        eui_platform::logging::init_logging_default(
            &layout.log_dir(),
            &crate::config::resolve_log_level(settings.log_level.as_deref()),
        );
    }
    let lock = prepare_runtime(&layout, options.acquire_lock, options.recover_tasks)?;
    let dispatcher = build_dispatcher(&layout, &options.base_uri)
        .map_err(|e| format!("serve init error: {e}"))?;
    let server = if options.https {
        let cert_opts = eui_service::settings_service::https_cert_options();
        eui_http::https_cert::ensure_cert(
            &layout.https_cert_file(),
            &layout.https_key_file(),
            &cert_opts,
            false,
        )
        .map_err(|e| format!("serve https cert error: {e}"))?;
        eui_http::HttpServer::with_cert_files(
            dispatcher,
            &layout.https_cert_file(),
            &layout.https_key_file(),
        )
        .map_err(|e| format!("serve https init error: {e}"))?
    } else {
        eui_http::HttpServer::new(dispatcher)
    };
    let (addr, shutdown) = server
        .start_managed(&options.host, options.port)
        .map_err(|e| format!("serve error: {e}"))?;
    Ok(RunningServer {
        addr,
        shutdown: Some(shutdown),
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
    let _instance_lock = match prepare_runtime(&layout, true, true) {
        Ok(guard) => guard,
        Err(e) => {
            eprintln!("eui serve: {e}");
            return ExitCode::FAILURE;
        }
    };
    eui_platform::signal::install_shutdown_handler().ok();

    // 可选 Unix Socket 网关（`eui.toml` `[server].socket` 或 `EUI_SOCKET`）。
    // 与 TCP 监听并存：TCP 负责独立端口访问，UDS 负责同源 CGI 代理转发。
    #[cfg(unix)]
    let uds_server = if let Some(sock) = file_cfg.socket.clone() {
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
                eprintln!("serve init error: {e}");
                return ExitCode::FAILURE;
            }
        };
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
        let path = std::path::PathBuf::from(&sock);
        let thread = std::thread::Builder::new()
            .name("eui-http-uds".to_string())
            .spawn(move || {
                let result = server.serve(&path, shutdown);
                let _ = watcher.join();
                if let Err(e) = result {
                    eprintln!("serve unix error: {e}");
                }
            });
        match thread {
            Ok(t) => Some(t),
            Err(e) => {
                eprintln!("serve unix spawn error: {e}");
                return ExitCode::FAILURE;
            }
        }
    } else {
        None
    };
    #[cfg(not(unix))]
    if file_cfg.socket.is_some() {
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
    let https_enabled = !eui_platform::env::is_fn_system()
        && file_cfg
            .https
            .unwrap_or_else(|| settings.https_enabled.unwrap_or(false));
    let access_base_uri = base_uri.clone();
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
        },
    ) {
        Ok(server) => {
            println!("eui serve listening on {}", server.addr);
            let urls =
                eui_platform::access::access_urls(server.addr, &access_base_uri, https_enabled);
            println!("{}", eui_platform::access::format_access_info(&urls));
            while !eui_platform::signal::shutdown_requested() {
                std::thread::sleep(Duration::from_millis(50));
            }
            server.stop();
            #[cfg(unix)]
            if let Some(t) = uds_server {
                let _ = t.join();
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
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
            eprintln!("cgi init error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let handler = eui_http::CgiHandler::new(dispatcher);
    match handler.run_from_env() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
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
        server.stop();
        let rebound = std::net::TcpListener::bind(addr);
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
}
