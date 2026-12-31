//! 单实例保护：基于 `eui-process::FileLock` 的内核级建议锁（崩溃自动释放，无陈旧锁问题）。

use std::io;
use std::path::{Path, PathBuf};

use eui_process::FileLock;

pub struct SingleInstanceGuard {
    lock: FileLock,
}

impl SingleInstanceGuard {
    /// 对指定锁文件尝试加锁；已被其它实例持有则返回 `Ok(None)`。
    pub fn acquire(lock_path: &Path) -> io::Result<Option<Self>> {
        Ok(FileLock::acquire(lock_path)?.map(|lock| Self { lock }))
    }

    /// 使用数据目录下的 `eui-single-instance.lock`。
    pub fn acquire_in(data_dir: &Path) -> io::Result<Option<Self>> {
        Self::acquire(&data_dir.join("eui-single-instance.lock"))
    }

    pub fn path(&self) -> &Path {
        self.lock.path()
    }
}

pub fn default_lock_path() -> PathBuf {
    std::env::temp_dir().join(format!("easytier-eui-{}.lock", current_uid_or_user()))
}

fn current_uid_or_user() -> String {
    #[cfg(unix)]
    unsafe {
        libc::geteuid().to_string()
    }
    #[cfg(not(unix))]
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "default".to_string())
}
