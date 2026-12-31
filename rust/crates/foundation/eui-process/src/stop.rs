//! 停止进程（优雅 → 强杀；结束整个进程树）。

use std::io;
use std::time::{Duration, Instant};

use crate::pid;

pub fn stop_process(pid_val: u32) -> io::Result<()> {
    stop_process_timeout(pid_val, Duration::from_millis(500))
}

pub fn stop_process_timeout(pid_val: u32, grace: Duration) -> io::Result<()> {
    if !pid::is_alive(pid_val) {
        return Ok(());
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let run_taskkill = |force: bool| {
            let mut c = std::process::Command::new("taskkill");
            c.args(["/PID", &pid_val.to_string(), "/T"]);
            if force {
                c.arg("/F");
            }
            let _ = c
                .creation_flags(CREATE_NO_WINDOW)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status();
        };
        // 先温和结束进程树（不带 /F）；grace 为 0（立即停）时直接 /F。
        if !grace.is_zero() {
            run_taskkill(false);
            let start = Instant::now();
            while start.elapsed() < grace {
                if !pid::is_alive(pid_val) {
                    return Ok(());
                }
                std::thread::sleep(Duration::from_millis(30));
            }
        }
        run_taskkill(true);
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) && pid::is_alive(pid_val) {
            std::thread::sleep(Duration::from_millis(50));
        }
        Ok(())
    }
    #[cfg(unix)]
    {
        unsafe {
            libc::kill(-(pid_val as i32), libc::SIGTERM);
            libc::kill(pid_val as i32, libc::SIGTERM);
        }
        let start = Instant::now();
        while start.elapsed() < grace {
            if !pid::is_alive(pid_val) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        if pid::is_alive(pid_val) {
            unsafe {
                libc::kill(-(pid_val as i32), libc::SIGKILL);
                libc::kill(pid_val as i32, libc::SIGKILL);
            }
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(2) && pid::is_alive(pid_val) {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        Ok(())
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = grace;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported platform",
        ))
    }
}
