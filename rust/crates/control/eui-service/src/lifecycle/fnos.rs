//! fnOS 生命周期（对齐 `backend/utils/fn_service.py`）。
//!
//! - `status`：读取 `fn_check.txt` 中的开机标识，与当前 boot_id 比较；
//!   返回 0 表示运行中（含旧版开机时间数字迁移），3 表示未运行。
//! - `start`：清理旧版错误注册的系统服务，启动自启实例与 STUN，写入开机标识。
//! - `stop`：停止实例与 STUN，删除开机标识文件。

use std::path::Path;

use eui_config::Layout;
use eui_domain::CoreError;
use eui_et::adapter::ServiceStatus;
use eui_et::EtFacade;
use eui_platform::boot;

use crate::et_run_info;
use crate::service::InstanceService;
use crate::stun::StunService;

/// 应用运行中（fnOS `cmd/main status` 返回 0）。
pub const STATUS_RUNNING: i32 = 0;
/// 应用未运行（fnOS `cmd/main status` 返回 3）。
pub const STATUS_STOPPED: i32 = 3;

/// 查询 fnOS 应用状态（不含副作用，旧版开机时间迁移除外）。
pub fn status(layout: &Layout) -> Result<i32, String> {
    let current = boot::boot_identity().map_err(|e| format!("获取开机标识失败: {e}"))?;
    let boot_time = boot::boot_time_secs();
    status_with(&layout.fn_check_file(), &current, boot_time)
        .map_err(|e| format!("读取或迁移 fn_check.txt 失败: {e}"))
}

fn status_with(
    check_file: &Path,
    current: &str,
    current_boot_time: Option<f64>,
) -> std::io::Result<i32> {
    let recorded = match std::fs::read_to_string(check_file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(STATUS_STOPPED),
        Err(e) => return Err(e),
    };
    let recorded = recorded.trim();
    if recorded == current {
        return Ok(STATUS_RUNNING);
    }
    // 兼容自升级：旧版写入的是开机时间数字，迁移为 boot_id 并判定运行中。
    if let Some(legacy_boot_time) = boot::legacy_boot_time(recorded) {
        if let Some(current_boot_time) = current_boot_time {
            if (legacy_boot_time - current_boot_time).abs() < 2.0 {
                std::fs::write(check_file, current)?;
                return Ok(STATUS_RUNNING);
            }
        }
    }
    Ok(STATUS_STOPPED)
}

/// 启动自启实例与 STUN，并写入开机标识。
pub fn start(
    layout: &Layout,
    instances: &InstanceService<'_>,
    stun: &StunService,
    facade: &EtFacade,
) -> Result<(), CoreError> {
    std::fs::create_dir_all(layout.config_dir())?;
    std::fs::create_dir_all(layout.data_dir())?;
    cleanup_legacy_system_service(layout, facade)?;
    instances.start_all()?;
    stun.start_enable();
    let current = boot::boot_identity()?;
    std::fs::write(layout.fn_check_file(), current)?;
    Ok(())
}

/// 停止运行中的实例与 STUN，并删除开机标识。
pub fn stop(
    layout: &Layout,
    instances: &InstanceService<'_>,
    stun: &StunService,
) -> Result<(), CoreError> {
    instances.stop_all()?;
    stun.stop_all();
    match std::fs::remove_file(layout.fn_check_file()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(CoreError::Io(e)),
    }
}

fn is_standard_app() -> bool {
    if let Ok(app) = std::env::var("TRIM_APPNAME") {
        if !app.is_empty() {
            return app == "EasyTier-EUI";
        }
    }
    std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().contains("/EasyTier-EUI/"))
        .unwrap_or(false)
}

/// 修复旧版 3.0 错误注册的系统服务（仅标准版 `EasyTier-EUI`）。
fn cleanup_legacy_system_service(layout: &Layout, facade: &EtFacade) -> Result<(), CoreError> {
    if !is_standard_app() {
        return Ok(());
    }
    if let Some(control) = facade.system_service_for_cleanup() {
        if let Ok(status) = control.service_status() {
            if status != ServiceStatus::NotInstalled {
                let _ = control.uninstall();
            }
        }
    }
    for (profile, info) in et_run_info::get_all(layout) {
        if info.use_system_service {
            et_run_info::save(layout, &profile, None, None, Some(false), None)?;
        }
    }
    terminate_legacy_core_processes();
    Ok(())
}

#[cfg(target_os = "linux")]
fn terminate_legacy_core_processes() {
    const LEGACY_CORE_MARKER: &str = "/var/apps/EasyTier-EUI/target/bin/easytier-core";
    let self_pid = std::process::id();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(pid) = name.to_string_lossy().parse::<u32>().ok() else {
            continue;
        };
        if pid == self_pid {
            continue;
        }
        let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) else {
            continue;
        };
        let matched = cmdline
            .split(|b| *b == 0)
            .any(|arg| String::from_utf8_lossy(arg).contains(LEGACY_CORE_MARKER));
        if matched {
            // SAFETY: 仅向精确匹配旧版 EasyTier-EUI 核心路径的进程发送 SIGKILL。
            unsafe {
                libc::kill(pid as libc::pid_t, libc::SIGKILL);
            }
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn terminate_legacy_core_processes() {}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "eui-fnos-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn status_missing_and_matching_boot_id() {
        let dir = temp_dir("status");
        let file = dir.join("fn_check.txt");
        assert_eq!(status_with(&file, "boot-a", Some(100.0)).unwrap(), 3);

        std::fs::write(&file, "boot-a\n").unwrap();
        assert_eq!(status_with(&file, "boot-a", Some(100.0)).unwrap(), 0);

        std::fs::write(&file, "boot-old").unwrap();
        assert_eq!(status_with(&file, "boot-a", Some(100.0)).unwrap(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_migrates_legacy_boot_time_near_current() {
        let dir = temp_dir("legacy-near");
        let file = dir.join("fn_check.txt");
        std::fs::write(&file, "1700000000.0").unwrap();
        assert_eq!(status_with(&file, "boot-a", Some(1700000001.0)).unwrap(), 0);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "boot-a");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn status_rejects_legacy_boot_time_far_from_current() {
        let dir = temp_dir("legacy-far");
        let file = dir.join("fn_check.txt");
        std::fs::write(&file, "1700000000.0").unwrap();
        assert_eq!(status_with(&file, "boot-a", Some(1700000100.0)).unwrap(), 3);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "1700000000.0");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
