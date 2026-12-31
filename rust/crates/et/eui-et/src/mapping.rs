//! 统一映射助手（对齐 `backend/et_adapters/et_util.py`，逐字段一致）。

use std::collections::{BTreeMap, BTreeSet};
use std::net::IpAddr;

use serde_json::Value;

use crate::models::{PeerQuery, PeerView, ProxyInfo, RelayHop};

const NAT_TYPE_NAMES: [&str; 10] = [
    "Unknown",          // 0
    "OpenInternet",     // 1
    "NoPAT",            // 2
    "FullCone",         // 3
    "Restricted",       // 4
    "PortRestricted",   // 5
    "Symmetric",        // 6
    "SymUdpFirewall",   // 7
    "SymmetricEasyInc", // 8
    "SymmetricEasyDec", // 9
];

const KNOWN_SCHEMES: [&str; 7] = ["tcp", "udp", "wg", "quic", "ws", "wss", "faketcp"];

/// 规范化版本号（去 v 前缀与构建哈希后缀，nightly 小写）。
pub fn normalize_version(v: &str) -> String {
    let v = v.trim();
    if v.eq_ignore_ascii_case("nightly") {
        return "nightly".to_string();
    }
    v.trim_start_matches('v')
        .split('-')
        .next()
        .unwrap_or("")
        .to_string()
}

/// 整数或 `{addr: int}` → 点分十进制 IPv4；0 → 空串。
pub fn addr_to_ipv4(addr: &Value) -> String {
    let a: u32 = match addr {
        Value::Number(n) => n.as_u64().unwrap_or(0) as u32,
        Value::Object(o) => o.get("addr").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        _ => 0,
    };
    if a == 0 {
        return String::new();
    }
    format!(
        "{}.{}.{}.{}",
        (a >> 24) & 0xFF,
        (a >> 16) & 0xFF,
        (a >> 8) & 0xFF,
        a & 0xFF
    )
}

/// `{address, network_length}` → "ip/len"。
pub fn inet_to_str(inet: &Value) -> String {
    let ip = addr_to_ipv4(inet.get("address").unwrap_or(&Value::Null));
    let len = inet
        .get("network_length")
        .and_then(|v| v.as_i64())
        .unwrap_or(32);
    if ip.is_empty() {
        String::new()
    } else {
        format!("{ip}/{len}")
    }
}

/// UUID 对象（4 个 32 位部分）→ 标准 UUID 字符串。
pub fn uuid_to_str(uuid_obj: &Value) -> String {
    if !uuid_obj.is_object() || uuid_obj.as_object().map(|o| o.is_empty()).unwrap_or(true) {
        return String::new();
    }
    let part = |k: &str| uuid_obj.get(k).and_then(|v| v.as_u64()).unwrap_or(0) as u32;
    let high = ((part("part1") as u64) << 32) | part("part2") as u64;
    let low = ((part("part3") as u64) << 32) | part("part4") as u64;
    let s = format!("{high:016x}{low:016x}");
    format!(
        "{}-{}-{}-{}-{}",
        &s[0..8],
        &s[8..12],
        &s[12..16],
        &s[16..20],
        &s[20..32]
    )
}

pub fn is_ipv6_url(url: &str) -> bool {
    match url.split_once("://") {
        Some((_, rest)) => rest.starts_with('['),
        None => false,
    }
}

pub fn is_ipv6_tunnel(tunnel_type: &str, tunnel: &Value) -> bool {
    if let Some((_, rest)) = tunnel_type.split_once("://") {
        if rest.starts_with('[') {
            return true;
        }
    }
    for key in ["resolved_remote_addr", "local_addr", "remote_addr"] {
        if let Some(url) = tunnel
            .get(key)
            .and_then(|a| a.get("url"))
            .and_then(|u| u.as_str())
        {
            if is_ipv6_url(url) {
                return true;
            }
        }
    }
    false
}

/// 隧道类型格式化：IPv6 追加 '6' 后缀。
pub fn format_tunnel_type(tunnel: &Value) -> String {
    let tunnel_type = tunnel
        .get("tunnel_type")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if tunnel_type.is_empty() {
        return String::new();
    }
    let is_v6 = is_ipv6_tunnel(tunnel_type, tunnel);
    let scheme = tunnel_type
        .split_once("://")
        .map(|(s, _)| s)
        .unwrap_or(tunnel_type);
    let base = scheme.trim_end_matches('6');
    if KNOWN_SCHEMES.contains(&base) {
        if is_v6 {
            format!("{base}6")
        } else {
            base.to_string()
        }
    } else {
        scheme.to_string()
    }
}

/// 字节数 → 可读格式（对齐 `humanize_bytes`，for_short：≥10 取整）。
pub fn humanize_bytes(size: f64, for_short: bool) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut s = size;
    for unit in units {
        if s.abs() < 1024.0 {
            if for_short && s >= 10.0 {
                return format!("{} {unit}", s as i64);
            }
            return format!("{s:.2} {unit}");
        }
        s /= 1024.0;
    }
    format!("{s:.2} PB")
}

pub fn latency_to_ms(latency_us: f64) -> f64 {
    if latency_us <= 0.0 {
        return 0.0;
    }
    (latency_us / 1000.0 * 100.0).round() / 100.0
}

/// NAT 类型 → 可读字符串。
pub fn format_nat_type(nat: &Value) -> String {
    let idx = match nat {
        Value::Number(n) => n.as_i64().unwrap_or(-1),
        Value::String(s) => match s.parse::<i64>() {
            Ok(i) => i,
            Err(_) => return s.clone(),
        },
        _ => -1,
    };
    if (0..10).contains(&idx) {
        NAT_TYPE_NAMES[idx as usize].to_string()
    } else {
        "Unknown".to_string()
    }
}

/// 路由代价 → 可读字符串（0=Local, 1=p2p, 其它=relay(n)）。
pub fn format_cost(cost: i64) -> String {
    match cost {
        0 => "Local".to_string(),
        1 => "p2p".to_string(),
        n => format!("relay({n})"),
    }
}

fn conns_of(peer: &Value) -> &[Value] {
    peer.get("conns")
        .and_then(|c| c.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[])
}

fn default_conn_id(peer: &Value) -> String {
    uuid_to_str(peer.get("default_conn_id").unwrap_or(&Value::Null))
}

fn stats_latency_us(stats: &Value) -> f64 {
    stats
        .get("latency_us")
        .and_then(value_as_f64)
        .unwrap_or(0.0)
}

/// 从 peer 提取延迟（毫秒字符串），优先默认连接，其次最小延迟。
pub fn get_latency_ms(peer: &Value) -> String {
    let default_id = default_conn_id(peer);
    let mut best: Option<f64> = None;
    for conn in conns_of(peer) {
        let stats = &conn["stats"];
        if stats.is_null() {
            continue;
        }
        let lat = stats_latency_us(stats);
        if !default_id.is_empty()
            && conn.get("conn_id").and_then(|v| v.as_str()) == Some(default_id.as_str())
        {
            return format!("{:.2}", lat / 1000.0);
        }
        match best {
            None => best = Some(lat),
            Some(b) if lat < b => best = Some(lat),
            _ => {}
        }
    }
    match best {
        Some(b) => format!("{:.2}", b / 1000.0),
        None => "-".to_string(),
    }
}

/// 从 peer 提取丢包率（默认连接优先，否则第一个）。
pub fn get_loss_rate(peer: &Value) -> String {
    let default_id = default_conn_id(peer);
    let mut best: Option<f64> = None;
    for conn in conns_of(peer) {
        let lr = conn
            .get("loss_rate")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        if !default_id.is_empty()
            && conn.get("conn_id").and_then(|v| v.as_str()) == Some(default_id.as_str())
        {
            return format!("{:.1}%", lr * 100.0);
        }
        if best.is_none() {
            best = Some(lr);
        }
    }
    match best {
        Some(b) => format!("{:.1}%", b * 100.0),
        None => "-".to_string(),
    }
}

pub fn value_as_f64(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

fn sum_stat(peer: &Value, key: &str) -> f64 {
    conns_of(peer)
        .iter()
        .filter_map(|c| c.get("stats"))
        .filter(|s| !s.is_null())
        .filter_map(|s| s.get(key))
        .filter_map(value_as_f64)
        .sum()
}

pub fn get_rx_bytes(peer: &Value) -> String {
    let total = sum_stat(peer, "rx_bytes");
    if total > 0.0 {
        humanize_bytes(total, false)
    } else {
        "-".to_string()
    }
}

pub fn get_tx_bytes(peer: &Value) -> String {
    let total = sum_stat(peer, "tx_bytes");
    if total > 0.0 {
        humanize_bytes(total, false)
    } else {
        "-".to_string()
    }
}

/// 提取连接协议列表（去重，逗号连接）。
pub fn get_conn_protos(peer: &Value) -> String {
    let mut protos: Vec<String> = Vec::new();
    for conn in conns_of(peer) {
        let tunnel = &conn["tunnel"];
        if tunnel.is_null() {
            continue;
        }
        let tt = format_tunnel_type(tunnel);
        if !tt.is_empty() && !protos.contains(&tt) {
            protos.push(tt);
        }
    }
    if protos.is_empty() {
        "-".to_string()
    } else {
        protos.join(",")
    }
}

/// 提取远端地址列表（去重）。
pub fn get_remote_addrs(peer: &Value) -> Vec<String> {
    let mut addrs: Vec<String> = Vec::new();
    for conn in conns_of(peer) {
        let tunnel = &conn["tunnel"];
        if tunnel.is_null() {
            continue;
        }
        let url = tunnel
            .get("resolved_remote_addr")
            .and_then(|a| a.get("url"))
            .and_then(|u| u.as_str())
            .or_else(|| {
                tunnel
                    .get("remote_addr")
                    .and_then(|a| a.get("url"))
                    .and_then(|u| u.as_str())
            });
        if let Some(u) = url {
            if !u.is_empty() && !addrs.contains(&u.to_string()) {
                addrs.push(u.to_string());
            }
        }
    }
    addrs
}

fn value_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn str_or_empty(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}

fn strings_of(v: &Value) -> Vec<String> {
    v.as_array()
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default()
}

fn first_peer_uri(peer: &Value) -> Option<String> {
    peer.get("conns")
        .and_then(|c| c.as_array())
        .and_then(|a| a.first())
        .and_then(|c| c.get("tunnel"))
        .and_then(|t| t.get("remote_addr"))
        .and_then(|r| r.get("url"))
        .and_then(|u| u.as_str())
        .filter(|s| !s.is_empty())
        .map(String::from)
}

fn pid_key(route: &Value, peer: &Value) -> Option<String> {
    let cand = peer.get("peer_id").filter(|v| truthy(v));
    let raw = cand.or_else(|| route.get("peer_id"))?;
    let s = value_to_string(raw);
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

/// 对齐 Python `or` 真值语义（0 / 空串 / null / 空对象视为假）。
fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

fn inet_cidr(ipv4: &str, inet: &Value) -> String {
    if ipv4.is_empty() {
        return String::new();
    }
    match inet.get("network_length").and_then(|v| v.as_i64()) {
        Some(len) => format!("{ipv4}/{len}"),
        None => {
            let s = inet_to_str(inet);
            if s.is_empty() {
                format!("{ipv4}/32")
            } else {
                s
            }
        }
    }
}

/// 统一 route+peer → `PeerView`（CLI 与 FFI 同构，逐字段对齐 Python `get_peers`）。
pub fn pair_to_view(
    route: &Value,
    peer: &Value,
    has_peer: bool,
    relay_path: Vec<RelayHop>,
) -> PeerView {
    let ipv4_inet = &route["ipv4_addr"];
    let ipv4 = addr_to_ipv4(ipv4_inet.get("address").unwrap_or(&Value::Null));
    let cidr = inet_cidr(&ipv4, ipv4_inet);
    let cost_num = route.get("cost").and_then(|v| v.as_i64()).unwrap_or(0);

    let lat_ms = if cost_num == 1 {
        get_latency_ms(peer)
    } else {
        match route
            .get("path_latency_latency_first")
            .and_then(value_as_f64)
        {
            Some(v) => format!("{v:.2}"),
            None => "-".to_string(),
        }
    };

    let stun = &route["stun_info"]["udp_nat_type"];
    PeerView {
        cidr,
        ipv4,
        hostname: str_or_empty(&route["hostname"]),
        cost: format_cost(cost_num),
        lat_ms,
        loss_rate: if has_peer {
            get_loss_rate(peer)
        } else {
            "0.0%".to_string()
        },
        rx_bytes: if has_peer {
            get_rx_bytes(peer)
        } else {
            "0 B".to_string()
        },
        tx_bytes: if has_peer {
            get_tx_bytes(peer)
        } else {
            "0 B".to_string()
        },
        tunnel_proto: if has_peer {
            get_conn_protos(peer)
        } else {
            String::new()
        },
        nat_type: format_nat_type(stun),
        id: value_to_string(route.get("peer_id").unwrap_or(&Value::Null)),
        version: route
            .get("version")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or("unknown")
            .to_string(),
        relay_path,
        proxy_cidrs: strings_of(&route["proxy_cidrs"]),
        proxy_info: Vec::new(),
        peer_uri: first_peer_uri(peer),
    }
}

/// 保留 Python 单参数签名：仅 route+peer（默认无 relay_path、has_peer 按 peer 非空）。
pub fn route_to_view(route: &Value, peer: &Value) -> PeerView {
    let has_peer = truthy(peer);
    pair_to_view(route, peer, has_peer, Vec::new())
}

/// 构造中继路径：沿 `next_hop_peer_id` 回溯（步数上限 `cost`），反转后仅取第 1 跳。
fn build_relay_path(
    start_pid: &str,
    cost: i64,
    by_pid: &BTreeMap<String, (&Value, &Value)>,
) -> Vec<RelayHop> {
    if cost <= 1 {
        return Vec::new();
    }
    let mut steps: Vec<RelayHop> = Vec::new();
    let mut cur = Some(start_pid.to_string());
    while let Some(cp) = cur {
        if steps.len() as i64 >= cost {
            break;
        }
        let Some((cur_route, cur_peer)) = by_pid.get(&cp) else {
            break;
        };
        steps.push(RelayHop {
            hostname: str_or_empty(&cur_route["hostname"]),
            remote_addrs: get_remote_addrs(cur_peer),
        });
        let next = cur_route
            .get("next_hop_peer_id")
            .map(value_to_string)
            .unwrap_or_default();
        if next.is_empty() || next == cp || next == "0" {
            break;
        }
        cur = Some(next);
    }
    steps.reverse();
    steps.truncate(1);
    steps
}

fn sort_views(items: &mut [PeerView]) {
    items.sort_by(|a, b| {
        let a_local = a.cost == "Local";
        let b_local = b.cost == "Local";
        if a_local != b_local {
            return if a_local {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        let a_ip = if a.ipv4.is_empty() {
            "255.255.255.255"
        } else {
            a.ipv4.as_str()
        };
        let b_ip = if b.ipv4.is_empty() {
            "255.255.255.255"
        } else {
            b.ipv4.as_str()
        };
        a_ip.cmp(b_ip)
    });
}

/// 自节点 Local 视图：兼容 CLI `node_info.ipv4_addr`（字符串或 inet 对象）与 FFI `virtual_ipv4`。
pub fn local_node_view(node: &Value) -> PeerView {
    let (cidr, ipv4) = if let Some(s) = node.get("ipv4_addr").and_then(|v| v.as_str()) {
        let ip = s.split('/').next().unwrap_or("").to_string();
        (s.to_string(), ip)
    } else {
        let inet = if node["virtual_ipv4"].is_object() {
            &node["virtual_ipv4"]
        } else {
            &node["ipv4_addr"]
        };
        let ip = addr_to_ipv4(inet.get("address").unwrap_or(&Value::Null));
        (inet_cidr(&ip, inet), ip)
    };
    PeerView {
        cidr,
        ipv4,
        hostname: str_or_empty(&node["hostname"]),
        cost: "Local".to_string(),
        lat_ms: "-".to_string(),
        loss_rate: "-".to_string(),
        rx_bytes: "-".to_string(),
        tx_bytes: "-".to_string(),
        tunnel_proto: "-".to_string(),
        nat_type: format_nat_type(&node["stun_info"]["udp_nat_type"]),
        id: node.get("peer_id").map(value_to_string).unwrap_or_default(),
        version: node.get("version").map(str_or_empty).unwrap_or_default(),
        relay_path: Vec::new(),
        proxy_cidrs: strings_of(&node["proxy_cidrs"]),
        proxy_info: Vec::new(),
        peer_uri: None,
    }
}

fn collect_pairs_views(
    pairs: Vec<(Value, Value)>,
    opts: &PeerQuery,
    mut local: Option<PeerView>,
) -> Vec<PeerView> {
    // 对齐 Python peer_route_map：key 为 pid，重复覆盖值但保持首次插入位置。
    let mut order: Vec<String> = Vec::new();
    let mut map: BTreeMap<String, (Value, Value)> = BTreeMap::new();
    for (route, peer) in pairs {
        if !route.is_object() {
            continue;
        }
        if let Some(pid) = pid_key(&route, &peer) {
            if !map.contains_key(&pid) {
                order.push(pid.clone());
            }
            map.insert(pid, (route, peer));
        }
    }

    // 借用视图用于 relay 回溯。
    let mut by_pid: BTreeMap<String, (&Value, &Value)> = BTreeMap::new();
    for (pid, (r, p)) in &map {
        by_pid.insert(pid.clone(), (r, p));
    }

    let mut items: Vec<PeerView> = Vec::new();
    if let Some(l) = local.take() {
        items.push(l);
    }
    for pid in &order {
        let Some((route, peer)) = map.get(pid) else {
            continue;
        };
        let cost = route.get("cost").and_then(|v| v.as_i64()).unwrap_or(0);
        let relay = if opts.relay_path && cost > 1 {
            build_relay_path(pid, cost, &by_pid)
        } else {
            Vec::new()
        };
        items.push(pair_to_view(route, peer, truthy(peer), relay));
    }
    sort_views(&mut items);
    items
}

/// FFI `collect_network_infos` 单实例 `NetworkInstanceInfo` JSON → `Vec<PeerView>`（对齐 `ffi_adapter.get_peers`）。
pub fn peers_from_collect_info(instance_info: &Value, opts: &PeerQuery) -> Vec<PeerView> {
    let local = if instance_info
        .get("my_node_info")
        .map(truthy)
        .unwrap_or(false)
    {
        Some(local_node_view(&instance_info["my_node_info"]))
    } else {
        None
    };
    let pairs = instance_info
        .get("peer_route_pairs")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .map(|pair| (pair["route"].clone(), pair["peer"].clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    collect_pairs_views(pairs, opts, local)
}

/// CLI `easytier-cli -v --rpc-portal <portal> route list` JSON → `Vec<PeerView>`（对齐 `_get_peers_by_route`）。
pub fn peers_from_route_list(json_str: &str, opts: &PeerQuery) -> Vec<PeerView> {
    let v: Value = serde_json::from_str(json_str).unwrap_or_default();
    let local = if v.get("node_info").map(truthy).unwrap_or(false) {
        Some(local_node_view(&v["node_info"]))
    } else {
        None
    };
    let pairs = v
        .get("peer_routes")
        .and_then(|p| p.as_array())
        .map(|arr| {
            arr.iter()
                .map(|pr| (pr["route"].clone(), pr["peer"].clone()))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    collect_pairs_views(pairs, opts, local)
}

/// CLI `easytier-cli -o json ... peer` JSON 数组 → `Vec<PeerView>`。
pub fn peers_from_peer_list(json_str: &str) -> Vec<PeerView> {
    let v: Value = serde_json::from_str(json_str).unwrap_or_default();
    let mut views = Vec::new();
    if let Some(arr) = v.as_array() {
        for item in arr {
            let route = &item["route"];
            let peer = &item["peer"];
            if route.is_object() {
                views.push(pair_to_view(route, peer, truthy(peer), Vec::new()));
            }
        }
    }
    sort_views(&mut views);
    views
}

/// 保留原解析入口：仅映射 `peer_routes`（不含自节点），供仅需要非 Local 节点的调用方使用。
pub fn parse_route_list(json_str: &str) -> Vec<PeerView> {
    let v: Value = serde_json::from_str(json_str).unwrap_or_default();
    let mut views = Vec::new();
    if let Some(prs) = v.get("peer_routes").and_then(|p| p.as_array()) {
        for pr in prs {
            let route = &pr["route"];
            let peer = &pr["peer"];
            if route.is_object() {
                views.push(pair_to_view(route, peer, truthy(peer), Vec::new()));
            }
        }
    }
    views
}

/// `easytier-cli -o json --rpc-portal <portal> proxy` 输出 → `dst_ip -> {transport_type...}`。
pub fn group_proxy_map(proxy_json: &str) -> BTreeMap<String, BTreeSet<String>> {
    let mut grouped: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let Ok(Value::Array(items)) = serde_json::from_str::<Value>(proxy_json) else {
        return grouped;
    };
    for item in items {
        let Some(obj) = item.as_object() else {
            continue;
        };
        let dst_raw = obj.get("dst").and_then(|v| v.as_str()).unwrap_or("");
        let dst_ip = dst_raw.split(':').next().unwrap_or("");
        let mut types: Vec<String> = Vec::new();
        match obj.get("transport_type") {
            Some(Value::String(s)) if !s.is_empty() => types.push(s.clone()),
            Some(Value::Array(arr)) => {
                for t in arr
                    .iter()
                    .filter_map(|v| v.as_str())
                    .filter(|s| !s.is_empty())
                {
                    types.push(t.to_string());
                }
            }
            _ => {}
        }
        if !dst_ip.is_empty() && !types.is_empty() {
            grouped.entry(dst_ip.to_string()).or_default().extend(types);
        }
    }
    grouped
}

fn ip_in_cidr(ip_str: &str, cidr: &str) -> bool {
    let (ip_part, prefix_part) = match cidr.split_once('/') {
        Some((a, b)) => (a, b.parse::<u32>().ok()),
        None => (cidr, None),
    };
    let Ok(ip) = ip_str.parse::<IpAddr>() else {
        return false;
    };
    let Ok(net_ip) = ip_part.parse::<IpAddr>() else {
        return false;
    };
    match (ip, net_ip) {
        (IpAddr::V4(a), IpAddr::V4(b)) => {
            let prefix = prefix_part.unwrap_or(32).min(32);
            let mask = if prefix == 0 {
                0
            } else {
                u32::MAX << (32 - prefix)
            };
            (u32::from(a) & mask) == (u32::from(b) & mask)
        }
        (IpAddr::V6(a), IpAddr::V6(b)) => {
            let prefix = prefix_part.unwrap_or(128).min(128);
            let mask = if prefix == 0 {
                0
            } else {
                u128::MAX << (128 - prefix)
            };
            (u128::from(a) & mask) == (u128::from(b) & mask)
        }
        _ => false,
    }
}

/// 对齐 Python `_match_proxy_for_node`。
pub fn match_proxy_for_node(
    proxy_map: &BTreeMap<String, BTreeSet<String>>,
    node_ipv4: &str,
    proxy_cidrs: &[String],
) -> Vec<ProxyInfo> {
    let mut matched_ips: BTreeSet<String> = BTreeSet::new();
    if !node_ipv4.is_empty() && proxy_map.contains_key(node_ipv4) {
        matched_ips.insert(node_ipv4.to_string());
    }
    if !proxy_cidrs.is_empty() {
        for dst_ip in proxy_map.keys() {
            for cidr in proxy_cidrs {
                if ip_in_cidr(dst_ip, cidr) {
                    matched_ips.insert(dst_ip.clone());
                    break;
                }
            }
        }
    }
    matched_ips
        .into_iter()
        .filter_map(|ip| {
            let types = proxy_map.get(&ip)?;
            Some(ProxyInfo {
                proxy_ip: ip,
                transport_type: types.iter().cloned().collect(),
            })
        })
        .collect()
}

/// 对齐 `_get_peers_by_route` 的 `proxy_info` 与 `proxy_cidrs` 回填逻辑（含未匹配代理 IP 前插到 `proxy_cidrs`）。
pub fn apply_proxy_map(items: &mut [PeerView], proxy_map: &BTreeMap<String, BTreeSet<String>>) {
    for item in items.iter_mut() {
        let mut cidrs = item.proxy_cidrs.clone();
        item.proxy_info = match_proxy_for_node(proxy_map, &item.ipv4, &cidrs);
        for p in &item.proxy_info {
            let matched = cidrs.iter().any(|c| ip_in_cidr(&p.proxy_ip, c));
            if !matched {
                cidrs.insert(0, p.proxy_ip.clone());
            }
        }
        item.proxy_cidrs = cidrs;
    }
}
