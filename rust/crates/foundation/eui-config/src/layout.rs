//! 旧目录布局（对齐 `backend/utils/run_configs.py`）。

use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
struct LayoutDirs {
    config: PathBuf,
    core: PathBuf,
    data: PathBuf,
    log: PathBuf,
    frontend: PathBuf,
}

/// 运行目录布局。首版沿用现有磁盘格式（`<base>/config`、`<base>/data`、`<base>/core`、`<base>/logs`）。
///
/// 平台差异（fnOS/Android 的环境变量注入）在 `eui-platform` 补齐；Android 可由
/// `Layout::android(files_dir, external_files_dir)` 显式注入（Kotlin `configurePaths`）。
#[derive(Debug, Clone)]
pub struct Layout {
    base: PathBuf,
    dirs: Option<LayoutDirs>,
    /// 只读内置 core 目录回退（例如 macOS `.app/Contents/Resources/core`）。
    /// 用户安装/切换 core 仍写入 `core_dir()`，仅当其中不存在目标文件时才回退到这里。
    bundled_core: Option<PathBuf>,
}

impl Layout {
    pub fn new(base: impl Into<PathBuf>) -> Self {
        Self {
            base: base.into(),
            dirs: None,
            bundled_core: None,
        }
    }

    /// 显式注入各运行目录（fnOS 环境变量/Android 平台布局）。
    pub fn with_dirs(
        base: impl Into<PathBuf>,
        config: impl Into<PathBuf>,
        core: impl Into<PathBuf>,
        data: impl Into<PathBuf>,
        log: impl Into<PathBuf>,
        frontend: impl Into<PathBuf>,
    ) -> Self {
        Self {
            base: base.into(),
            dirs: Some(LayoutDirs {
                config: config.into(),
                core: core.into(),
                data: data.into(),
                log: log.into(),
                frontend: frontend.into(),
            }),
            bundled_core: None,
        }
    }

    /// 设置只读内置 core 回退目录（例如桌面应用包内资源目录）。
    pub fn with_bundled_core_dir(mut self, dir: impl Into<PathBuf>) -> Self {
        self.bundled_core = Some(dir.into());
        self
    }

    /// 读取 core 文件路径：优先用户可写 `<base>/core`，不存在时回退到内置 resources。
    pub fn resolve_core_file(&self, name: &str) -> PathBuf {
        let primary = self.core_dir().join(name);
        if primary.is_file() {
            return primary;
        }
        if let Some(dir) = &self.bundled_core {
            let bundled = dir.join(name);
            if bundled.is_file() {
                return bundled;
            }
        }
        primary
    }

    /// Android 布局（对齐 `eui-platform::paths::PlatformPaths` Android 分支）：
    /// - `data_root` = Kotlin `filesDir`：`data/setting.json`、`libs/`（native libs）、`frontend/`；
    /// - `external_root` = Kotlin `getExternalFilesDir(null)`：`config/`、`logs/`。
    pub fn android(data_root: impl Into<PathBuf>, external_root: impl Into<PathBuf>) -> Self {
        let data_root = data_root.into();
        let external_root = external_root.into();
        Self::with_dirs(
            data_root.clone(),
            external_root.join("config"),
            data_root.join("libs"),
            data_root.join("data"),
            external_root.join("logs"),
            data_root.join("frontend"),
        )
    }

    pub fn base(&self) -> &Path {
        &self.base
    }

    pub fn config_dir(&self) -> PathBuf {
        self.dirs
            .as_ref()
            .map(|d| d.config.clone())
            .unwrap_or_else(|| self.base.join("config"))
    }

    pub fn core_dir(&self) -> PathBuf {
        self.dirs
            .as_ref()
            .map(|d| d.core.clone())
            .unwrap_or_else(|| self.base.join("core"))
    }

    pub fn data_dir(&self) -> PathBuf {
        self.dirs
            .as_ref()
            .map(|d| d.data.clone())
            .unwrap_or_else(|| self.base.join("data"))
    }

    pub fn log_dir(&self) -> PathBuf {
        self.dirs
            .as_ref()
            .map(|d| d.log.clone())
            .unwrap_or_else(|| self.base.join("logs"))
    }

    /// 创建配置/内核/数据/日志目录（对齐旧 Python `run_configs.setup_env`）。
    pub fn ensure_runtime_dirs(&self) -> std::io::Result<()> {
        for dir in [
            self.config_dir(),
            self.core_dir(),
            self.data_dir(),
            self.log_dir(),
        ] {
            std::fs::create_dir_all(dir)?;
        }
        Ok(())
    }

    pub fn frontend_dir(&self) -> PathBuf {
        self.dirs
            .as_ref()
            .map(|d| d.frontend.clone())
            .unwrap_or_else(|| self.data_dir().join("frontend"))
    }

    pub fn et_config_file(&self, profile: &str) -> PathBuf {
        self.config_dir().join(profile)
    }

    pub fn et_run_file(&self) -> PathBuf {
        self.data_dir().join("et_run.json")
    }

    /// 飞牛开机身份校验文件（对�?`run_configs.fn_check_file`）�?
    pub fn fn_check_file(&self) -> PathBuf {
        self.data_dir().join("fn_check.txt")
    }

    pub fn setting_file(&self) -> PathBuf {
        self.data_dir().join("setting.json")
    }

    /// HTTPS 自签证书目录（对齐 `https_cert.cert_dir`：`<data>/https`）。
    pub fn https_dir(&self) -> PathBuf {
        self.data_dir().join("https")
    }

    pub fn https_cert_file(&self) -> PathBuf {
        self.https_dir().join("server.crt")
    }

    pub fn https_key_file(&self) -> PathBuf {
        self.https_dir().join("server.key")
    }

    /// 登录/改密失败退避计数落盘（CGI 跨进程共享）。
    pub fn attempt_guard_file(&self) -> PathBuf {
        self.data_dir().join("attempt_guard.json")
    }

    /// HTTP 服务单实例/PID 文件（与旧版 `data/server.pid` 保持一致）。
    pub fn server_pid_file(&self) -> PathBuf {
        self.data_dir().join("server.pid")
    }

    /// 桌面端 UI 进程 PID 文件。
    pub fn desktop_pid_file(&self) -> PathBuf {
        self.data_dir().join("desktop.pid")
    }

    pub fn et_pid_file(&self, profile: Option<&str>) -> PathBuf {
        let name = profile
            .map(|p| format!("{}.pid", p.strip_suffix(".toml").unwrap_or(p)))
            .unwrap_or_else(|| "app.pid".to_string());
        self.data_dir().join(name)
    }

    pub fn tasks_dir(&self, task_type: &str) -> PathBuf {
        self.data_dir().join("tasks").join(task_type)
    }

    pub fn download_dir(&self) -> PathBuf {
        self.data_dir().join("download")
    }

    pub fn download_temp_dir(&self) -> PathBuf {
        self.download_dir().join("temp")
    }

    pub fn peer_meta_file(&self) -> PathBuf {
        self.data_dir().join("peer-txt-meta.json")
    }

    pub fn peer_check_result_file(&self) -> PathBuf {
        self.data_dir().join("peer-check-result.json")
    }

    pub fn test_peer_source_file(&self) -> PathBuf {
        self.data_dir().join("test-peer-source")
    }

    pub fn stun_dir(&self) -> PathBuf {
        self.data_dir().join("stun")
    }

    pub fn stun_file(&self) -> PathBuf {
        self.stun_dir().join("stun.json")
    }

    /// 系统级开机任务固定开关配置（仅内置任务，不含任意命令）。
    pub fn boot_tasks_file(&self) -> PathBuf {
        self.data_dir().join("boot_tasks.json")
    }

    /// OpenWrt 网络集成自有配置与托管 UCI manifest。
    pub fn openwrt_integration_file(&self) -> PathBuf {
        self.data_dir().join("openwrt_integration.json")
    }

    pub fn stun_running_dir(&self, id: &str) -> PathBuf {
        self.stun_dir().join("running").join(id)
    }

    pub fn natmap_dir(&self) -> PathBuf {
        self.data_dir().join("natmap")
    }

    pub fn natmap_bin(&self) -> PathBuf {
        let name = if cfg!(windows) {
            "natmap.exe"
        } else {
            "natmap"
        };
        self.natmap_dir().join(name)
    }

    pub fn et_release_file(&self) -> PathBuf {
        self.data_dir().join("et_release.json")
    }

    pub fn eui_release_file(&self) -> PathBuf {
        self.data_dir().join("eui_release.json")
    }

    /// 升级/回调脚本资源目录（对齐 `UPGRADE_SCRIPT_PATH`）。
    pub fn assets_dir(&self) -> PathBuf {
        self.base().join("assets")
    }

    pub fn upgrade_script_path(&self) -> PathBuf {
        let name = if cfg!(windows) {
            "upgrade.bat"
        } else {
            "upgrade.sh"
        };
        self.assets_dir().join(name)
    }

    pub fn runtime_dir(&self) -> PathBuf {
        self.data_dir().join("runtime")
    }

    /// 飞牛统一网关 Unix Socket 路径（`${TRIM_APPDEST}/app.sock`）。
    pub fn gateway_socket_path(&self) -> PathBuf {
        if let Some(dest) = std::env::var_os("TRIM_APPDEST") {
            if !dest.is_empty() {
                return PathBuf::from(dest).join("app.sock");
            }
        }
        self.runtime_dir().join("app.sock")
    }

    /// 飞牛统一网关访问前缀（`/app/{TRIM_APPNAME}`）。
    pub fn gateway_prefix(&self) -> String {
        let app = std::env::var("TRIM_APPNAME").unwrap_or_else(|_| "EasyTier-EUI".to_string());
        format!("/app/{app}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_layout_maps_files_and_external_dirs() {
        let files = PathBuf::from("/data/user/0/com.easytier.eui/files");
        let external = PathBuf::from("/storage/emulated/0/Android/data/com.easytier.eui/files");
        let l = Layout::android(files.clone(), external.clone());
        assert_eq!(l.base(), files.as_path());
        assert_eq!(l.data_dir(), files.join("data"));
        // Kotlin `MainActivity`/`AppLogger` 读取 `<filesDir>/data/setting.json`。
        assert_eq!(l.setting_file(), files.join("data/setting.json"));
        assert_eq!(l.core_dir(), files.join("libs"));
        assert_eq!(l.frontend_dir(), files.join("frontend"));
        assert_eq!(l.config_dir(), external.join("config"));
        assert_eq!(l.et_config_file("a.toml"), external.join("config/a.toml"));
        assert_eq!(l.log_dir(), external.join("logs"));
        // https 证书在 data_dir 下（仍位于应用私有数据目录）。
        assert_eq!(l.https_cert_file(), files.join("data/https/server.crt"));
        assert_eq!(l.boot_tasks_file(), files.join("data/boot_tasks.json"));
    }

    #[test]
    fn resolve_core_file_prefers_writable_core_then_bundled_fallback() {
        let root = std::env::temp_dir().join(format!(
            "eui-layout-core-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let base = root.join("base");
        let bundled = root.join("bundle-core");
        std::fs::create_dir_all(base.join("core")).unwrap();
        std::fs::create_dir_all(&bundled).unwrap();
        std::fs::write(bundled.join("easytier-core"), b"bundled").unwrap();
        let layout = Layout::new(&base).with_bundled_core_dir(&bundled);
        assert_eq!(
            layout.resolve_core_file("easytier-core"),
            bundled.join("easytier-core")
        );
        std::fs::write(base.join("core").join("easytier-core"), b"user").unwrap();
        assert_eq!(
            layout.resolve_core_file("easytier-core"),
            base.join("core").join("easytier-core")
        );
        std::fs::write(bundled.join("easytier-cli"), b"cli").unwrap();
        assert_eq!(
            layout.resolve_core_file("easytier-cli"),
            bundled.join("easytier-cli")
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
