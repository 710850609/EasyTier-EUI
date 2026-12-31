//! 进程 PID/元数据文件辅助：用于 `eui stop` 与 `eui-desktop stop` 定位运行实例。
//!
//! 文件命名与旧版保持一致：
//! - `data/server.pid` + `data/server.pid.meta.json`
//! - `data/desktop.pid` + `data/desktop.pid.meta.json`

use std::path::{Path, PathBuf};

use eui_process::pid::{self, ProcessMeta};

fn capture_meta(pid_file: &Path) -> Result<PathBuf, String> {
    let meta = ProcessMeta::capture(std::process::id())
        .map_err(|e| format!("capture process metadata error: {e}"))?;
    let meta_path = pid::meta_file_for(pid_file);
    meta.save(&meta_path)
        .map_err(|e| format!("save process metadata {}: {e}", meta_path.display()))?;
    Ok(meta_path)
}

/// 仅管理 `<pid_file>.meta.json` 的 RAII guard；PID 文件本身由调用方（如 FileLock）管理。
pub struct MetaGuard {
    meta_path: PathBuf,
}

impl MetaGuard {
    pub fn create(pid_file: &Path) -> Result<Self, String> {
        let meta_path = capture_meta(pid_file)?;
        Ok(Self { meta_path })
    }

    pub fn cleanup(&self) {
        let _ = std::fs::remove_file(&self.meta_path);
    }
}

impl Drop for MetaGuard {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// 同时管理 `pid_file` 与 `pid_file.meta.json` 的 RAII guard（桌面端 UI 使用）。
pub struct PidFilesGuard {
    pid_file: PathBuf,
    meta_path: PathBuf,
}

impl PidFilesGuard {
    pub fn create(pid_file: &Path) -> Result<Self, String> {
        pid::write_pid_file(pid_file, std::process::id())
            .map_err(|e| format!("write pid file {}: {e}", pid_file.display()))?;
        match capture_meta(pid_file) {
            Ok(meta_path) => Ok(Self {
                pid_file: pid_file.to_path_buf(),
                meta_path,
            }),
            Err(err) => {
                let _ = std::fs::remove_file(pid_file);
                Err(err)
            }
        }
    }

    pub fn cleanup(&self) {
        let _ = std::fs::remove_file(&self.pid_file);
        let _ = std::fs::remove_file(&self.meta_path);
    }
}

impl Drop for PidFilesGuard {
    fn drop(&mut self) {
        self.cleanup();
    }
}

/// 校验 PID 文件与元数据，返回仍然存活的进程 PID。
pub fn verified_pid(pid_file: &Path) -> Option<u32> {
    let pid = pid::read_pid_file(pid_file)?;
    let meta_path = pid::meta_file_for(pid_file);
    let meta = ProcessMeta::load(&meta_path).ok()?;
    if meta.pid != pid || !meta.verify() {
        return None;
    }
    Some(meta.pid)
}

/// 清理 PID 与元数据文件（用于停止不存在/过期实例时清理残余文件）。
pub fn cleanup_pid_files(pid_file: &Path) {
    let _ = std::fs::remove_file(pid_file);
    let _ = std::fs::remove_file(pid::meta_file_for(pid_file));
}
