//! `eui` 入口：子命令分发（serve / cgi / core-host，按 feature 裁剪）。

use std::process::ExitCode;

#[cfg(feature = "core-host")]
fn core_host_arg() -> Option<String> {
    std::env::args().nth(2).filter(|a| !a.starts_with("--"))
}

fn print_usage() {
    eprintln!(
        "usage: eui [serve|stop|start-all|stop-all|openwrt-cleanup|cgi|cgi-proxy|fn-service|core-host|--version]"
    );
    eprintln!(
        "  env: EUI_HOME/EUI_BASE_DIR, EUI_HOST, EUI_PORT, EUI_BASE_URI, EUI_HTTPS, EUI_SOCKET,"
    );
    eprintln!("       EUI_CGI_PROXY_SOCKET, EUI_FRONTEND_DIR, EUI_FFI_LIB, EUI_CORE_HOST_ENDPOINT");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("serve");

    match cmd {
        "--version" | "-V" => {
            println!("eui {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        "--help" | "-h" | "help" => {
            print_usage();
            ExitCode::SUCCESS
        }
        "serve" => {
            #[cfg(feature = "serve")]
            {
                eui::serve::run_serve_cli()
            }
            #[cfg(not(feature = "serve"))]
            {
                eprintln!("serve feature not compiled");
                ExitCode::FAILURE
            }
        }
        "stop" => {
            #[cfg(feature = "serve")]
            {
                eui::serve::run_stop_cli()
            }
            #[cfg(not(feature = "serve"))]
            {
                eprintln!("serve feature not compiled");
                ExitCode::FAILURE
            }
        }
        "start-all" => {
            #[cfg(feature = "fn-service")]
            {
                eui::lifecycle_cli::run_start_all_cli()
            }
            #[cfg(not(feature = "fn-service"))]
            {
                eprintln!("fn-service feature not compiled");
                ExitCode::FAILURE
            }
        }
        "stop-all" => {
            #[cfg(feature = "fn-service")]
            {
                eui::lifecycle_cli::run_stop_all_cli()
            }
            #[cfg(not(feature = "fn-service"))]
            {
                eprintln!("fn-service feature not compiled");
                ExitCode::FAILURE
            }
        }
        "openwrt-cleanup" => {
            #[cfg(feature = "fn-service")]
            {
                eui::lifecycle_cli::run_openwrt_cleanup_cli()
            }
            #[cfg(not(feature = "fn-service"))]
            {
                eprintln!("fn-service feature not compiled");
                ExitCode::FAILURE
            }
        }
        "cgi" => {
            #[cfg(feature = "cgi")]
            {
                eui::serve::run_cgi_cli()
            }
            #[cfg(not(feature = "cgi"))]
            {
                eprintln!("cgi feature not compiled");
                ExitCode::FAILURE
            }
        }
        "cgi-proxy" => {
            #[cfg(all(feature = "cgi-proxy", unix))]
            {
                let socket = std::env::var("EUI_CGI_PROXY_SOCKET")
                    .ok()
                    .filter(|s| !s.trim().is_empty())
                    .map(std::path::PathBuf::from)
                    .unwrap_or_else(|| std::path::PathBuf::from(eui_http::default_socket_path()));
                match eui_http::run_proxy_from_env(&socket) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("cgi-proxy error: {e}");
                        ExitCode::FAILURE
                    }
                }
            }
            #[cfg(not(all(feature = "cgi-proxy", unix)))]
            {
                eprintln!("cgi-proxy feature not compiled");
                ExitCode::FAILURE
            }
        }
        "fn-service" | "fn_service" => {
            #[cfg(feature = "fn-service")]
            {
                let action = std::env::args().nth(2);
                eui::fn_service::run_cli(action.as_deref())
            }
            #[cfg(not(feature = "fn-service"))]
            {
                eprintln!("fn-service feature not compiled");
                ExitCode::FAILURE
            }
        }
        "core-host" => {
            #[cfg(feature = "core-host")]
            {
                let layout = eui::layout::layout_from_env();
                match eui::core_host::run_core_host_with(&layout, core_host_arg(), None) {
                    Ok(()) => ExitCode::SUCCESS,
                    Err(e) => {
                        eprintln!("eui core-host: {e}");
                        ExitCode::FAILURE
                    }
                }
            }
            #[cfg(not(feature = "core-host"))]
            {
                eprintln!("core-host feature not compiled");
                ExitCode::FAILURE
            }
        }
        _ => {
            eprintln!("unknown command: {cmd}");
            print_usage();
            ExitCode::FAILURE
        }
    }
}
