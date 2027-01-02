//! PID 存活检测、启动时间/可执行路径元数据校验（防 PID 复用误杀）与 PID 文件读写。

use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[cfg(target_os = "macos")]
mod macos {
    //! macOS `libproc` 查询（macOS 没有 `/proc`）。

    use std::ffi::c_void;
    use std::io;
    use std::os::unix::ffi::OsStringExt;
    use std::path::PathBuf;

    const PROC_PIDTBSDINFO: libc::c_int = 3;
    const PROC_PIDPATHINFO_MAXSIZE: u32 = 4096;
    const SZOMB: u32 = 5;

    /// `struct proc_bsdinfo`（`<sys/proc_info.h>`），字段布局与 macOS ABI 一致。
    #[repr(C)]
    #[allow(dead_code)]
    struct ProcBsdInfo {
        pbi_flags: u32,
        pbi_status: u32,
        pbi_xstatus: u32,
        pbi_pid: u32,
        pbi_ppid: u32,
        pbi_uid: u32,
        pbi_gid: u32,
        pbi_ruid: u32,
        pbi_rgid: u32,
        pbi_svuid: u32,
        pbi_svgid: u32,
        rfu_1: u32,
        pbi_comm: [u8; 16],
        pbi_name: [u8; 32],
        pbi_nfiles: u32,
        pbi_pgid: u32,
        pbi_pjobc: u32,
        e_tdev: u32,
        e_tpgid: u32,
        pbi_nice: i32,
        pbi_start_tvsec: u64,
        pbi_start_tvusec: u64,
    }

    unsafe extern "C" {
        fn proc_pidinfo(
            pid: libc::c_int,
            flavor: libc::c_int,
            arg: u64,
            buffer: *mut c_void,
            buffersize: libc::c_int,
        ) -> libc::c_int;
        fn proc_pidpath(pid: libc::c_int, buffer: *mut c_void, buffersize: u32) -> libc::c_int;
    }

    fn bsd_info(pid: u32) -> Option<ProcBsdInfo> {
        let pid = libc::c_int::try_from(pid).ok().filter(|p| *p > 0)?;
        let size = std::mem::size_of::<ProcBsdInfo>() as libc::c_int;
        let mut info = std::mem::MaybeUninit::<ProcBsdInfo>::zeroed();
        let rc = unsafe {
            proc_pidinfo(
                pid,
                PROC_PIDTBSDINFO,
                0,
                info.as_mut_ptr().cast::<c_void>(),
                size,
            )
        };
        if rc == size {
            Some(unsafe { info.assume_init() })
        } else {
            None
        }
    }

    pub fn is_alive(pid: u32) -> bool {
        bsd_info(pid).is_some_and(|info| info.pbi_status != SZOMB)
    }

    pub fn process_start_time(pid: u32) -> Option<u64> {
        let info = bsd_info(pid)?;
        info.pbi_start_tvsec
            .checked_mul(1_000_000)?
            .checked_add(info.pbi_start_tvusec)
    }

    pub fn process_exe(pid: u32) -> io::Result<PathBuf> {
        let pid = libc::c_int::try_from(pid)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "pid out of range"))?;
        let mut buf = vec![0u8; PROC_PIDPATHINFO_MAXSIZE as usize];
        let len = unsafe {
            proc_pidpath(
                pid,
                buf.as_mut_ptr().cast::<c_void>(),
                PROC_PIDPATHINFO_MAXSIZE,
            )
        };
        if len <= 0 {
            return Err(io::Error::last_os_error());
        }
        buf.truncate(len as usize);
        Ok(PathBuf::from(std::ffi::OsString::from_vec(buf)))
    }
}

/// 判断进程是否存活（Unix 排除 zombie）。
#[cfg(all(unix, not(target_os = "macos")))]
pub fn is_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    let proc_dir = format!("/proc/{pid}");
    if !Path::new(&proc_dir).exists() {
        return false;
    }
    if let Ok(stat) = std::fs::read_to_string(format!("{proc_dir}/stat")) {
        if let Some(rparen) = stat.rfind(')') {
            let rest = stat[rparen + 1..].trim_start();
            if rest.starts_with('Z') || rest.starts_with('X') {
                return false;
            }
        }
    }
    true
}

#[cfg(target_os = "macos")]
pub fn is_alive(pid: u32) -> bool {
    macos::is_alive(pid)
}

/// 判断进程是否存活（Windows：OpenProcess + GetExitCodeProcess）。
#[cfg(windows)]
pub fn is_alive(pid: u32) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{GetExitCodeProcess, OpenProcess};

    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const STILL_ACTIVE: u32 = 259;

    if pid == 0 {
        return false;
    }
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return false;
        }
        let mut code: u32 = 0;
        let ok = GetExitCodeProcess(handle, &mut code);
        CloseHandle(handle);
        ok != 0 && code == STILL_ACTIVE
    }
}

#[cfg(not(any(unix, windows)))]
pub fn is_alive(_pid: u32) -> bool {
    false
}

/// 进程启动时间标识（Unix 为 `starttime` clock ticks；Windows 为 FILETIME 100ns 计数）。
/// 仅用于同一进程生命周期内的相等比较，不跨平台解释。
pub fn process_start_time(pid: u32) -> Option<u64> {
    #[cfg(target_os = "macos")]
    {
        macos::process_start_time(pid)
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let rparen = stat.rfind(')')?;
        // ')' 后为 " S ppid ..."，field 3 是 state，field 22 是 starttime，索引 = 22 - 3 = 19。
        let rest = stat[rparen + 1..].trim_start();
        let val = rest.split_whitespace().nth(19)?;
        val.parse::<u64>().ok()
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
        use windows_sys::Win32::System::Threading::{GetProcessTimes, OpenProcess};
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut creation: FILETIME = std::mem::zeroed();
            let mut exit: FILETIME = std::mem::zeroed();
            let mut kernel: FILETIME = std::mem::zeroed();
            let mut user: FILETIME = std::mem::zeroed();
            let ok = GetProcessTimes(handle, &mut creation, &mut exit, &mut kernel, &mut user);
            CloseHandle(handle);
            if ok == 0 {
                None
            } else {
                Some(((creation.dwHighDateTime as u64) << 32) | creation.dwLowDateTime as u64)
            }
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        None
    }
}

/// 进程可执行文件绝对路径。
pub fn process_exe(pid: u32) -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    {
        macos::process_exe(pid).ok()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::fs::read_link(format!("/proc/{pid}/exe")).ok()
    }
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStringExt;
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW};
        const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if handle.is_null() {
                return None;
            }
            let mut buf = [0u16; 1024];
            let mut size: u32 = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(handle);
            if ok == 0 {
                None
            } else {
                Some(PathBuf::from(std::ffi::OsString::from_wide(
                    &buf[..size as usize],
                )))
            }
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let _ = pid;
        None
    }
}

pub fn exe_matches(actual: &Path, expected: &Path) -> bool {
    #[cfg(windows)]
    {
        actual
            .to_string_lossy()
            .eq_ignore_ascii_case(&expected.to_string_lossy())
            || actual
                .file_name()
                .zip(expected.file_name())
                .map(|(a, b)| {
                    a.to_string_lossy()
                        .eq_ignore_ascii_case(&b.to_string_lossy())
                })
                .unwrap_or(false)
    }
    #[cfg(not(windows))]
    {
        actual == expected
            || (actual.file_name().is_some() && actual.file_name() == expected.file_name())
    }
}

/// PID 元数据（契约 §10：`{pid, start_time, exe, argv_hash, rpc_portal, log_level, profile}`，用于 PID 复用防护）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessMeta {
    pub pid: u32,
    pub start_time: u64,
    pub exe: PathBuf,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub argv_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rpc_portal: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log_level: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<String>,
}

/// 计算 argv 稳定哈希（用于辅助校验命令行指纹）。
pub fn hash_argv(argv: &[String]) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    argv.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

impl ProcessMeta {
    pub fn capture(pid: u32) -> io::Result<Self> {
        if !is_alive(pid) {
            return Err(io::Error::new(io::ErrorKind::NotFound, "process not alive"));
        }
        let start_time = process_start_time(pid)
            .ok_or_else(|| io::Error::other("cannot read process start time"))?;
        let exe = process_exe(pid)
            .ok_or_else(|| io::Error::other("cannot read process executable path"))?;
        Ok(Self {
            pid,
            start_time,
            exe,
            argv_hash: None,
            rpc_portal: None,
            log_level: None,
            profile: None,
        })
    }

    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let data = serde_json::to_vec(self)?;
        std::fs::write(path, data)
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        let bytes = std::fs::read(path)?;
        serde_json::from_slice(&bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// 校验该 PID 仍是当初记录的那个进程（存活 + 启动时间一致 + exe 一致）。
    pub fn verify(&self) -> bool {
        if self.pid == 0 || !is_alive(self.pid) {
            return false;
        }
        if process_start_time(self.pid) != Some(self.start_time) {
            return false;
        }
        match process_exe(self.pid) {
            Some(exe) => exe_matches(&exe, &self.exe),
            None => false,
        }
    }
}

pub fn write_pid_file(path: &Path, pid: u32) -> io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, pid.to_string())
}

pub fn read_pid_file(path: &Path) -> Option<u32> {
    let text = std::fs::read_to_string(path).ok()?;
    text.split_whitespace().next()?.parse::<u32>().ok()
}

/// 与 `pid.txt` 配套的元数据文件路径（`<pid_file>.meta.json`）。
pub fn meta_file_for(pid_file: &Path) -> PathBuf {
    let mut s = pid_file.as_os_str().to_os_string();
    s.push(".meta.json");
    PathBuf::from(s)
}
