//! 桌面/系统级开机任务统一执行入口。
//!
//! 当前仅执行固定任务：`boot_tasks.json.tasks.stun == true` 时调用
//! `StunService::start_enable()`（启动 `stun.json` 中 `status=1` 的配置）。
//! 不接收 STUN ID，也不调用 `InstanceService::start_all()`（组网自启由内核服务负责）。

use eui_config::boot_tasks::BootTasks;
use eui_config::Layout;

use crate::stun::StunService;

/// 执行 `boot_tasks.json` 中启用的固定任务。
///
/// 无配置/任务关闭时直接成功返回；配置文件读取失败时返回错误。
pub fn run_boot_tasks(layout: &Layout) -> Result<(), String> {
    let path = layout.boot_tasks_file();
    let tasks = BootTasks::load(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let ran = run_boot_tasks_with(&tasks, || {
        StunService::new(layout).start_enable();
    });
    if ran {
        tracing::info!("boot tasks: 已执行 STUN 恢复");
    } else {
        tracing::info!("boot tasks: 无需执行任务");
    }
    Ok(())
}

/// 可单测的任务分发：仅当 `tasks.stun == true` 时调用传入的 STUN 启动函数。
pub fn run_boot_tasks_with(tasks: &BootTasks, start_stun: impl FnOnce()) -> bool {
    if tasks.stun_enabled() {
        start_stun();
        true
    } else {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    #[test]
    fn disabled_or_missing_stun_does_not_start() {
        let mut tasks = BootTasks::default();
        let calls = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&calls);
        assert!(!run_boot_tasks_with(&tasks, || {
            c.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        tasks.set_stun(false);
        assert!(!run_boot_tasks_with(&tasks, || {
            c.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn enabled_stun_invokes_starter_once() {
        let mut tasks = BootTasks::default();
        tasks.set_stun(true);
        let calls = Arc::new(AtomicUsize::new(0));
        let c = Arc::clone(&calls);
        assert!(run_boot_tasks_with(&tasks, || {
            c.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn run_boot_tasks_succeeds_when_no_config_exists() {
        let dir = std::env::temp_dir().join(format!(
            "eui-boot-runner-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let layout = Layout::new(&dir);
        std::fs::create_dir_all(layout.data_dir()).unwrap();
        run_boot_tasks(&layout).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
