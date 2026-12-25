//! 命令执行（直接传 argv，不经过 shell，对齐 `backend/utils/common_util.run_cmd`）。

use std::io;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

fn base_command(program: &str, args: &[&str]) -> Command {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

pub fn run_cmd(program: &str, args: &[&str]) -> io::Result<Output> {
    base_command(program, args).output()
}

/// 带超时执行命令：超时后杀子进程并返回 `Ok(None)`。
/// stdout/stderr 由独立线程持续读取，避免管道缓冲区满导致子进程假死。
pub fn run_cmd_timeout(
    program: &str,
    args: &[&str],
    timeout: Duration,
) -> io::Result<Option<Output>> {
    let mut child = base_command(program, args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let t_out = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stdout {
            let _ = io::Read::read_to_end(&mut s, &mut buf);
        }
        buf
    });
    let t_err = thread::spawn(move || {
        let mut buf = Vec::new();
        if let Some(mut s) = stderr {
            let _ = io::Read::read_to_end(&mut s, &mut buf);
        }
        buf
    });

    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            let out = t_out.join().unwrap_or_default();
            let err = t_err.join().unwrap_or_default();
            return Ok(Some(Output {
                status,
                stdout: out,
                stderr: err,
            }));
        }
        if start.elapsed() >= timeout {
            let _ = child.kill();
            let _ = child.wait();
            let _ = t_out.join();
            let _ = t_err.join();
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(20));
    }
}
