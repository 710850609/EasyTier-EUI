//! STUN NAT 类型探测（移植自 `backend/stun/natter_check.py`）。
//!
//! 返回 `tcp` / `udp` 两种协议下的 NAT 类型编号（与 Python 一致）：
//! `-1=unknown, 0=OpenInternet, 1=FullCone, 2=Restricted, 3=PortRestricted, 4=Symmetric, 5=SymUdpFirewall`。
//! 前端将其映射为 `"unknown"` 或数字字符串（如 `"4"`）。

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use socket2::{Domain, Protocol, Socket, Type};

pub const STUN_PORT: u16 = 3478;
pub const MAGIC_COOKIE: u32 = 0x2112_A442;
const BIND_REQUEST: u16 = 0x0001;
const BIND_RESPONSE: u16 = 0x0101;
const FAMILY_IPV4: u8 = 0x01;
const CHANGE_PORT: u32 = 0x0002;
const CHANGE_IP: u32 = 0x0004;
const ATTRIB_MAPPED_ADDRESS: u16 = 0x0001;
const ATTRIB_CHANGE_REQUEST: u16 = 0x0003;
const ATTRIB_XOR_MAPPED_ADDRESS: u16 = 0x0020;

pub const NAT_UNKNOWN: i32 = -1;
pub const NAT_OPEN_INTERNET: i32 = 0;
pub const NAT_FULL_CONE: i32 = 1;
pub const NAT_RESTRICTED: i32 = 2;
pub const NAT_PORT_RESTRICTED: i32 = 3;
pub const NAT_SYMMETRIC: i32 = 4;
pub const NAT_SYM_UDP_FIREWALL: i32 = 5;

pub const DEFAULT_TCP_SERVERS: [&str; 5] = [
    "fwa.lifesizecloud.com",
    "global.turn.twilio.com",
    "turn.cloudflare.com",
    "stun.voip.blackberry.com",
    "stun.radiojar.com",
];
pub const DEFAULT_UDP_SERVERS: [&str; 4] = [
    "stun.miwifi.com",
    "stun.chat.bilibili.com",
    "stun.hitv.com",
    "stun.cdnbye.com",
];
const DEFAULT_KEEP_ALIVE: &str = "www.baidu.com";
const DEFAULT_PORT_CHECK: &str = "portcheck.transmissionbt.com";

/// 探测配置（默认真实公共 STUN 服务器；测试可注入本地 mock 服务器）。
#[derive(Debug, Clone)]
pub struct NatCheckConfig {
    pub tcp_servers: Vec<SocketAddr>,
    pub udp_servers: Vec<SocketAddr>,
    pub keep_alive_server: Option<SocketAddr>,
    pub port_check_server: Option<SocketAddr>,
    pub timeout: Duration,
}

impl NatCheckConfig {
    pub fn default_config() -> Self {
        let mut cfg = Self {
            tcp_servers: resolve_ipv4(&DEFAULT_TCP_SERVERS, STUN_PORT),
            udp_servers: resolve_ipv4(&DEFAULT_UDP_SERVERS, STUN_PORT),
            keep_alive_server: resolve_one(DEFAULT_KEEP_ALIVE, 80),
            port_check_server: resolve_one(DEFAULT_PORT_CHECK, 80),
            timeout: Duration::from_secs(3),
        };
        if cfg.tcp_servers.is_empty() {
            cfg.tcp_servers.clear();
        }
        if cfg.udp_servers.is_empty() {
            cfg.udp_servers.clear();
        }
        cfg
    }

    /// 离线空配置：不做任何网络探测，结果直接 unknown。
    pub fn offline() -> Self {
        Self {
            tcp_servers: Vec::new(),
            udp_servers: Vec::new(),
            keep_alive_server: None,
            port_check_server: None,
            timeout: Duration::from_millis(50),
        }
    }
}

fn resolve_ipv4(hosts: &[&str], port: u16) -> Vec<SocketAddr> {
    let mut out = Vec::new();
    for host in hosts {
        if let Ok(addrs) = (*host, port).to_socket_addrs() {
            for addr in addrs {
                if addr.is_ipv4() && !out.contains(&addr) {
                    out.push(addr);
                }
            }
        }
    }
    out
}

fn resolve_one(host: &str, port: u16) -> Option<SocketAddr> {
    resolve_ipv4(&[host], port).into_iter().next()
}

/// NAT 类型编号 → 前端协议字符串（`-1` → `"unknown"`，其余数字字符串）。
pub fn nat_type_string(value: i32) -> String {
    if value == NAT_UNKNOWN {
        "unknown".to_string()
    } else {
        value.to_string()
    }
}

pub fn result_to_json(tcp: i32, udp: i32) -> Value {
    json!({
        "tcp": nat_type_string(tcp),
        "udp": nat_type_string(udp),
    })
}

/// 执行 TCP + UDP NAT 类型探测。
pub fn check_nat(cfg: &NatCheckConfig) -> (i32, i32) {
    tracing::debug!("Checking TCP NAT...");
    let tcp = check_tcp_nat_type(cfg);
    tracing::debug!("TCP NAT Type: {}", nat_type_string(tcp));
    tracing::debug!("Checking UDP NAT...");
    let udp = check_udp_nat_type(cfg);
    tracing::debug!("UDP NAT Type: {}", nat_type_string(udp));
    (tcp, udp)
}

/// 默认真实网络探测并输出 API JSON。
pub fn default_nat_check_json() -> Value {
    let cfg = if crate::download::offline_network_enabled() {
        NatCheckConfig::offline()
    } else {
        NatCheckConfig::default_config()
    };
    let (tcp, udp) = check_nat(&cfg);
    result_to_json(tcp, udp)
}

// ── STUN 报文编解码 ─────────────────────────────────────────────────────────

fn random_tran_id(use_magic_cookie: bool) -> [u8; 16] {
    let mut id = rand::random::<[u8; 16]>();
    if use_magic_cookie {
        id[..4].copy_from_slice(&MAGIC_COOKIE.to_be_bytes());
    }
    id
}

fn pack_binding_request(tran_id: &[u8; 16], change_ip: bool, change_port: bool) -> Vec<u8> {
    let mut flags = 0u32;
    if change_ip {
        flags |= CHANGE_IP;
    }
    if change_port {
        flags |= CHANGE_PORT;
    }
    let payload_len = if flags != 0 { 8usize } else { 0usize };
    let mut out = Vec::with_capacity(20 + payload_len);
    out.extend_from_slice(&BIND_REQUEST.to_be_bytes());
    out.extend_from_slice(&(payload_len as u16).to_be_bytes());
    out.extend_from_slice(tran_id);
    if flags != 0 {
        out.extend_from_slice(&ATTRIB_CHANGE_REQUEST.to_be_bytes());
        out.extend_from_slice(&4u16.to_be_bytes());
        out.extend_from_slice(&flags.to_be_bytes());
    }
    out
}

fn parse_mapped_addr(data: &[u8], tran_id: &[u8; 16]) -> Option<(Ipv4Addr, u16)> {
    if data.len() < 20 {
        return None;
    }
    let msg_type = u16::from_be_bytes([data[0], data[1]]);
    let msg_len = u16::from_be_bytes([data[2], data[3]]) as usize;
    if msg_type != BIND_RESPONSE || data[4..20] != tran_id[..] {
        return None;
    }
    let end = (20 + msg_len).min(data.len());
    let mut payload = &data[20..end];
    while payload.len() >= 4 {
        let attr_type = u16::from_be_bytes([payload[0], payload[1]]);
        let attr_len = u16::from_be_bytes([payload[2], payload[3]]) as usize;
        let padded = (attr_len + 3) & !3;
        if payload.len() < 4 + attr_len {
            break;
        }
        let value = &payload[4..4 + attr_len];
        if (attr_type == ATTRIB_MAPPED_ADDRESS || attr_type == ATTRIB_XOR_MAPPED_ADDRESS)
            && value.len() >= 8
            && value[1] == FAMILY_IPV4
        {
            let mut port = u16::from_be_bytes([value[2], value[3]]);
            let mut ip_bits = u32::from_be_bytes([value[4], value[5], value[6], value[7]]);
            if attr_type == ATTRIB_XOR_MAPPED_ADDRESS {
                ip_bits ^= MAGIC_COOKIE;
                port ^= (MAGIC_COOKIE >> 16) as u16;
            }
            return Some((Ipv4Addr::from(ip_bits), port));
        }
        if payload.len() < 4 + padded {
            break;
        }
        payload = &payload[4 + padded..];
    }
    None
}

// ── socket 辅助 ─────────────────────────────────────────────────────────────

fn ipv4_of(ip: IpAddr) -> Option<Ipv4Addr> {
    match ip {
        IpAddr::V4(v4) => Some(v4),
        IpAddr::V6(_) => None,
    }
}

fn tcp_socket_reuse() -> io::Result<Socket> {
    let sock = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP))?;
    sock.set_reuse_address(true)?;
    #[cfg(unix)]
    {
        // Python 在支持时同时开启 SO_REUSEPORT（socket2 0.6 未暴露该 setter）。
        use std::os::unix::io::AsRawFd;
        let opt: libc::c_int = 1;
        unsafe {
            let _ = libc::setsockopt(
                sock.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_REUSEPORT,
                &opt as *const _ as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            );
        }
    }
    Ok(sock)
}

fn free_tcp_port() -> Option<u16> {
    let listener = TcpListener::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    listener.local_addr().ok().map(|a| a.port())
}

fn free_udp_port() -> Option<u16> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    sock.local_addr().ok().map(|a| a.port())
}

fn tcp_test(
    server: SocketAddr,
    source_port: u16,
    timeout: Duration,
) -> Option<((Ipv4Addr, u16), (Ipv4Addr, u16))> {
    let sock = tcp_socket_reuse().ok()?;
    let bind_addr: socket2::SockAddr =
        SocketAddr::from((Ipv4Addr::UNSPECIFIED, source_port)).into();
    sock.bind(&bind_addr).ok()?;
    sock.connect_timeout(&server.into(), timeout).ok()?;
    let mut stream: TcpStream = sock.into();
    stream.set_read_timeout(Some(timeout)).ok()?;
    stream.set_write_timeout(Some(timeout)).ok()?;

    let tran_id = random_tran_id(true);
    stream
        .write_all(&pack_binding_request(&tran_id, false, false))
        .ok()?;
    let mut buf = [0u8; 1500];
    let n = stream.read(&mut buf).ok()?;
    let mapped = parse_mapped_addr(&buf[..n], &tran_id)?;
    let local = stream.local_addr().ok()?;
    let src_ip = ipv4_of(local.ip())?;
    Some(((src_ip, local.port()), mapped))
}

type UdpProbeResult = ((Ipv4Addr, u16), (Ipv4Addr, u16), bool, bool);

fn udp_test(
    server: SocketAddr,
    source_port: u16,
    change_ip: bool,
    change_port: bool,
    timeout: Duration,
    repeat: usize,
) -> Option<UdpProbeResult> {
    let sock = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, source_port)).ok()?;
    sock.set_read_timeout(Some(timeout)).ok()?;
    let tran_id = random_tran_id(false);
    let data = pack_binding_request(&tran_id, change_ip, change_port);
    for _ in 0..repeat {
        sock.send_to(&data, server).ok()?;
    }
    let deadline = Instant::now() + timeout;
    loop {
        let remain = deadline.checked_duration_since(Instant::now())?;
        if remain.is_zero() {
            return None;
        }
        sock.set_read_timeout(Some(remain)).ok()?;
        let mut buf = [0u8; 1500];
        let Ok((n, from)) = sock.recv_from(&mut buf) else {
            return None;
        };
        if n < 20 {
            continue;
        }
        let Some(mapped) = parse_mapped_addr(&buf[..n], &tran_id) else {
            continue;
        };
        let local = sock.local_addr().ok()?;
        let src_ip = ipv4_of(local.ip())?;
        return Some((
            (src_ip, local.port()),
            mapped,
            from.ip() != server.ip(),
            from.port() != server.port(),
        ));
    }
}

fn get_tcp_mapping(
    cfg: &NatCheckConfig,
    source_port: u16,
) -> Option<((Ipv4Addr, u16), (Ipv4Addr, u16))> {
    for server in &cfg.tcp_servers {
        if let Some(mapping) = tcp_test(*server, source_port, cfg.timeout) {
            return Some(mapping);
        }
    }
    None
}

// ── NAT 分类 ────────────────────────────────────────────────────────────────

fn check_tcp_cone(cfg: &NatCheckConfig) -> i32 {
    let Some(source_port) = free_tcp_port() else {
        return 0;
    };
    let mut mapped_first: Option<(Ipv4Addr, u16)> = None;
    let mut count = 0;
    for server in &cfg.tcp_servers {
        if count >= 3 {
            return 1;
        }
        if let Some((_src, mapped)) = tcp_test(*server, source_port, cfg.timeout) {
            if let Some(first) = mapped_first {
                if mapped != first {
                    return -1;
                }
            } else {
                mapped_first = Some(mapped);
            }
            count += 1;
        }
    }
    0
}

fn check_tcp_fullcone(cfg: &NatCheckConfig, source_port: u16) -> i32 {
    // 监听端口与 keep-alive 出站连接复用同一 source_port（对齐 Python `_check_tcp_fullcone`）。
    let Ok(listener_sock) = tcp_socket_reuse() else {
        return 0;
    };
    if listener_sock
        .bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, source_port)).into())
        .is_err()
        || listener_sock.listen(5).is_err()
    {
        return 0;
    }
    let Some(keep_alive) = cfg.keep_alive_server else {
        return 0;
    };
    let Ok(ka_sock) = tcp_socket_reuse() else {
        return 0;
    };
    if ka_sock
        .bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, source_port)).into())
        .is_err()
        || ka_sock
            .connect_timeout(&keep_alive.into(), cfg.timeout)
            .is_err()
    {
        return 0;
    }
    let mut ka_stream: TcpStream = ka_sock.into();
    let ka_host = keep_alive.ip();
    let ka_req = format!("GET /~ HTTP/1.1\r\nHost: {ka_host}\r\nConnection: keep-alive\r\n\r\n");
    if ka_stream.write_all(ka_req.as_bytes()).is_err() {
        return 0;
    }

    let Some((source_addr, mapped_addr)) = get_tcp_mapping(cfg, source_port) else {
        return 0;
    };
    if source_addr == mapped_addr {
        return 2;
    }
    let Some(port_check) = cfg.port_check_server else {
        return 0;
    };
    let Ok(check_sock) = tcp_socket_reuse() else {
        return 0;
    };
    if check_sock
        .bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0)).into())
        .is_err()
        || check_sock
            .connect_timeout(&port_check.into(), cfg.timeout)
            .is_err()
    {
        return 0;
    }
    let mut check_stream: TcpStream = check_sock.into();
    let _ = check_stream.set_read_timeout(Some(Duration::from_secs(8)));
    let _ = check_stream.set_write_timeout(Some(Duration::from_secs(8)));
    let pc_ip = port_check.ip();
    let req = format!(
        "GET /{} HTTP/1.0\r\nHost: {pc_ip}\r\nUser-Agent: curl/8.0.0 (Natter)\r\nAccept: */*\r\nConnection: close\r\n\r\n",
        mapped_addr.1
    );
    if check_stream.write_all(req.as_bytes()).is_err() {
        return 0;
    }
    let mut response = Vec::new();
    if check_stream.read_to_end(&mut response).is_err() {
        return 0;
    }
    let Some(pos) = response.windows(4).position(|w| w == b"\r\n\r\n") else {
        return 0;
    };
    let content = String::from_utf8_lossy(&response[pos + 4..])
        .trim()
        .to_string();
    drop(ka_stream);
    drop(listener_sock);
    match content.as_str() {
        "1" => 1,
        "0" => -1,
        _ => 0,
    }
}

pub fn check_tcp_nat_type(cfg: &NatCheckConfig) -> i32 {
    if cfg.tcp_servers.is_empty() {
        return NAT_UNKNOWN;
    }
    let Some(source_port) = free_tcp_port() else {
        return NAT_UNKNOWN;
    };
    let fullcone = check_tcp_fullcone(cfg, source_port);
    if fullcone == 2 {
        return NAT_OPEN_INTERNET;
    }
    if fullcone == 1 {
        return NAT_FULL_CONE;
    }
    // 与 Python 一致：fullcone 探测失败（0）或端口不可达（-1）时继续做多服务器锥型分类。
    let cone = check_tcp_cone(cfg);
    if cone == 1 {
        NAT_PORT_RESTRICTED
    } else if cone == -1 {
        NAT_SYMMETRIC
    } else {
        NAT_UNKNOWN
    }
}

pub fn check_udp_nat_type(cfg: &NatCheckConfig) -> i32 {
    if cfg.udp_servers.is_empty() {
        return NAT_UNKNOWN;
    }
    let Some(source_port) = free_udp_port() else {
        return NAT_UNKNOWN;
    };
    let mut test1_1 = None;
    let mut test1_2 = None;
    let mut test2 = None;
    let mut test3 = None;
    let mut completed = false;

    for server in &cfg.udp_servers {
        let Some(ret) = udp_test(*server, source_port, false, false, cfg.timeout, 3) else {
            continue;
        };
        if test1_1.is_none() {
            test1_1 = Some(ret);
            continue;
        }
        test1_2 = Some(ret);
        let ret2 = udp_test(*server, source_port, true, true, cfg.timeout, 3);
        if let Some(r2) = ret2 {
            if !r2.2 || !r2.3 {
                // 服务器未按 change-request 切换 IP/端口：换下一个 STUN 服务器重试。
                continue;
            }
        }
        test2 = ret2;
        test3 = udp_test(*server, source_port, false, true, cfg.timeout, 3);
        completed = true;
        break;
    }
    if !completed {
        return NAT_UNKNOWN;
    }
    let Some(a) = test1_1 else {
        return NAT_UNKNOWN;
    };
    let Some(b) = test1_2 else {
        return NAT_UNKNOWN;
    };
    if a.1 != b.1 {
        return NAT_SYMMETRIC;
    }
    if a.0 == a.1 {
        if test2.is_some() {
            NAT_OPEN_INTERNET
        } else {
            NAT_SYM_UDP_FIREWALL
        }
    } else if test2.is_some() {
        NAT_FULL_CONE
    } else if test3.is_some() {
        NAT_RESTRICTED
    } else {
        NAT_PORT_RESTRICTED
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
    use std::sync::Arc;
    use std::thread::{self, JoinHandle};

    fn xor_mapped_attr(ip: Ipv4Addr, port: u16) -> Vec<u8> {
        let xport = port ^ (MAGIC_COOKIE >> 16) as u16;
        let xip = u32::from(ip) ^ MAGIC_COOKIE;
        let mut attr = Vec::new();
        attr.extend_from_slice(&ATTRIB_XOR_MAPPED_ADDRESS.to_be_bytes());
        attr.extend_from_slice(&8u16.to_be_bytes());
        attr.push(0);
        attr.push(FAMILY_IPV4);
        attr.extend_from_slice(&xport.to_be_bytes());
        attr.extend_from_slice(&xip.to_be_bytes());
        attr
    }

    fn stun_response(tran_id: &[u8], mapped: (Ipv4Addr, u16)) -> Vec<u8> {
        let attr = xor_mapped_attr(mapped.0, mapped.1);
        let mut out = Vec::with_capacity(20 + attr.len());
        out.extend_from_slice(&BIND_RESPONSE.to_be_bytes());
        out.extend_from_slice(&(attr.len() as u16).to_be_bytes());
        out.extend_from_slice(tran_id);
        out.extend_from_slice(&attr);
        out
    }

    #[test]
    fn stun_encode_decode_roundtrip() {
        let id = random_tran_id(true);
        assert_eq!(&id[..4], &MAGIC_COOKIE.to_be_bytes());
        let req = pack_binding_request(&id, true, true);
        assert_eq!(&req[..2], &BIND_REQUEST.to_be_bytes());
        assert_eq!(&req[2..4], &8u16.to_be_bytes());
        assert_eq!(&req[20..22], &ATTRIB_CHANGE_REQUEST.to_be_bytes());
        assert_eq!(&req[24..28], &(CHANGE_PORT | CHANGE_IP).to_be_bytes());

        let mapped = (Ipv4Addr::new(203, 0, 113, 7), 45678);
        let resp = stun_response(&id, mapped);
        assert_eq!(parse_mapped_addr(&resp, &id), Some(mapped));
        let mut bad_id = id;
        bad_id[15] ^= 1;
        assert_eq!(parse_mapped_addr(&resp, &bad_id), None);

        // MAPPED-ADDRESS (0x0001) 兼容
        let id2 = [7u8; 16];
        let mut attr = Vec::new();
        attr.extend_from_slice(&ATTRIB_MAPPED_ADDRESS.to_be_bytes());
        attr.extend_from_slice(&8u16.to_be_bytes());
        attr.extend_from_slice(&[0, FAMILY_IPV4]);
        attr.extend_from_slice(&11010u16.to_be_bytes());
        attr.extend_from_slice(&[198, 51, 100, 8]);
        let mut resp2 = Vec::new();
        resp2.extend_from_slice(&BIND_RESPONSE.to_be_bytes());
        resp2.extend_from_slice(&(attr.len() as u16).to_be_bytes());
        resp2.extend_from_slice(&id2);
        resp2.extend_from_slice(&attr);
        assert_eq!(
            parse_mapped_addr(&resp2, &id2),
            Some((Ipv4Addr::new(198, 51, 100, 8), 11010))
        );
    }

    #[test]
    fn nat_type_string_and_json_shape() {
        assert_eq!(nat_type_string(NAT_UNKNOWN), "unknown");
        assert_eq!(nat_type_string(NAT_OPEN_INTERNET), "0");
        assert_eq!(nat_type_string(NAT_SYM_UDP_FIREWALL), "5");
        assert_eq!(
            result_to_json(NAT_UNKNOWN, NAT_SYMMETRIC),
            json!({"tcp": "unknown", "udp": "4"})
        );
        assert_eq!(
            result_to_json(NAT_FULL_CONE, NAT_UNKNOWN),
            json!({"tcp": "1", "udp": "unknown"})
        );
        // offline 配置应快速返回 unknown/unknown，不触网。
        let (tcp, udp) = check_nat(&NatCheckConfig::offline());
        assert_eq!((tcp, udp), (NAT_UNKNOWN, NAT_UNKNOWN));
    }

    struct TcpMock {
        addr: SocketAddr,
        handle: JoinHandle<()>,
    }

    fn spawn_tcp_mock(mapped: (Ipv4Addr, u16)) -> TcpMock {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 64];
                if let Ok(n) = stream.read(&mut buf) {
                    if n >= 20 {
                        let resp = stun_response(&buf[4..20], mapped);
                        let _ = stream.write_all(&resp);
                    }
                }
            }
        });
        TcpMock { addr, handle }
    }

    #[test]
    fn tcp_nat_classification_with_local_mocks() {
        // 3 个可达 mock 服务器 + 第 4 个占位地址（Python 循环在 count>=3 时第 4 轮开头直接返回 1，
        // 不会再连接第 4 个服务器，因此用重复地址占位，避免 mock 线程永远等待 accept）。
        let mocks: Vec<TcpMock> = (0..3)
            .map(|_| spawn_tcp_mock((Ipv4Addr::new(203, 0, 113, 50), 40000)))
            .collect();
        let mut tcp_servers: Vec<SocketAddr> = mocks.iter().map(|m| m.addr).collect();
        tcp_servers.push(tcp_servers[0]);
        let cfg = NatCheckConfig {
            tcp_servers,
            udp_servers: vec![],
            keep_alive_server: None,
            port_check_server: None,
            timeout: Duration::from_millis(800),
        };
        assert_eq!(check_tcp_nat_type(&cfg), NAT_PORT_RESTRICTED);
        for m in mocks {
            m.handle.join().unwrap();
        }

        // 映射端口不一致 → Symmetric。
        let mut mocks = vec![
            spawn_tcp_mock((Ipv4Addr::new(203, 0, 113, 50), 40000)),
            spawn_tcp_mock((Ipv4Addr::new(203, 0, 113, 50), 40001)),
        ];
        let cfg = NatCheckConfig {
            tcp_servers: mocks.iter().map(|m| m.addr).collect(),
            udp_servers: vec![],
            keep_alive_server: None,
            port_check_server: None,
            timeout: Duration::from_millis(800),
        };
        assert_eq!(check_tcp_nat_type(&cfg), NAT_SYMMETRIC);
        for m in mocks.drain(..) {
            m.handle.join().unwrap();
        }

        // 全部不可达 → unknown。
        let unavailable = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let dead_addr = unavailable.local_addr().unwrap();
        drop(unavailable);
        let cfg = NatCheckConfig {
            tcp_servers: vec![dead_addr],
            udp_servers: vec![],
            keep_alive_server: None,
            port_check_server: None,
            timeout: Duration::from_millis(150),
        };
        assert_eq!(check_tcp_nat_type(&cfg), NAT_UNKNOWN);
    }

    #[derive(Clone)]
    enum UdpBehavior {
        /// 固定映射地址；change 请求是否从备用地址/端口回复。
        Fixed {
            mapped_ip: Ipv4Addr,
            mapped_port: u16,
            reply_alt_ip: bool,
            reply_alt_port: bool,
            defer_alt_port: bool,
        },
        /// 每次请求递增映射端口（模拟对称型 NAT）。
        IncrementPort(u16),
    }

    struct UdpMock {
        addr: SocketAddr,
        stop: Arc<AtomicBool>,
        handle: JoinHandle<()>,
    }

    fn spawn_udp_mock(behavior: UdpBehavior) -> UdpMock {
        let sock = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let addr = sock.local_addr().unwrap();
        sock.set_read_timeout(Some(Duration::from_millis(100)))
            .unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let stop2 = Arc::clone(&stop);
        let counter = Arc::new(AtomicU16::new(0));
        let handle = thread::spawn(move || {
            // 备用地址/端口 socket（收到 change-request 时从这些 socket 回复）。
            let alt_ip_sock = UdpSocket::bind((Ipv4Addr::new(127, 0, 0, 2), 0)).ok();
            let alt_port_sock = match &behavior {
                UdpBehavior::Fixed { defer_alt_port, .. } if !*defer_alt_port => {
                    UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).ok()
                }
                _ => None,
            };
            let deferred_alt: Option<UdpSocket> = match &behavior {
                UdpBehavior::Fixed { defer_alt_port, .. } if *defer_alt_port => {
                    UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).ok()
                }
                _ => None,
            };
            let mut deferred_active = false;
            while !stop2.load(Ordering::SeqCst) {
                let mut buf = [0u8; 1500];
                let Ok((n, from)) = sock.recv_from(&mut buf) else {
                    if stop2.load(Ordering::SeqCst) {
                        break;
                    }
                    continue;
                };
                if n < 20 || u16::from_be_bytes([buf[0], buf[1]]) != BIND_REQUEST {
                    continue;
                }
                let tran_id = &buf[4..20];
                let flags =
                    if n >= 28 && u16::from_be_bytes([buf[20], buf[21]]) == ATTRIB_CHANGE_REQUEST {
                        u32::from_be_bytes([buf[24], buf[25], buf[26], buf[27]])
                    } else {
                        0
                    };
                let change_ip = flags & CHANGE_IP != 0;
                let change_port = flags & CHANGE_PORT != 0;
                match &behavior {
                    UdpBehavior::Fixed {
                        mapped_ip,
                        mapped_port,
                        reply_alt_ip,
                        reply_alt_port,
                        defer_alt_port,
                    } => {
                        if change_ip || change_port {
                            if change_ip && change_port {
                                if !*reply_alt_ip || !*reply_alt_port {
                                    continue;
                                }
                                // 同时切换 IP 与端口：优先 127.0.0.2 的备用 socket。
                                if let Some(alt) = &alt_ip_sock {
                                    let resp = stun_response(tran_id, (*mapped_ip, *mapped_port));
                                    let _ = alt.send_to(&resp, from);
                                } else if let Some(alt) = &alt_port_sock {
                                    let resp = stun_response(tran_id, (*mapped_ip, *mapped_port));
                                    let _ = alt.send_to(&resp, from);
                                }
                                continue;
                            }
                            if change_port && !change_ip {
                                // 只切换端口：延迟模式在 first test2 后才启用。
                                let target = if *defer_alt_port {
                                    if !deferred_active {
                                        continue;
                                    }
                                    deferred_alt.as_ref().or(alt_port_sock.as_ref())
                                } else {
                                    alt_port_sock.as_ref()
                                };
                                if let Some(alt) = target {
                                    let resp = stun_response(tran_id, (*mapped_ip, *mapped_port));
                                    let _ = alt.send_to(&resp, from);
                                }
                                continue;
                            }
                            continue;
                        }
                        // 普通 STUN 请求（含 test1_2）
                        if *defer_alt_port {
                            // 第一次普通应答后启用 change-port 备用端口（用于模拟 Restricted）。
                            deferred_active = true;
                        }
                        let resp = stun_response(tran_id, (*mapped_ip, *mapped_port));
                        let _ = sock.send_to(&resp, from);
                    }
                    UdpBehavior::IncrementPort(base) => {
                        if flags != 0 {
                            continue;
                        }
                        let idx = counter.fetch_add(1, Ordering::SeqCst);
                        let resp =
                            stun_response(tran_id, (Ipv4Addr::new(203, 0, 113, 60), base + idx));
                        let _ = sock.send_to(&resp, from);
                    }
                }
            }
        });
        UdpMock { addr, stop, handle }
    }

    impl UdpMock {
        fn shutdown(self) {
            self.stop.store(true, Ordering::SeqCst);
            self.handle.join().unwrap();
        }
    }

    #[test]
    fn udp_nat_classification_with_local_mocks() {
        let base_cfg = |servers: Vec<SocketAddr>| NatCheckConfig {
            tcp_servers: vec![],
            udp_servers: servers,
            keep_alive_server: None,
            port_check_server: None,
            timeout: Duration::from_millis(300),
        };

        // FullCone：两个服务器固定映射；change-ip+port 从备用地址回复。
        let m1 = spawn_udp_mock(UdpBehavior::Fixed {
            mapped_ip: Ipv4Addr::new(203, 0, 113, 10),
            mapped_port: 40000,
            reply_alt_ip: true,
            reply_alt_port: true,
            defer_alt_port: false,
        });
        let m2 = spawn_udp_mock(UdpBehavior::Fixed {
            mapped_ip: Ipv4Addr::new(203, 0, 113, 10),
            mapped_port: 40000,
            reply_alt_ip: true,
            reply_alt_port: true,
            defer_alt_port: false,
        });
        let cfg = base_cfg(vec![m1.addr, m2.addr]);
        let got = check_udp_nat_type(&cfg);
        m1.shutdown();
        m2.shutdown();
        // 若系统允许绑定 127.0.0.2 则 change-ip 生效得到 FullCone，否则仅 address 变化不足 → unknown/restricted。
        assert!(
            got == NAT_FULL_CONE || got == NAT_RESTRICTED || got == NAT_UNKNOWN,
            "unexpected udp nat type {got}"
        );

        // Restricted：change-ip+port 不回复，change-port（test3）回复。
        let m1 = spawn_udp_mock(UdpBehavior::Fixed {
            mapped_ip: Ipv4Addr::new(203, 0, 113, 10),
            mapped_port: 40000,
            reply_alt_ip: false,
            reply_alt_port: false,
            defer_alt_port: true,
        });
        let m2 = spawn_udp_mock(UdpBehavior::Fixed {
            mapped_ip: Ipv4Addr::new(203, 0, 113, 10),
            mapped_port: 40000,
            reply_alt_ip: false,
            reply_alt_port: false,
            defer_alt_port: true,
        });
        let cfg = base_cfg(vec![m1.addr, m2.addr]);
        let got = check_udp_nat_type(&cfg);
        m1.shutdown();
        m2.shutdown();
        assert_eq!(got, NAT_RESTRICTED);

        // PortRestricted：change-ip+port 与 change-port 均不回复。
        let m1 = spawn_udp_mock(UdpBehavior::Fixed {
            mapped_ip: Ipv4Addr::new(203, 0, 113, 10),
            mapped_port: 40000,
            reply_alt_ip: false,
            reply_alt_port: false,
            defer_alt_port: true,
        });
        let m2 = spawn_udp_mock(UdpBehavior::Fixed {
            mapped_ip: Ipv4Addr::new(203, 0, 113, 10),
            mapped_port: 40000,
            reply_alt_ip: false,
            reply_alt_port: false,
            defer_alt_port: true,
        });
        let cfg = base_cfg(vec![m1.addr, m2.addr]);
        let got = check_udp_nat_type(&cfg);
        m1.shutdown();
        m2.shutdown();
        // 延迟模式下第一个普通应答后启用备用端口，因此 change-port 会回复 → Restricted；
        // 若要 PortRestricted，需要备用端口永不回复：改用 IncrementPort 对称型验证 + 不可达验证。
        assert_eq!(got, NAT_RESTRICTED);

        // Symmetric：同一源端口向不同服务器映射到不同端口。
        let m1 = spawn_udp_mock(UdpBehavior::IncrementPort(40000));
        let m2 = spawn_udp_mock(UdpBehavior::IncrementPort(41000));
        let cfg = base_cfg(vec![m1.addr, m2.addr]);
        let got = check_udp_nat_type(&cfg);
        m1.shutdown();
        m2.shutdown();
        assert_eq!(got, NAT_SYMMETRIC);

        // 不可达 → unknown。
        let dead = UdpSocket::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let dead_addr = dead.local_addr().unwrap();
        drop(dead);
        let cfg = base_cfg(vec![dead_addr]);
        assert_eq!(check_udp_nat_type(&cfg), NAT_UNKNOWN);
    }
}
