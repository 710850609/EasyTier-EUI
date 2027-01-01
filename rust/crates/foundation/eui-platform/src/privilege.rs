//! 权限检测与提权（对齐 `backend/utils/permissions_util.py` 的 `is_admin` / `elevate` / `run_elevated_script`）。

use std::io;
use std::path::Path;

#[cfg(unix)]
pub fn is_admin() -> bool {
    unsafe { libc::geteuid() == 0 }
}

#[cfg(windows)]
pub fn is_admin() -> bool {
    use windows_sys::Win32::UI::Shell::IsUserAnAdmin;
    unsafe { IsUserAnAdmin() != 0 }
}

#[cfg(not(any(unix, windows)))]
pub fn is_admin() -> bool {
    false
}

#[cfg(all(unix, not(target_os = "macos")))]
fn which(name: &str) -> Option<std::path::PathBuf> {
    let path_env = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_env) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
        #[cfg(windows)]
        {
            let exe = dir.join(format!("{name}.exe"));
            if exe.is_file() {
                return Some(exe);
            }
        }
    }
    None
}

/// Windows 引号规则拼接参数字符串（等价 Python `subprocess.list2cmdline`）。
pub fn list2cmdline(args: &[String]) -> String {
    args.iter()
        .map(|s| crate::autostart::quote_windows_arg(s))
        .collect::<Vec<_>>()
        .join(" ")
}

/// 重新以管理员权限启动当前可执行程序并返回新进程 PID（不退出当前进程，由调用方决定是否退出）。
pub fn elevate_current() -> io::Result<u32> {
    let exe = std::env::current_exe()?;
    let args: Vec<String> = std::env::args().skip(1).collect();
    run_elevated(&exe, &args, None)
}

/// 以管理员权限启动独立子进程，返回子进程 PID。
/// - Windows：`ShellExecuteExW` + `runas`（`SEE_MASK_NOCLOSEPROCESS` 获取 PID）。
/// - macOS：`osascript` + `nohup ... & echo $!`。
/// - Linux：优先 `pkexec`（有图形会话时），回退 `sudo`（有 TTY 时），`sh -c` 内 `nohup` + `echo $!`。
pub fn run_elevated(
    program: &Path,
    args: &[String],
    working_dir: Option<&Path>,
) -> io::Result<u32> {
    let program_str = program.to_string_lossy().to_string();
    let cwd = working_dir
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_else(|| {
            std::env::current_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| ".".to_string())
        });

    #[cfg(windows)]
    {
        let _ = &cwd;
        let result = run_elevated_windows(&program_str, args, working_dir, false);
        match &result {
            Ok(pid) => {
                tracing::info!("已通过 UAC 提权启动: {program_str} {}", args.join(" "));
                tracing::info!("工作目录: {cwd}, PID={pid}");
            }
            Err(e) => tracing::warn!("{e}"),
        }
        result
    }
    #[cfg(target_os = "macos")]
    {
        if is_admin() {
            let child = std::process::Command::new(program)
                .args(args)
                .current_dir(&cwd)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()?;
            let pid = child.id();
            tracing::info!("已提权启动进程 PID={pid}，工作目录: {cwd}");
            return Ok(pid);
        }
        let cmd_str = std::iter::once(shell_quote(&program_str))
            .chain(args.iter().map(|a| shell_quote(a)))
            .collect::<Vec<_>>()
            .join(" ");
        let full_cmd = format!("cd {} && nohup {} & echo $!", shell_quote(&cwd), cmd_str);
        let script = format!(
            "do shell script {} with administrator privileges",
            shell_quote(&full_cmd)
        );
        let out = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()?;
        if !out.status.success() {
            let err = io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!(
                    "用户取消授权或密码错误: {}",
                    String::from_utf8_lossy(&out.stderr)
                ),
            );
            tracing::warn!("{err}");
            return Err(err);
        }
        let pid_str = String::from_utf8_lossy(&out.stdout).trim().to_string();
        pid_str
            .parse::<u32>()
            .map(|pid| {
                tracing::info!("已通过 osascript 提权启动 PID={pid}，工作目录: {cwd}");
                pid
            })
            .map_err(|_| {
                tracing::warn!("无法解析 osascript 返回的 PID: {pid_str}");
                io::Error::new(
                    io::ErrorKind::Other,
                    format!("无法解析 osascript PID: {pid_str}"),
                )
            })
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if is_admin() {
            let child = std::process::Command::new(program)
                .args(args)
                .current_dir(&cwd)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()?;
            let pid = child.id();
            tracing::info!("已提权启动进程 PID={pid}，工作目录: {cwd}");
            return Ok(pid);
        }
        let inner = format!(
            "cd {} && nohup {} > /tmp/eui_elevated.log 2>&1 & echo $!",
            shell_quote(&cwd),
            std::iter::once(shell_quote(&program_str))
                .chain(args.iter().map(|a| shell_quote(a)))
                .collect::<Vec<_>>()
                .join(" ")
        );
        let has_display =
            std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if has_display && which("pkexec").is_some() {
            if let Some(pid) = try_exec_and_parse("pkexec", &["sh", "-c", &inner]) {
                tracing::info!("已提权启动进程 PID={pid}，工作目录: {cwd}");
                return Ok(pid);
            }
            tracing::warn!("通过 pkexec 提权启动失败");
        }
        let is_tty = unsafe { libc::isatty(0) == 1 };
        if which("sudo").is_some() && is_tty {
            if let Some(pid) = try_exec_and_parse("sudo", &["sh", "-c", &inner]) {
                tracing::info!("已提权启动进程 PID={pid}，工作目录: {cwd}");
                return Ok(pid);
            }
            tracing::warn!("通过 sudo 提权启动失败");
        }
        let err = io::Error::new(
            io::ErrorKind::PermissionDenied,
            "无法提权：未安装 pkexec 或 sudo，且无可用终端/图形认证环境",
        );
        tracing::warn!("{err}");
        Err(err)
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (program_str, args, cwd);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported platform",
        ))
    }
}

/// 同步提权执行固定命令并等待结束；用户取消授权/非零退出均返回错误。
///
/// 与 `run_elevated` 不同，本函数会等待提权进程退出并检查退出码，
/// 用于必须“失败即如实报错”的系统级配置操作。
pub fn run_elevated_wait(program: &Path, args: &[String]) -> io::Result<()> {
    #[cfg(windows)]
    {
        let exe = program.to_string_lossy().to_string();
        let code = run_elevated_windows_wait(&exe, args)?;
        if code == 0 {
            Ok(())
        } else {
            Err(io::Error::other(format!("提权进程退出码: {code}")))
        }
    }
    #[cfg(target_os = "macos")]
    {
        let program_str = program.to_string_lossy().to_string();
        if is_admin() {
            let output = std::process::Command::new(program)
                .args(args)
                .stdin(std::process::Stdio::null())
                .output()?;
            return check_process_output("提权操作", output);
        }
        let mut parts = vec![shell_quote(&program_str)];
        parts.extend(args.iter().map(|a| shell_quote(a)));
        let full_cmd = parts.join(" ");
        let script = format!(
            "do shell script {} with administrator privileges",
            applescript_string(&full_cmd)
        );
        let output = std::process::Command::new("osascript")
            .args(["-e", &script])
            .stdin(std::process::Stdio::null())
            .output()?;
        if output.status.success() {
            Ok(())
        } else {
            let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                if detail.is_empty() {
                    "用户取消授权或管理员执行失败".to_string()
                } else {
                    format!("用户取消授权或管理员执行失败: {detail}")
                },
            ))
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if is_admin() {
            let output = std::process::Command::new(program)
                .args(args)
                .stdin(std::process::Stdio::null())
                .output()?;
            return check_process_output("提权操作", output);
        }
        let has_display =
            std::env::var_os("DISPLAY").is_some() || std::env::var_os("WAYLAND_DISPLAY").is_some();
        if has_display && which("pkexec").is_some() {
            let output = std::process::Command::new("pkexec")
                .arg(program)
                .args(args)
                .stdin(std::process::Stdio::null())
                .output()?;
            return check_process_output("pkexec 提权", output);
        }
        let is_tty = unsafe { libc::isatty(0) == 1 };
        if which("sudo").is_some() && is_tty {
            let output = std::process::Command::new("sudo")
                .arg(program)
                .args(args)
                .stdin(std::process::Stdio::null())
                .output()?;
            return check_process_output("sudo 提权", output);
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "无法提权：未安装 pkexec 或 sudo，且无可用终端/图形认证环境",
        ))
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = (program, args);
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "unsupported platform",
        ))
    }
}

#[cfg(unix)]
fn check_process_output(label: &str, output: std::process::Output) -> io::Result<()> {
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = if !stderr.is_empty() { stderr } else { stdout };
    let message = if detail.is_empty() {
        format!(
            "{label}失败（退出码 {:?}），可能已取消授权",
            output.status.code()
        )
    } else {
        format!("{label}失败: {detail}")
    };
    Err(io::Error::new(io::ErrorKind::PermissionDenied, message))
}

#[cfg(target_os = "macos")]
fn applescript_string(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(unix)]
fn shell_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    format!("'{}'", s.replace('\'', "'\\''"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn try_exec_and_parse(tool: &str, args: &[&str]) -> Option<u32> {
    let out = std::process::Command::new(tool).args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout)
        .split_whitespace()
        .last()?
        .parse::<u32>()
        .ok()
}

#[cfg(windows)]
fn run_elevated_windows(
    exe: &str,
    args: &[String],
    working_dir: Option<&Path>,
    show_window: bool,
) -> io::Result<u32> {
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
    use windows_sys::Win32::System::Threading::GetProcessId;
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };

    const SW_SHOWNORMAL: i32 = 1;
    const SW_HIDE: i32 = 0;

    let wide =
        |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain(std::iter::once(0)).collect() };
    let verb = wide(std::ffi::OsStr::new("runas"));
    let file = wide(std::ffi::OsStr::new(exe));
    let cmdline_args = quote_cmdline_only(args);
    let params = wide(std::ffi::OsStr::new(&cmdline_args));
    let dir_wide = working_dir.map(|d| wide(d.as_os_str()));

    unsafe {
        let mut sei: SHELLEXECUTEINFOW = zeroed();
        sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.lpDirectory = dir_wide
            .as_ref()
            .map(|v| v.as_ptr())
            .unwrap_or(std::ptr::null());
        sei.nShow = if show_window { SW_SHOWNORMAL } else { SW_HIDE };
        if ShellExecuteExW(&mut sei) == 0 {
            let code = GetLastError();
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("UAC 提权失败或用户取消 (错误码: {code})"),
            ));
        }
        let pid = if sei.hProcess.is_null() {
            0
        } else {
            let p = GetProcessId(sei.hProcess as HANDLE);
            CloseHandle(sei.hProcess as HANDLE);
            p
        };
        Ok(pid)
    }
}

#[cfg(windows)]
fn run_elevated_windows_wait(exe: &str, args: &[String]) -> io::Result<i32> {
    use std::mem::{size_of, zeroed};
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, WaitForSingleObject, INFINITE,
    };
    use windows_sys::Win32::UI::Shell::{
        ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW,
    };

    const SW_HIDE: i32 = 0;

    let wide =
        |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain(std::iter::once(0)).collect() };
    let verb = wide(std::ffi::OsStr::new("runas"));
    let file = wide(std::ffi::OsStr::new(exe));
    let params = wide(std::ffi::OsStr::new(&quote_cmdline_only(args)));

    unsafe {
        let mut sei: SHELLEXECUTEINFOW = zeroed();
        sei.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        sei.fMask = SEE_MASK_NOCLOSEPROCESS;
        sei.lpVerb = verb.as_ptr();
        sei.lpFile = file.as_ptr();
        sei.lpParameters = params.as_ptr();
        sei.nShow = SW_HIDE;
        if ShellExecuteExW(&mut sei) == 0 {
            let code = GetLastError();
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("UAC 提权失败或用户取消 (错误码: {code})"),
            ));
        }
        if sei.hProcess.is_null() {
            return Err(io::Error::other("UAC 提权进程句柄为空"));
        }
        let wait = WaitForSingleObject(sei.hProcess, INFINITE);
        if wait != WAIT_OBJECT_0 {
            CloseHandle(sei.hProcess);
            return Err(io::Error::other(format!("等待提权进程结束失败: {wait}")));
        }
        let mut exit_code: u32 = 1;
        let ok = GetExitCodeProcess(sei.hProcess, &mut exit_code);
        CloseHandle(sei.hProcess);
        if ok == 0 {
            return Err(io::Error::other("无法读取提权进程退出码"));
        }
        Ok(exit_code as i32)
    }
}

#[cfg(windows)]
fn quote_cmdline_only(args: &[String]) -> String {
    list2cmdline(args)
}

/// Windows `runas` 后台运行脚本/模块的通用入口（对齐 Python `run_elevated_script` 的 PID 记录语义）。
pub fn run_elevated_script(
    script_or_exe: &Path,
    args: &[String],
    pid_file: Option<&Path>,
    working_dir: Option<&Path>,
) -> io::Result<u32> {
    if !script_or_exe.exists() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("文件不存在: {}", script_or_exe.display()),
        ));
    }
    let pid = run_elevated(script_or_exe, args, working_dir)?;
    if pid != 0 {
        if let Some(pf) = pid_file {
            if let Some(parent) = pf.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(pf, pid.to_string())?;
        }
    }
    Ok(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_admin_boolean() {
        let _ = is_admin();
    }

    #[cfg(windows)]
    #[test]
    fn quote_cmdline_only_handles_spaces() {
        let s = quote_cmdline_only(&["a b".to_string(), "c".to_string()]);
        assert_eq!(s, "\"a b\" c");
    }
}
