//! 进程退出信号（Ctrl-C / SIGTERM）→ 全局原子标志，供 `eui serve` / `eui core-host` 优雅退出。
//!
//! - Unix：`libc::signal(SIGINT/SIGTERM)`。
//! - Windows：`SetConsoleCtrlHandler`（仅在本模块内集中平台 unsafe）。

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};

static SHUTDOWN: AtomicBool = AtomicBool::new(false);

/// 安装退出信号处理器；重复调用幂等。
pub fn install_shutdown_handler() -> io::Result<()> {
    #[cfg(unix)]
    {
        extern "C" fn on_signal(_sig: libc::c_int) {
            SHUTDOWN.store(true, Ordering::SeqCst);
        }
        unsafe {
            libc::signal(libc::SIGINT, on_signal as *const () as libc::sighandler_t);
            libc::signal(libc::SIGTERM, on_signal as *const () as libc::sighandler_t);
        }
        Ok(())
    }
    #[cfg(windows)]
    {
        unsafe extern "system" fn on_console_ctrl(_ctrl_type: u32) -> i32 {
            SHUTDOWN.store(true, Ordering::SeqCst);
            1 // TRUE: handled
        }
        let ok = unsafe {
            windows_sys::Win32::System::Console::SetConsoleCtrlHandler(Some(on_console_ctrl), 1)
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        Ok(())
    }
}

pub fn shutdown_requested() -> bool {
    SHUTDOWN.load(Ordering::SeqCst)
}

/// 测试/嵌入场景主动请求退出。
pub fn request_shutdown() {
    SHUTDOWN.store(true, Ordering::SeqCst);
}

/// 仅测试复位使用。
pub fn reset_shutdown() {
    SHUTDOWN.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shutdown_flag_roundtrip() {
        reset_shutdown();
        assert!(!shutdown_requested());
        request_shutdown();
        assert!(shutdown_requested());
        reset_shutdown();
        assert!(!shutdown_requested());
    }
}
