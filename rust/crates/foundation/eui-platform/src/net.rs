//! 本机网卡 IP 与默认网关探测（对齐 `backend/utils/ip_util.py`）。

use std::net::{IpAddr, Ipv4Addr, UdpSocket};
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LanIp {
    pub name: String,
    pub ip: String,
    pub netmask: String,
}

/// 获取本机默认路由 IPv4 地址列表（去重、排除回环与网关自身）。
pub fn lan_ips() -> Vec<LanIp> {
    let gateway = default_gateway();
    let mut out: Vec<LanIp> = Vec::new();
    for target in ["8.8.8.8:80", "1.1.1.1:80", "223.5.5.5:80"] {
        let Ok(sock) = UdpSocket::bind("0.0.0.0:0") else {
            continue;
        };
        if sock.connect(target).is_err() {
            continue;
        }
        let Ok(addr) = sock.local_addr() else {
            continue;
        };
        let IpAddr::V4(v4) = addr.ip() else {
            continue;
        };
        let ip = v4.to_string();
        if ip.starts_with("127.") || ip == "0.0.0.0" {
            continue;
        }
        if gateway.as_ref() == Some(&v4) {
            continue;
        }
        if out.iter().any(|item| item.ip == ip) {
            continue;
        }
        out.push(LanIp {
            name: "default".to_string(),
            ip,
            netmask: String::new(),
        });
    }
    out
}

/// 解析 `/proc/net/route` 的默认路由网关（`Destination == 00000000`，网关列小端十六进制）。
pub fn parse_proc_net_route_gateway(content: &str) -> Option<Ipv4Addr> {
    for line in content.lines().skip(1) {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() < 3 || cols[1] != "00000000" {
            continue;
        }
        if let Ok(raw) = u32::from_str_radix(cols[2], 16) {
            let ip = Ipv4Addr::from(raw.to_le_bytes());
            if !ip.is_unspecified() {
                return Some(ip);
            }
        }
    }
    None
}

pub fn default_gateway() -> Option<Ipv4Addr> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(text) = std::fs::read_to_string("/proc/net/route") {
            if let Some(gw) = parse_proc_net_route_gateway(&text) {
                return Some(gw);
            }
        }
        None
    }
    #[cfg(windows)]
    {
        // 隐藏控制台窗口：Windows 桌面壳无控制台，直接派生 route.exe 会闪黑窗
        use std::path::Path;
        let out = eui_process::command::hidden_command(Path::new("route"))
            .args(["print", "-4", "0.0.0.0"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        parse_windows_route_gateway(&text)
    }
    #[cfg(target_os = "macos")]
    {
        use std::path::Path;
        let out = eui_process::command::hidden_command(Path::new("route"))
            .args(["-n", "get", "default"])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        for line in text.lines() {
            let t = line.trim();
            if let Some(rest) = t.strip_prefix("gateway:") {
                if let Ok(ip) = rest.trim().parse::<Ipv4Addr>() {
                    return Some(ip);
                }
            }
        }
        None
    }
    #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
    {
        None
    }
}

#[cfg(windows)]
fn parse_windows_route_gateway(text: &str) -> Option<Ipv4Addr> {
    for line in text.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.len() >= 5 && cols[0] == "0.0.0.0" && cols[1] == "0.0.0.0" {
            if let Ok(ip) = cols[2].parse::<Ipv4Addr>() {
                if !ip.is_unspecified() {
                    return Some(ip);
                }
            }
        }
    }
    None
}

/// 判断地址是否为回环/链路本地/组播等不适合暴露为 LAN IP 的地址。
pub fn is_routable_lan_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            !v4.is_loopback()
                && !v4.is_unspecified()
                && !v4.is_link_local()
                && !v4.is_multicast()
                && !v4.is_broadcast()
        }
        IpAddr::V6(v6) => !v6.is_loopback() && !v6.is_unspecified(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lan_ips_are_non_loopback() {
        for item in lan_ips() {
            assert!(!item.ip.starts_with("127."));
        }
    }

    #[test]
    fn proc_route_gateway_parses_little_endian() {
        let sample = "Iface Destination Gateway Flags RefCnt Use Metric Mask MTU Window IRTT\n\
                      eth0 00000000 0101A8C0 0003 0 0 100 00000000 0 0 0\n";
        assert_eq!(
            parse_proc_net_route_gateway(sample),
            Some(Ipv4Addr::new(192, 168, 1, 1))
        );
    }
}
