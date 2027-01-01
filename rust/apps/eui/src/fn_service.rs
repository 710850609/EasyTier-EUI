//! `eui fn-service <start|stop|status>`：飞牛 fnOS 生命周期入口。
//!
//! 供 `EasyTier-EUI/cmd/main` 与 `EasyTier-EUI.User/cmd/main` 调用，替代旧版
//! `backend/.venv/bin/python3 -m utils.fn_service`。

use std::process::ExitCode;

use eui_service::lifecycle::fnos;

use crate::lifecycle_cli::{finish, with_instance_service};

/// 执行 `eui fn-service` 子命令。
pub fn run_cli(action: Option<&str>) -> ExitCode {
    let Some(action) = action else {
        eprintln!("usage: eui fn-service [start|stop|status]");
        return ExitCode::FAILURE;
    };
    let layout = crate::layout::layout_from_env();
    eui_platform::logging::init_logging_default(&layout.log_dir(), "info");
    match action {
        "status" => match fnos::status(&layout) {
            Ok(code) => ExitCode::from(code as u8),
            Err(e) => {
                eprintln!("eui fn-service status: {e}");
                ExitCode::FAILURE
            }
        },
        "start" => finish(
            "eui fn-service",
            with_instance_service(&layout, |instances, stun| {
                fnos::start(&layout, instances, stun)
            }),
        ),
        "stop" => finish(
            "eui fn-service",
            with_instance_service(&layout, |instances, stun| {
                fnos::stop(&layout, instances, stun)
            }),
        ),
        _ => {
            eprintln!("unknown fn-service action: {action}");
            eprintln!("usage: eui fn-service [start|stop|status]");
            ExitCode::FAILURE
        }
    }
}
