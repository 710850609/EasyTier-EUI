//! `eui-boot-agent`：轻量一次性系统级开机任务代理。
//!
//! - `eui-boot-agent --home <绝对数据目录>`：读取 `<base>/data/boot_tasks.json`，
//!   仅执行代码内置固定 handler（当前仅 STUN），执行完即退出；
//! - `eui-boot-agent service install|uninstall --home <绝对数据目录>`：由桌面端通过
//!   管理员授权调用，注册/卸载系统级开机任务（任务命令固定为 agent 本身 + `--home`）。
//!
//! 不依赖 Tauri/WebView/HTTP 服务，不读取/执行任何任意命令，也不接管组网自启。

use std::path::{Path, PathBuf};

use eui_config::Layout;
use eui_platform::boot_service::{self, BootServiceSpec};

pub const USAGE: &str = "usage: eui-boot-agent [--home <absolute data dir>] | eui-boot-agent service install|uninstall --home <absolute data dir>";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Run { home: Option<PathBuf> },
    ServiceInstall { home: PathBuf },
    ServiceUninstall { home: PathBuf },
}

pub fn parse_args(args: &[String]) -> Result<Command, String> {
    if args.first().map(String::as_str) == Some("service") {
        let action = args
            .get(1)
            .map(String::as_str)
            .ok_or_else(|| "service requires install or uninstall".to_string())?;
        if action != "install" && action != "uninstall" {
            return Err(format!("unknown service action: {action}"));
        }
        let home = parse_home_arg(&args[2..], true)?
            .ok_or_else(|| "service requires --home".to_string())?;
        if action == "install" {
            Ok(Command::ServiceInstall { home })
        } else {
            Ok(Command::ServiceUninstall { home })
        }
    } else {
        let home = parse_home_arg(args, false)?;
        Ok(Command::Run { home })
    }
}

fn parse_home_arg(args: &[String], required: bool) -> Result<Option<PathBuf>, String> {
    let mut home: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        let arg = &args[i];
        let value = if arg == "--home" {
            i += 1;
            args.get(i)
                .ok_or_else(|| "--home requires a path".to_string())?
                .clone()
        } else if let Some(v) = arg.strip_prefix("--home=") {
            v.to_string()
        } else {
            return Err(format!("unknown argument: {arg}"));
        };
        if home.is_some() {
            return Err("--home specified more than once".to_string());
        }
        let path = PathBuf::from(value);
        if !path.is_absolute() {
            return Err(format!(
                "--home must be an absolute path: {}",
                path.display()
            ));
        }
        home = Some(path);
        i += 1;
    }
    if required && home.is_none() {
        return Err("--home is required".to_string());
    }
    Ok(home)
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// 默认布局解析（未传 `--home` 时）：
/// `EUI_HOME` > `EUI_BASE_DIR` > macOS Application Support > 可执行文件目录 > `.`。
fn resolve_base_dir_with(
    env_home: Option<PathBuf>,
    env_base: Option<PathBuf>,
    macos: bool,
    exe_dir: Option<PathBuf>,
    home_dir: Option<PathBuf>,
) -> PathBuf {
    if let Some(path) = env_home {
        return path;
    }
    if let Some(path) = env_base {
        return path;
    }
    if macos {
        if let Some(home) = home_dir {
            return home
                .join("Library")
                .join("Application Support")
                .join("EasyTier-EUI");
        }
    }
    if let Some(dir) = exe_dir {
        return dir;
    }
    PathBuf::from(".")
}

pub fn resolve_default_base_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    resolve_base_dir_with(
        env_path("EUI_HOME"),
        env_path("EUI_BASE_DIR"),
        cfg!(target_os = "macos"),
        exe_dir,
        env_path("HOME"),
    )
}

pub fn run_cli(args: &[String]) -> Result<(), String> {
    match parse_args(args)? {
        Command::Run { home } => {
            let base = home.unwrap_or_else(resolve_default_base_dir);
            let layout = Layout::new(base);
            tracing::info!("eui-boot-agent run: base={}", layout.base().display());
            eui_service::boot_tasks::run_boot_tasks(&layout)
        }
        Command::ServiceInstall { home } => {
            let agent =
                std::env::current_exe().map_err(|e| format!("resolve current executable: {e}"))?;
            let spec = BootServiceSpec::new(&agent, &home).map_err(|e| e.to_string())?;
            boot_service::install(&spec).map_err(|e| e.to_string())
        }
        Command::ServiceUninstall { home } => {
            let _ = home;
            boot_service::uninstall().map_err(|e| e.to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "eui-boot-agent-{tag}-{}-{}",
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
    fn parses_run_and_service_commands() {
        assert_eq!(parse_args(&[]).unwrap(), Command::Run { home: None });
        let home = temp_dir("parse");
        let args = vec!["--home".to_string(), home.to_string_lossy().into_owned()];
        assert_eq!(
            parse_args(&args).unwrap(),
            Command::Run {
                home: Some(home.clone())
            }
        );
        let service_install = vec![
            "service".to_string(),
            "install".to_string(),
            "--home".to_string(),
            home.to_string_lossy().into_owned(),
        ];
        assert_eq!(
            parse_args(&service_install).unwrap(),
            Command::ServiceInstall { home: home.clone() }
        );
        let service_uninstall = vec![
            "service".to_string(),
            "uninstall".to_string(),
            format!("--home={}", home.display()),
        ];
        assert_eq!(
            parse_args(&service_uninstall).unwrap(),
            Command::ServiceUninstall { home: home.clone() }
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn rejects_relative_and_unknown_arguments() {
        assert!(parse_args(&["--home".into(), "relative".into()]).is_err());
        assert!(parse_args(&["--unknown".into()]).is_err());
        assert!(parse_args(&["service".into(), "install".into()]).is_err());
        assert!(parse_args(&[
            "service".into(),
            "other".into(),
            "--home".into(),
            "/tmp".into()
        ])
        .is_err());
    }

    #[test]
    fn default_layout_resolution_priority() {
        let h = PathBuf::from("/env/EUI_HOME");
        let b = PathBuf::from("/env/EUI_BASE_DIR");
        let exe = PathBuf::from("/opt/app");
        let user = PathBuf::from("/Users/u");
        assert_eq!(
            resolve_base_dir_with(
                Some(h.clone()),
                Some(b.clone()),
                true,
                Some(exe.clone()),
                Some(user.clone())
            ),
            h
        );
        assert_eq!(
            resolve_base_dir_with(
                None,
                Some(b.clone()),
                true,
                Some(exe.clone()),
                Some(user.clone())
            ),
            b
        );
        assert_eq!(
            resolve_base_dir_with(None, None, true, Some(exe.clone()), Some(user)),
            PathBuf::from("/Users/u/Library/Application Support/EasyTier-EUI")
        );
        assert_eq!(
            resolve_base_dir_with(None, None, false, Some(exe.clone()), None),
            exe
        );
        assert_eq!(
            resolve_base_dir_with(None, None, false, None, None),
            PathBuf::from(".")
        );
    }

    #[test]
    fn run_without_config_exits_successfully() {
        let home = temp_dir("run-empty");
        let args = vec!["--home".to_string(), home.to_string_lossy().into_owned()];
        run_cli(&args).unwrap();
        // 写入 stun=false 配置也应成功退出。
        let layout = Layout::new(&home);
        let mut tasks = eui_config::boot_tasks::BootTasks::default();
        tasks.set_stun(false);
        tasks.save(&layout.boot_tasks_file()).unwrap();
        run_cli(&args).unwrap();
        let _ = std::fs::remove_dir_all(&home);
    }
}
