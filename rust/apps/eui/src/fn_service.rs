//! `eui fn-service <start|stop|status>`：飞牛 fnOS 生命周期入口。
//!
//! 供 `EasyTier-EUI/cmd/main` 与 `EasyTier-EUI.User/cmd/main` 调用，替代旧版
//! `backend/.venv/bin/python3 -m utils.fn_service`。

use std::process::ExitCode;

use eui_config::Layout;
use eui_service::lifecycle::fnos;
use eui_service::stun::StunService;
use eui_service::InstanceService;

/// 执行 `eui fn-service` 子命令。
pub fn run_cli(action: Option<&str>) -> ExitCode {
    let Some(action) = action else {
        eprintln!("usage: eui fn-service [start|stop|status]");
        return ExitCode::FAILURE;
    };
    let layout = crate::layout::layout_from_env();
    match action {
        "status" => match fnos::status(&layout) {
            Ok(code) => ExitCode::from(code as u8),
            Err(e) => {
                eprintln!("eui fn-service status: {e}");
                ExitCode::FAILURE
            }
        },
        "start" => finish(with_instance_service(&layout, |instances, stun, facade| {
            fnos::start(&layout, instances, stun, facade)
        })),
        "stop" => finish(with_instance_service(
            &layout,
            |instances, stun, _facade| fnos::stop(&layout, instances, stun),
        )),
        _ => {
            eprintln!("unknown fn-service action: {action}");
            eprintln!("usage: eui fn-service [start|stop|status]");
            ExitCode::FAILURE
        }
    }
}

fn with_instance_service<T>(
    layout: &Layout,
    f: impl FnOnce(
        &InstanceService<'_>,
        &StunService,
        &eui_et::EtFacade,
    ) -> Result<T, eui_domain::CoreError>,
) -> Result<T, String> {
    let ext = if cfg!(target_os = "windows") {
        ".exe"
    } else {
        ""
    };
    let cli = layout.resolve_core_file(&format!("easytier-cli{ext}"));
    let core = layout.resolve_core_file(&format!("easytier-core{ext}"));
    let facade = crate::compose::compose_auto(layout, &cli, &core).map_err(|e| e.to_string())?;
    let instances = InstanceService::new(layout, &facade);
    let stun = StunService::new(layout);
    f(&instances, &stun, &facade).map_err(|e| e.to_string())
}

fn finish(result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("eui fn-service: {e}");
            ExitCode::FAILURE
        }
    }
}
