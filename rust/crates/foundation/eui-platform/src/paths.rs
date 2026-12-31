//! 运行资源与数据路径定位（对齐 `backend/utils/run_configs.py` 的 `setup_env`）。
//!
//! - Android：`ANDROID_DATA_DIR` / `ANDROID_EXTERNAL_DIR` 注入，`core` 映射到 `libs`。
//! - fnOS：`TRIM_SHARE_DIR`/`TRIM_APPDEST`/`TRIM_PKGVAR`（支持 `CONFIG_DIR` 等覆盖）。
//! - 其它桌面/服务：显式 `base_dir` 优先，其次 `EUI_BASE_DIR`，最后回退可执行文件所在目录。
//!   （开发态 Python 用 `<repo>/temp/EasyTier-EUI`；Rust 桌面/服务端通过显式 `base_dir` 注入。）

use std::io;
use std::path::{Path, PathBuf};

use crate::env;

pub const DEFAULT_TRIM_APPNAME: &str = "EasyTier-EUI";
pub const DEFAULT_ANDROID_HOST: &str = "0.0.0.0";
pub const DEFAULT_ANDROID_PORT: u16 = 15666;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformPaths {
    pub base_dir: PathBuf,
    pub config_dir: PathBuf,
    pub core_dir: PathBuf,
    pub data_dir: PathBuf,
    pub log_dir: PathBuf,
    pub frontend_dir: PathBuf,
    pub native_lib_dir: Option<PathBuf>,
    pub upgrade_script_dir: Option<PathBuf>,
    pub eui_toml: PathBuf,
    pub default_run_host: Option<String>,
    pub default_run_port: Option<u16>,
    pub is_android: bool,
    pub is_fnos: bool,
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// 从 fnOS 路径推导应用名（CGI 环境可能未注入 TRIM_APPNAME）。
fn derive_fnos_app_name(path: &Path) -> Option<String> {
    let comps: Vec<String> = path
        .components()
        .filter_map(|c| c.as_os_str().to_str().map(str::to_string))
        .collect();
    if let Some(idx) = comps.iter().rposition(|c| c == "target") {
        if idx > 0 && !comps[idx - 1].is_empty() {
            return Some(comps[idx - 1].clone());
        }
    }
    if let Some(idx) = comps.iter().rposition(|c| c == "bin") {
        if idx > 0 && !comps[idx - 1].is_empty() {
            return Some(comps[idx - 1].clone());
        }
    }
    path.file_name()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

impl PlatformPaths {
    /// 解析当前进程环境的路径布局。
    pub fn from_current_env() -> io::Result<Self> {
        let exe_dir = std::env::current_exe()?
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        Self::resolve(Some(exe_dir), env_path("EUI_BASE_DIR"))
    }

    /// 可测试的解析入口：`exe_dir` 为程序所在目录，`base_override` 为显式数据根目录（如 `EUI_BASE_DIR`）。
    pub fn resolve(exe_dir: Option<PathBuf>, base_override: Option<PathBuf>) -> io::Result<Self> {
        if env::is_android() {
            let data_dir_env = env_path("ANDROID_DATA_DIR").ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "environment variable not set: ANDROID_DATA_DIR",
                )
            })?;
            let external_dir = env_path("ANDROID_EXTERNAL_DIR").ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    "environment variable not set: ANDROID_EXTERNAL_DIR",
                )
            })?;
            let base_dir = base_override.unwrap_or_else(|| data_dir_env.clone());
            let config_dir = external_dir.join("config");
            let data_dir = data_dir_env.join("data");
            let core_dir = data_dir_env.join("libs");
            let log_dir = external_dir.join("logs");
            let frontend_dir = data_dir_env.join("frontend");
            return Ok(Self {
                base_dir,
                config_dir,
                core_dir,
                data_dir,
                log_dir,
                frontend_dir,
                native_lib_dir: env_path("ANDROID_NATIVE_LIB_DIR"),
                upgrade_script_dir: None,
                eui_toml: external_dir.join("eui.toml"),
                default_run_host: Some(DEFAULT_ANDROID_HOST.to_string()),
                default_run_port: Some(DEFAULT_ANDROID_PORT),
                is_android: true,
                is_fnos: false,
            });
        }

        if env::is_fn_system_runtime() {
            let app_name = std::env::var("TRIM_APPNAME")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .or_else(|| {
                    env_path("TRIM_APPDEST")
                        .as_deref()
                        .and_then(derive_fnos_app_name)
                })
                .or_else(|| exe_dir.as_deref().and_then(derive_fnos_app_name))
                .unwrap_or_else(|| DEFAULT_TRIM_APPNAME.to_string());
            let appdest = env_path("TRIM_APPDEST")
                .unwrap_or_else(|| PathBuf::from(format!("/var/apps/{app_name}/target")));
            let pkgvar = env_path("TRIM_PKGVAR")
                .unwrap_or_else(|| PathBuf::from(format!("/var/apps/{app_name}/var")));
            let share_dir = env_path("TRIM_SHARE_DIR")
                .or_else(|| {
                    env_path("TRIM_DATA_SHARE_PATHS").and_then(|paths| {
                        paths
                            .to_string_lossy()
                            .split(':')
                            .find(|part| !part.trim().is_empty())
                            .map(|part| PathBuf::from(part.trim()))
                    })
                })
                .unwrap_or_else(|| {
                    PathBuf::from(format!("/var/apps/{app_name}/shares/{app_name}"))
                });
            let config_dir = env_path("CONFIG_DIR").unwrap_or_else(|| share_dir.join("configs"));
            let core_dir = env_path("CORE_DIR").unwrap_or_else(|| appdest.join("bin"));
            let data_dir = env_path("DATA_DIR").unwrap_or_else(|| pkgvar.clone());
            let log_dir = env_path("LOG_DIR").unwrap_or_else(|| pkgvar.join("logs"));
            let base_dir = base_override.unwrap_or_else(|| pkgvar.clone());
            return Ok(Self {
                base_dir,
                config_dir,
                core_dir,
                data_dir,
                log_dir,
                frontend_dir: appdest.join("frontend"),
                native_lib_dir: None,
                upgrade_script_dir: Some(appdest.join("backend").join("assets")),
                eui_toml: pkgvar.join("eui.toml"),
                default_run_host: None,
                default_run_port: None,
                is_android: false,
                is_fnos: true,
            });
        }

        let base_dir = base_override
            .or_else(|| env_path("EUI_BASE_DIR"))
            .unwrap_or_else(|| exe_dir.unwrap_or_else(|| PathBuf::from(".")));
        let core_dir = base_dir.join("core");
        let config_dir = base_dir.join("config");
        let data_dir = base_dir.join("data");
        let log_dir = base_dir.join("logs");
        let frontend_dir = std::env::var_os("EUI_FRONTEND_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| data_dir.join("frontend"));
        let eui_toml = base_dir.join("eui.toml");
        Ok(Self {
            base_dir,
            config_dir,
            core_dir,
            data_dir,
            log_dir,
            frontend_dir,
            native_lib_dir: None,
            upgrade_script_dir: None,
            eui_toml,
            default_run_host: None,
            default_run_port: None,
            is_android: false,
            is_fnos: false,
        })
    }

    /// 创建核心运行目录（对齐 Python `os.makedirs(..., exist_ok=True)`）。
    pub fn ensure_dirs(&self) -> io::Result<()> {
        for dir in [
            &self.config_dir,
            &self.core_dir,
            &self.data_dir,
            &self.log_dir,
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn derive_fnos_app_name_from_target_or_bin_path() {
        assert_eq!(
            derive_fnos_app_name(Path::new("/var/apps/EasyTier-EUI.User/target")).as_deref(),
            Some("EasyTier-EUI.User")
        );
        assert_eq!(
            derive_fnos_app_name(Path::new("/var/apps/EasyTier-EUI.User/target/bin")).as_deref(),
            Some("EasyTier-EUI.User")
        );
        assert_eq!(
            derive_fnos_app_name(Path::new("/vol1/@appcenter/EasyTier-EUI.User/bin")).as_deref(),
            Some("EasyTier-EUI.User")
        );
    }

    #[test]
    fn generic_base_layout_matches_python_names() {
        if env::is_android() || env::is_fn_system() {
            return;
        }
        let p = PlatformPaths::resolve(
            Some(PathBuf::from("/opt/eui/bin")),
            Some(PathBuf::from("/srv/eui-data")),
        )
        .unwrap();
        assert_eq!(p.config_dir, PathBuf::from("/srv/eui-data/config"));
        assert_eq!(p.core_dir, PathBuf::from("/srv/eui-data/core"));
        assert_eq!(p.data_dir, PathBuf::from("/srv/eui-data/data"));
        assert_eq!(p.log_dir, PathBuf::from("/srv/eui-data/logs"));
        assert_eq!(p.eui_toml, PathBuf::from("/srv/eui-data/eui.toml"));
    }
}
