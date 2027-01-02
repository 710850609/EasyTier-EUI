//! `eui start-all` / `eui stop-all`：跨平台服务生命周期入口（对齐 fnOS 启停语义）。
//!
//! - `start-all`：启动 `et_run.json` 中标记自启的组网实例，并启动 `status=1` 的 STUN。
//! - `stop-all`：停止全部组网实例并停止全部 STUN 进程（保留配置状态）。
use std::process::ExitCode;

use eui_config::Layout;
use eui_service::stun::StunService;
use eui_service::InstanceService;

pub fn run_start_all_cli() -> ExitCode {
    let layout = crate::layout::layout_from_env();
    eui_platform::logging::init_logging_default(&layout.log_dir(), "info");
    finish("eui start-all", start_all(&layout))
}

pub fn run_stop_all_cli() -> ExitCode {
    let layout = crate::layout::layout_from_env();
    eui_platform::logging::init_logging_default(&layout.log_dir(), "info");
    finish("eui stop-all", stop_all(&layout))
}

/// 在后台恢复自启组网与已启用 STUN，供无头 `eui serve` / 服务模式启动时调用；不阻塞 UI/HTTP 启动。
/// 桌面端用户登录后应调用 `spawn_start_boot_tasks`，只恢复 boot tasks（STUN）。
pub fn spawn_start_all(layout: Layout) {
    let _ = std::thread::Builder::new()
        .name("eui-startup".to_string())
        .spawn(move || {
            if let Err(e) = start_all(&layout) {
                tracing::warn!("startup start-all failed: {e}");
            }
        });
}

/// 桌面端启动时的后台恢复：只执行 `boot_tasks.json` 固定任务，不恢复组网实例。
pub fn spawn_start_boot_tasks(layout: Layout) {
    let _ = std::thread::Builder::new()
        .name("eui-boot-tasks".to_string())
        .spawn(move || {
            if let Err(e) = eui_service::boot_tasks::run_boot_tasks(&layout) {
                tracing::warn!("startup boot tasks failed: {e}");
            }
        });
}

fn start_all(layout: &Layout) -> Result<(), String> {
    with_instance_service(layout, |instances, stun| {
        let result = instances.start_all();
        stun.start_enable();
        let outcome = eui_service::openwrt::reconcile_for_instances(instances);
        if let Some(err) = outcome.error {
            tracing::warn!("OpenWrt 网络集成 reconcile 失败: {err}");
        }
        result.map(|_| ())
    })
}

fn stop_all(layout: &Layout) -> Result<(), String> {
    with_instance_service(layout, |instances, stun| {
        let result = instances.stop_all();
        stun.stop_all();
        let outcome = eui_service::openwrt::reconcile_for_instances(instances);
        if let Some(err) = outcome.error {
            tracing::warn!("OpenWrt 网络集成 reconcile 失败: {err}");
        }
        result.map(|_| ())
    })
}

pub fn run_openwrt_cleanup_cli() -> ExitCode {
    let layout = crate::layout::layout_from_env();
    eui_platform::logging::init_logging_default(&layout.log_dir(), "info");
    finish(
        "eui openwrt-cleanup",
        eui_service::openwrt::cleanup(&layout).map_err(|e| e.to_string()),
    )
}

pub(crate) fn with_instance_service<T>(
    layout: &Layout,
    f: impl FnOnce(&InstanceService<'_>, &StunService) -> Result<T, eui_domain::CoreError>,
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
    f(&instances, &stun).map_err(|e| e.to_string())
}

pub(crate) fn finish(prefix: &str, result: Result<(), String>) -> ExitCode {
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{prefix}: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_layout(tag: &str) -> Layout {
        let dir = std::env::temp_dir().join(format!(
            "eui-lifecycle-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("data")).unwrap();
        Layout::new(dir)
    }

    fn cleanup(layout: &Layout) {
        let dir = layout.base();
        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-lifecycle-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn start_all_and_stop_all_are_idempotent_on_empty_layout() {
        let layout = temp_layout("empty");
        start_all(&layout).unwrap();
        start_all(&layout).unwrap();
        stop_all(&layout).unwrap();
        stop_all(&layout).unwrap();
        cleanup(&layout);
    }
}
