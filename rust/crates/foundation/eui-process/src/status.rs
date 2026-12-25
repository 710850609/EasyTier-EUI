//! 进程状态查询与 stale PID 元数据清理、端口探活。

use std::net::{Ipv4Addr, TcpListener, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;

use crate::pid::{self, ProcessMeta};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PidStatus {
    pub running: bool,
    pub pid: Option<u32>,
    pub stale_cleaned: bool,
}

/// 根据 PID 文件（及可选 `.meta.json` / `expected_exe`）判断进程状态，并清理陈旧 PID 文件。
pub fn status_from_pid_file(pid_file: &Path, expected_exe: Option<&Path>) -> PidStatus {
    let meta_path = pid::meta_file_for(pid_file);
    let existed = pid_file.exists();
    let Some(pid) = pid::read_pid_file(pid_file) else {
        if existed {
            let _ = std::fs::remove_file(pid_file);
            let _ = std::fs::remove_file(&meta_path);
        }
        return PidStatus {
            running: false,
            pid: None,
            stale_cleaned: existed,
        };
    };

    let mut ok = pid::is_alive(pid);
    if ok {
        if let Ok(meta) = ProcessMeta::load(&meta_path) {
            if meta.pid == pid {
                ok = meta.verify();
            }
        }
        if ok {
            if let Some(expected) = expected_exe {
                if let Some(actual) = pid::process_exe(pid) {
                    ok = pid::exe_matches(&actual, expected);
                } else {
                    ok = false;
                }
            }
        }
    }

    if ok {
        PidStatus {
            running: true,
            pid: Some(pid),
            stale_cleaned: false,
        }
    } else {
        let _ = std::fs::remove_file(pid_file);
        let _ = std::fs::remove_file(&meta_path);
        PidStatus {
            running: false,
            pid: Some(pid),
            stale_cleaned: true,
        }
    }
}

/// 判断本机指定 TCP 端口当前是否可绑定（可用）。
pub fn is_port_available(port: u16) -> bool {
    TcpListener::bind((Ipv4Addr::LOCALHOST, port)).is_ok()
}

/// TCP 连接探活（用于 RPC portal 就绪探测）。
pub fn is_tcp_reachable(host: &str, port: u16, timeout: Duration) -> bool {
    match (host, port).to_socket_addrs() {
        Ok(mut addrs) => addrs.any(|addr| TcpStream::connect_timeout(&addr, timeout).is_ok()),
        Err(_) => false,
    }
}

/// 在给定闭区间内找第一个可绑定端口。
pub fn find_available_port(start: u16, end: u16) -> Option<u16> {
    if start > end {
        return None;
    }
    (start..=end).find(|&p| is_port_available(p))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_probe_basic() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        assert!(!is_port_available(port));
        assert!(is_tcp_reachable("127.0.0.1", port, Duration::from_secs(1)));
        drop(listener);
        assert!(is_port_available(port));
    }

    #[test]
    fn invalid_pid_file_is_cleaned() {
        let dir = std::env::temp_dir().join(format!(
            "eui-status-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let pf = dir.join("pid.txt");
        std::fs::write(&pf, "not-a-pid").unwrap();
        let st = status_from_pid_file(&pf, None);
        assert!(!st.running && st.stale_cleaned);
        assert!(!pf.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
