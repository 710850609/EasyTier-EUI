//! 桌面版系统级 STUN 开机自启开关（`boot_tasks.json` + 操作系统任务注册）。
//!
//! 仅桌面构建启用；开启/关闭通过提权执行同目录 `eui-boot-agent service install|uninstall`
//! 完成系统注册，并校验实际注册状态，失败时如实返回错误且不写入启用状态。

use std::path::{Path, PathBuf};

use eui_config::boot_tasks::BootTasks;
use eui_config::Layout;
use eui_http::dispatcher::{ApiError, Lang};
use eui_platform::boot_service::{self, BootServiceSpec};
use serde_json::{json, Value};

use crate::i18n::message;

pub fn is_desktop_build() -> bool {
    cfg!(feature = "desktop")
}

pub fn is_supported() -> bool {
    is_desktop_build() && boot_service::is_supported()
}

/// `GET /api/stun/get_boot_autostart` 数据。
pub fn get_status(layout: &Layout) -> Value {
    let supported = is_supported();
    let service_installed = supported && current_service_matches(layout);
    status_for(layout, supported, service_installed)
}

/// 当前系统任务是否仍指向当前主程序同目录的 agent 与当前数据目录。
///
/// 绿色版移动目录、替换 agent 路径或任务被手工删除时返回 false，前端据此提示重新开启。
fn current_service_matches(layout: &Layout) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let agent = agent_path_next_to(&exe);
    let Ok(home) = std::path::absolute(layout.base()) else {
        return false;
    };
    let Ok(spec) = BootServiceSpec::new(&agent, &home) else {
        return false;
    };
    boot_service::installed_matches(&spec)
}

fn status_for(layout: &Layout, supported: bool, service_installed: bool) -> Value {
    let enabled = if supported {
        BootTasks::load(&layout.boot_tasks_file())
            .map(|tasks| tasks.stun_enabled())
            .unwrap_or(false)
    } else {
        false
    };
    json!({
        "supported": supported,
        "enabled": enabled,
        "service_installed": supported && service_installed,
    })
}

/// 同目录 `eui-boot-agent` 路径（Windows 为 `.exe`）。
pub fn agent_path_next_to(exe: &Path) -> PathBuf {
    let name = if cfg!(windows) {
        "eui-boot-agent.exe"
    } else {
        "eui-boot-agent"
    };
    exe.parent()
        .map(|dir| dir.join(name))
        .unwrap_or_else(|| PathBuf::from(name))
}

/// `POST /api/stun/set_boot_autostart`。
pub fn set_boot_autostart(layout: &Layout, params: &Value, lang: Lang) -> Result<Value, ApiError> {
    let enabled = match params.get("enabled") {
        Some(Value::Bool(v)) => *v,
        Some(Value::String(s)) if s.eq_ignore_ascii_case("true") => true,
        Some(Value::String(s)) if s.eq_ignore_ascii_case("false") => false,
        _ => {
            return Err(ApiError::biz(message(
                lang,
                "stun.bootAutostartInvalidParam",
                &[],
            )))
        }
    };
    if !is_supported() {
        return Err(ApiError::biz(message(
            lang,
            "stun.bootAutostartUnsupported",
            &[],
        )));
    }
    if enabled {
        enable(layout, lang)?;
    } else {
        disable(layout, lang)?;
    }
    Ok(get_status(layout))
}

fn enable(layout: &Layout, lang: Lang) -> Result<(), ApiError> {
    let exe = std::env::current_exe().map_err(|e| failed(lang, &e.to_string()))?;
    let agent = agent_path_next_to(&exe);
    if !agent.is_file() {
        tracing::warn!("未找到开机启动代理: {}", agent.display());
        return Err(ApiError::biz(message(
            lang,
            "stun.bootAutostartAgentMissing",
            &[],
        )));
    }
    let home = absolute_home(layout.base()).map_err(|e| failed(lang, &e.to_string()))?;
    let spec = BootServiceSpec::new(&agent, &home).map_err(|e| failed(lang, &e.to_string()))?;
    tracing::info!(
        "注册系统级开机自启: agent={} home={}",
        spec.agent.display(),
        spec.home.display()
    );
    elevate_agent(
        &agent,
        &[
            "service".to_string(),
            "install".to_string(),
            "--home".to_string(),
            home.to_string_lossy().into_owned(),
        ],
        lang,
    )?;
    if !boot_service::is_installed() {
        return Err(ApiError::biz(message(
            lang,
            "stun.bootAutostartVerifyFailed",
            &[],
        )));
    }

    let path = layout.boot_tasks_file();
    let mut tasks = BootTasks::load(&path).map_err(|e| failed(lang, &e.to_string()))?;
    tasks.set_stun(true);
    if let Err(e) = tasks.save(&path) {
        // 配置落盘失败则回滚系统注册，避免界面显示关闭但系统仍会启动。
        let _ = eui_platform::privilege::run_elevated_wait(
            &agent,
            &[
                "service".to_string(),
                "uninstall".to_string(),
                "--home".to_string(),
                home.to_string_lossy().into_owned(),
            ],
        );
        return Err(failed(lang, &e.to_string()));
    }
    tracing::info!("已开启 STUN 系统级开机自启");
    Ok(())
}

fn disable(layout: &Layout, lang: Lang) -> Result<(), ApiError> {
    let path = layout.boot_tasks_file();
    if boot_service::is_installed() {
        let exe = std::env::current_exe().map_err(|e| failed(lang, &e.to_string()))?;
        let agent = agent_path_next_to(&exe);
        if !agent.is_file() {
            tracing::warn!("未找到开机启动代理: {}", agent.display());
            return Err(ApiError::biz(message(
                lang,
                "stun.bootAutostartAgentMissing",
                &[],
            )));
        }
        let home = absolute_home(layout.base()).map_err(|e| failed(lang, &e.to_string()))?;
        elevate_agent(
            &agent,
            &[
                "service".to_string(),
                "uninstall".to_string(),
                "--home".to_string(),
                home.to_string_lossy().into_owned(),
            ],
            lang,
        )?;
        if boot_service::is_installed() {
            return Err(ApiError::biz(message(
                lang,
                "stun.bootAutostartVerifyFailed",
                &[],
            )));
        }
    }
    let mut tasks = BootTasks::load(&path).map_err(|e| failed(lang, &e.to_string()))?;
    tasks.set_stun(false);
    tasks
        .save(&path)
        .map_err(|e| failed(lang, &e.to_string()))?;
    tracing::info!("已关闭 STUN 系统级开机自启");
    Ok(())
}

fn elevate_agent(agent: &Path, args: &[String], lang: Lang) -> Result<(), ApiError> {
    eui_platform::privilege::run_elevated_wait(agent, args).map_err(|e| {
        tracing::warn!("提权执行 boot agent 失败: {e}");
        failed(lang, &e.to_string())
    })
}

fn failed(lang: Lang, error: &str) -> ApiError {
    ApiError::biz(message(
        lang,
        "stun.bootAutostartFailed",
        &[("error", error)],
    ))
}

fn absolute_home(base: &Path) -> std::io::Result<PathBuf> {
    let home = std::path::absolute(base)?;
    std::fs::create_dir_all(&home)?;
    Ok(home)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_layout(tag: &str) -> (PathBuf, Layout) {
        let dir = std::env::temp_dir().join(format!(
            "eui-boot-autostart-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let layout = Layout::new(&dir);
        (dir, layout)
    }

    #[test]
    fn status_has_fixed_contract_fields() {
        let (dir, layout) = temp_layout("status");
        let status = status_for(&layout, false, true);
        assert_eq!(status["supported"], false);
        assert_eq!(status["enabled"], false);
        assert_eq!(status["service_installed"], false);

        let mut tasks = BootTasks::default();
        tasks.set_stun(true);
        tasks.save(&layout.boot_tasks_file()).unwrap();
        let status = status_for(&layout, true, true);
        assert_eq!(status["supported"], true);
        assert_eq!(status["enabled"], true);
        assert_eq!(status["service_installed"], true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn agent_path_is_sibling_of_main_executable() {
        let exe = Path::new("/opt/EasyTier-EUI/eui-desktop");
        let expected = if cfg!(windows) {
            PathBuf::from("/opt/EasyTier-EUI/eui-boot-agent.exe")
        } else {
            PathBuf::from("/opt/EasyTier-EUI/eui-boot-agent")
        };
        assert_eq!(agent_path_next_to(exe), expected);
    }

    #[test]
    fn non_desktop_build_reports_unsupported() {
        if cfg!(feature = "desktop") {
            return;
        }
        let (dir, layout) = temp_layout("unsupported");
        let status = get_status(&layout);
        assert_eq!(status["supported"], false);
        let err = set_boot_autostart(&layout, &json!({"enabled": true}), Lang::EnUs).unwrap_err();
        assert_eq!(err.status, 200);
        assert!(err.message.contains("not supported"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn invalid_param_rejected_before_platform_check() {
        let (dir, layout) = temp_layout("param");
        let err = set_boot_autostart(&layout, &json!({}), Lang::EnUs).unwrap_err();
        assert_eq!(err.status, 200);
        assert!(!err.message.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
