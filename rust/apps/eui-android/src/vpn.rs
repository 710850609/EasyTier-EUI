//! Android FFI 聚合纯逻辑（对齐 `backend/et_adapters/ffi_adapter.py`）：
//! 解析运行配置、汇总虚拟地址/路由/DNS/流量/MTU、检测网段冲突与构造通知文案。
//!
//! 本模块不触碰 JNI/线程/全局状态，便于在桌面环境单测。

use std::collections::BTreeMap;

use eui_et::mapping;
use serde_json::{json, Value};

pub const DEFAULT_VIRTUAL_IPV6: &str = "fd00::1/128";
pub const MAGIC_DNS_IP: &str = "100.100.100.101";
pub const DEFAULT_ANDROID_MTU: u64 = 1300;
pub const DEFAULT_AGGREGATE_MTU: u64 = 1400;

/// 单实例配置中与 VPN 聚合相关的元数据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceMeta {
    pub accept_dns: bool,
    pub manual_routes: Vec<String>,
    pub mtu: u64,
    pub no_tun: bool,
}

impl Default for InstanceMeta {
    fn default() -> Self {
        Self {
            accept_dns: false,
            manual_routes: Vec::new(),
            mtu: DEFAULT_ANDROID_MTU,
            no_tun: false,
        }
    }
}

impl InstanceMeta {
    pub fn from_toml(toml: &str) -> Self {
        let mut meta = Self::default();
        let Ok(doc) = toml.parse::<toml_edit::DocumentMut>() else {
            return meta;
        };
        if let Some(flags) = doc.get("flags").and_then(|item| item.as_table()) {
            meta.accept_dns = flags
                .get("accept_dns")
                .and_then(|item| item.as_bool())
                .unwrap_or(false);
            meta.no_tun = flags
                .get("no_tun")
                .and_then(|item| item.as_bool())
                .unwrap_or(false);
            if let Some(mtu) = flags.get("mtu").and_then(|item| item.as_integer()) {
                if mtu > 0 {
                    meta.mtu = mtu as u64;
                }
            }
        }
        if let Some(routes) = doc.get("routes").and_then(|item| item.as_array()) {
            for route in routes.iter() {
                if let Some(s) = route.as_str() {
                    meta.manual_routes.push(s.to_string());
                }
            }
        }
        meta
    }
}

/// 根级 `hostname` 是否为空/缺失（Android FFI 启动前需用设备名覆盖）。
pub fn needs_device_name(raw_toml: &str) -> bool {
    let Ok(doc) = raw_toml.parse::<toml_edit::DocumentMut>() else {
        return false;
    };
    doc.get("hostname")
        .and_then(|item| item.as_str())
        .map(|s| s.is_empty())
        .unwrap_or(true)
}

/// 对齐 Python `ffi_adapter.start_network` 的 Android TOML 覆盖：
/// `hostname` 为空时写入 Kotlin `EasyTierManager.getDeviceName()`，其余字段/注释保留。
pub fn android_toml_overrides(raw_toml: &str, device_name: Option<&str>) -> String {
    let Ok(mut doc) = raw_toml.parse::<toml_edit::DocumentMut>() else {
        return raw_toml.to_string();
    };
    let mut changed = false;
    if needs_device_name(raw_toml) {
        if let Some(name) = device_name.filter(|s| !s.trim().is_empty()) {
            doc["hostname"] = toml_edit::value(name);
            changed = true;
        }
    }
    if changed {
        doc.to_string()
    } else {
        raw_toml.to_string()
    }
}

/// 由 FFI `collect_network_infos` 原始 JSON + 配置元数据解析出的单实例路由信息。
#[derive(Debug, Clone, PartialEq)]
pub struct RouteInfo {
    pub virtual_ipv4: String,
    pub virtual_ipv6: String,
    pub dns_servers: Vec<String>,
    pub routes: Vec<String>,
    pub total_upload_bytes: f64,
    pub total_download_bytes: f64,
    pub total_upload: String,
    pub total_download: String,
    pub mtu: u64,
}

fn scalar_len(v: &Value) -> Option<u64> {
    match v {
        Value::Number(n) => n
            .as_u64()
            .or_else(|| n.as_f64().filter(|f| *f >= 0.0).map(|f| f.trunc() as u64)),
        Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    }
}

fn strip_toml(name: &str) -> String {
    name.replace(".toml", "")
}

fn stat_value(stats: &Value, key: &str) -> f64 {
    stats
        .get(key)
        .and_then(mapping::value_as_f64)
        .unwrap_or(0.0)
}

/// 对单个实例的原始信息生成路由摘要（对齐 `_get_route_info_dict`）。
pub fn route_info_for(meta: &InstanceMeta, info: &Value) -> RouteInfo {
    let mut out = RouteInfo {
        virtual_ipv4: String::new(),
        virtual_ipv6: DEFAULT_VIRTUAL_IPV6.to_string(),
        dns_servers: Vec::new(),
        routes: Vec::new(),
        total_upload_bytes: 0.0,
        total_download_bytes: 0.0,
        total_upload: String::new(),
        total_download: String::new(),
        mtu: meta.mtu,
    };
    if info.is_null() {
        out.total_upload = mapping::humanize_bytes(0.0, true);
        out.total_download = mapping::humanize_bytes(0.0, true);
        return out;
    }
    let my_node = &info["my_node_info"];
    let virtual_ipv4 = &my_node["virtual_ipv4"];
    let addr = virtual_ipv4
        .get("address")
        .map(mapping::addr_to_ipv4)
        .or_else(|| Some(mapping::addr_to_ipv4(&virtual_ipv4["address"])))
        .unwrap_or_default();
    let network_len = scalar_len(&virtual_ipv4["network_length"])
        .filter(|n| *n != 0)
        .unwrap_or(24);
    if !addr.is_empty() {
        out.virtual_ipv4 = format!("{addr}/{network_len}");
    }

    if let Some(routes) = info.get("routes").and_then(|v| v.as_array()) {
        for route in routes {
            if let Some(cidrs) = route.get("proxy_cidrs").and_then(|v| v.as_array()) {
                for cidr in cidrs {
                    if let Some(s) = cidr.as_str() {
                        if s.contains('/') {
                            out.routes.push(s.to_string());
                        } else {
                            out.routes.push(format!("{s}/32"));
                        }
                    }
                }
            }
        }
    }
    for r in &meta.manual_routes {
        if !out.routes.contains(r) {
            out.routes.push(r.clone());
        }
    }
    if meta.accept_dns {
        out.dns_servers.push(MAGIC_DNS_IP.to_string());
        out.routes.push(format!("{MAGIC_DNS_IP}/32"));
    }

    let mut total_download = 0.0f64;
    let mut total_upload = 0.0f64;
    if let Some(peers) = info.get("peers").and_then(|v| v.as_array()) {
        for peer in peers {
            if let Some(conns) = peer.get("conns").and_then(|v| v.as_array()) {
                for conn in conns {
                    let stats = &conn["stats"];
                    if stats.is_null() {
                        continue;
                    }
                    total_download += stat_value(stats, "rx_bytes");
                    total_upload += stat_value(stats, "tx_bytes");
                }
            }
        }
    }
    out.total_upload_bytes = total_upload;
    out.total_download_bytes = total_download;
    out.total_upload = mapping::humanize_bytes(total_upload, true);
    out.total_download = mapping::humanize_bytes(total_download, true);
    out
}

/// 多实例聚合后的 VPN 参数（对齐 `_aggregate_vpn_info`）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AggregatedVpn {
    pub ipv4_list: Vec<String>,
    pub ipv6_list: Vec<String>,
    pub routes: Vec<String>,
    pub dns_servers: Vec<String>,
    pub total_upload: String,
    pub total_download: String,
    pub total_upload_bytes: f64,
    pub total_download_bytes: f64,
    pub mtu: u64,
    pub conflicts: Vec<(String, String)>,
}

pub fn aggregate_vpn_info(
    instances: &[String],
    metas: &BTreeMap<String, InstanceMeta>,
    raw: &BTreeMap<String, Value>,
) -> AggregatedVpn {
    let mut agg = AggregatedVpn {
        mtu: DEFAULT_AGGREGATE_MTU,
        ..Default::default()
    };
    let mut mtus: Vec<u64> = Vec::new();
    for name in instances {
        let meta = metas.get(name).cloned().unwrap_or_default();
        let info = raw.get(name).cloned().unwrap_or(Value::Null);
        let route = route_info_for(&meta, &info);
        agg.total_upload_bytes += route.total_upload_bytes;
        agg.total_download_bytes += route.total_download_bytes;
        if !route.virtual_ipv4.is_empty() && !agg.ipv4_list.contains(&route.virtual_ipv4) {
            agg.ipv4_list.push(route.virtual_ipv4.clone());
        }
        if !route.virtual_ipv6.is_empty() && !agg.ipv6_list.contains(&route.virtual_ipv6) {
            agg.ipv6_list.push(route.virtual_ipv6.clone());
        }
        for r in route.routes {
            if !agg.routes.contains(&r) {
                agg.routes.push(r);
            }
        }
        for d in route.dns_servers {
            if !agg.dns_servers.contains(&d) {
                agg.dns_servers.push(d);
            }
        }
        if route.mtu > 0 {
            mtus.push(route.mtu);
        }
    }
    if let Some(min) = mtus.into_iter().min() {
        agg.mtu = min;
    }
    agg.total_upload = mapping::humanize_bytes(agg.total_upload_bytes, true);
    agg.total_download = mapping::humanize_bytes(agg.total_download_bytes, true);
    agg.conflicts = detect_subnet_conflicts(&agg.ipv4_list, &agg.routes);
    agg
}

fn parse_ipv4_octets(s: &str) -> Option<u32> {
    let mut parts = s.split('.');
    let mut v: u32 = 0;
    for _ in 0..4 {
        let part = parts.next()?;
        let n: u8 = part.parse().ok()?;
        v = (v << 8) | n as u32;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(v)
}

fn parse_ipv4_cidr(cidr: &str) -> Option<(u32, u32, u8)> {
    let (ip, prefix) = cidr.split_once('/')?;
    if ip.contains(':') {
        return None;
    }
    let addr = parse_ipv4_octets(ip.trim())?;
    let prefix: u8 = prefix.trim().parse().ok()?;
    if prefix > 32 {
        return None;
    }
    let mask = if prefix == 0 {
        0u32
    } else {
        !0u32 << (32 - prefix)
    };
    Some((addr & mask, mask, prefix))
}

/// 轻量网段重叠检测（对齐 `_detect_subnet_conflicts`，仅 IPv4）：
/// 跳过全流量兜底路由（前缀长度 0）与魔法 DNS 路由之间的重叠。
pub fn detect_subnet_conflicts(ipv4_list: &[String], routes: &[String]) -> Vec<(String, String)> {
    let magic = parse_ipv4_cidr(&format!("{MAGIC_DNS_IP}/32")).map(|(n, m, _)| (n, m));
    let mut parsed: Vec<(String, u32, u32, bool)> = Vec::new();
    for cidr in ipv4_list.iter().chain(routes.iter()) {
        let Some((net, mask, prefix)) = parse_ipv4_cidr(cidr) else {
            continue;
        };
        if prefix == 0 {
            continue;
        }
        let is_magic = magic
            .map(|(mn, mm)| net == mn && mask == mm)
            .unwrap_or(false);
        parsed.push((cidr.clone(), net, mask, is_magic));
    }
    let mut conflicts = Vec::new();
    for i in 0..parsed.len() {
        for j in (i + 1)..parsed.len() {
            let (a, an, am, a_magic) = &parsed[i];
            let (b, bn, bm, b_magic) = &parsed[j];
            if (an & bm) != (bn & bm) && (bn & am) != (an & am) {
                continue;
            }
            if *a_magic && *b_magic {
                continue;
            }
            conflicts.push((a.clone(), b.clone()));
        }
    }
    conflicts
}

pub fn format_uptime(seconds: u64, is_chinese: bool) -> String {
    let days = seconds / 86400;
    let hours = (seconds % 86400) / 3600;
    let minutes = (seconds % 3600) / 60;
    if is_chinese {
        let mut out = String::new();
        if days > 0 {
            out.push_str(&format!("{days}天"));
        }
        if hours > 0 {
            out.push_str(&format!("{hours}小时"));
        }
        out.push_str(&format!("{minutes}分钟"));
        out
    } else {
        let mut out = String::new();
        if days > 0 {
            out.push_str(&format!("{days}d "));
        }
        if hours > 0 {
            out.push_str(&format!("{hours}h "));
        }
        out.push_str(&format!("{minutes}m"));
        out
    }
}

pub fn build_aggregate_notification(
    instances: &[String],
    agg: &AggregatedVpn,
    uptime_seconds: Option<u64>,
    is_chinese: bool,
) -> (String, String) {
    let count = instances.len();
    let title = if count == 1 {
        let name = strip_toml(&instances[0]);
        if is_chinese {
            format!("易组网 - {name} 运行中")
        } else {
            format!("EasyTier-EUI - {name} Running")
        }
    } else if is_chinese {
        format!("易组网 - {count} 个网络运行中")
    } else {
        format!("EasyTier-EUI - {count} networks running")
    };
    let mut parts: Vec<String> = vec![if is_chinese {
        "运行中".to_string()
    } else {
        "Running".to_string()
    }];
    if !agg.total_upload.is_empty() {
        parts.push(format!("↑{}", agg.total_upload));
    }
    if !agg.total_download.is_empty() {
        parts.push(format!("↓{}", agg.total_download));
    }
    if let Some(seconds) = uptime_seconds {
        parts.push("🕓".to_string());
        parts.push(format_uptime(seconds, is_chinese));
    }
    (title, parts.join("  "))
}

pub fn build_single_notification(
    instance_name: &str,
    info: &RouteInfo,
    uptime_seconds: Option<u64>,
    is_chinese: bool,
) -> (String, String) {
    let name = strip_toml(instance_name);
    let title = if is_chinese {
        format!("易组网 - {name} 运行中")
    } else {
        format!("EasyTier-EUI - {name} Running")
    };
    if info.virtual_ipv4.is_empty() {
        let text = if is_chinese {
            "连接中...".to_string()
        } else {
            "Connecting...".to_string()
        };
        return (title, text);
    }
    let mut parts: Vec<String> = vec![if is_chinese {
        "运行中".to_string()
    } else {
        "Running".to_string()
    }];
    if !info.total_upload.is_empty() {
        parts.push(format!("↑{}", info.total_upload));
    }
    if !info.total_download.is_empty() {
        parts.push(format!("↓{}", info.total_download));
    }
    parts.push("🕓".to_string());
    parts.push(format_uptime(uptime_seconds.unwrap_or(0), is_chinese));
    (title, parts.join("  "))
}

/// 构造跨 JNI 传给 Kotlin `EasyTierManager.startVpn` 的 JSON 参数。
pub fn vpn_payload_json(
    agg: &AggregatedVpn,
    title: &str,
    text: &str,
    instance_names: &[String],
) -> String {
    json!({
        "ipv4s": agg.ipv4_list,
        "ipv6s": agg.ipv6_list,
        "proxyCidrs": agg.routes,
        "dnsServers": agg.dns_servers,
        "notificationTitle": title,
        "notificationText": text,
        "mtu": agg.mtu,
        "instanceNames": instance_names,
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn raw_info(ip_last: u32, rx: Value, tx: Value, proxy_cidr: &str) -> Value {
        let addr = (10u32 << 24) | (99u32 << 16) | ip_last;
        json!({
            "my_node_info": {
                "virtual_ipv4": {
                    "address": { "addr": addr },
                    "network_length": 24
                }
            },
            "routes": [
                { "proxy_cidrs": [proxy_cidr] }
            ],
            "peers": [
                {
                    "conns": [
                        { "stats": { "rx_bytes": rx, "tx_bytes": tx } }
                    ]
                }
            ]
        })
    }

    #[test]
    fn android_toml_overrides_injects_device_name_only_when_hostname_empty() {
        assert!(needs_device_name("instance_name = \"a\"\n"));
        assert!(needs_device_name(
            "instance_name = \"a\"\nhostname = \"\"\n"
        ));
        assert!(!needs_device_name(
            "instance_name = \"a\"\nhostname = \"MyPC\"\n"
        ));

        let out = android_toml_overrides(
            "instance_name = \"a\"\n# keep comment\nhostname = \"\"\n",
            Some("Pixel 9"),
        );
        assert!(out.contains("hostname = \"Pixel 9\""), "{out}");
        assert!(out.contains("# keep comment"), "{out}");

        let explicit = "instance_name = \"a\"\nhostname = \"MyPC\"\n";
        assert_eq!(android_toml_overrides(explicit, Some("Pixel 9")), explicit);

        let unchanged = "instance_name = \"a\"\n";
        assert_eq!(android_toml_overrides(unchanged, None), unchanged);
    }

    #[test]
    fn parse_instance_meta_defaults_and_overrides() {
        let meta = InstanceMeta::from_toml("instance_name = \"a\"\n");
        assert!(!meta.accept_dns);
        assert!(!meta.no_tun);
        assert!(meta.manual_routes.is_empty());
        assert_eq!(meta.mtu, 1300);

        let meta = InstanceMeta::from_toml(
            "instance_name = \"b\"\n\
             routes = [\"10.1.0.0/16\", \"192.168.0.0/24\"]\n\
             [flags]\naccept_dns = true\nno_tun = true\nmtu = 1280\n",
        );
        assert!(meta.accept_dns);
        assert!(meta.no_tun);
        assert_eq!(meta.manual_routes, vec!["10.1.0.0/16", "192.168.0.0/24"]);
        assert_eq!(meta.mtu, 1280);
    }

    #[test]
    fn route_info_parses_pbjson_string_stats_and_magic_dns() {
        let meta = InstanceMeta {
            accept_dns: true,
            manual_routes: vec!["10.1.0.0/16".into()],
            mtu: 1300,
            no_tun: false,
        };
        let info = raw_info(7, json!("1048576"), json!("2097152"), "192.168.10.0/24");
        let route = route_info_for(&meta, &info);
        assert_eq!(route.virtual_ipv4, "10.99.0.7/24");
        assert_eq!(route.virtual_ipv6, DEFAULT_VIRTUAL_IPV6);
        assert_eq!(
            route.routes,
            vec!["192.168.10.0/24", "10.1.0.0/16", "100.100.100.101/32"]
        );
        assert_eq!(route.dns_servers, vec!["100.100.100.101"]);
        assert_eq!(route.total_download_bytes, 1048576.0);
        assert_eq!(route.total_upload_bytes, 2097152.0);
        assert_eq!(route.total_download, "1.00 MB");
        assert_eq!(route.total_upload, "2.00 MB");
        assert_eq!(route.mtu, 1300);
    }

    #[test]
    fn route_info_without_cidr_slash_adds_32() {
        let meta = InstanceMeta::default();
        let info = raw_info(2, json!(0), json!(0), "10.50.0.1");
        let route = route_info_for(&meta, &info);
        assert_eq!(route.routes, vec!["10.50.0.1/32"]);
        assert_eq!(route.total_download, "0.00 B");
    }

    #[test]
    fn aggregate_multi_instance_dedupes_routes_and_picks_min_mtu() {
        let mut metas = BTreeMap::new();
        metas.insert(
            "a.toml".to_string(),
            InstanceMeta {
                accept_dns: true,
                manual_routes: vec!["10.1.0.0/16".into()],
                mtu: 1300,
                no_tun: false,
            },
        );
        metas.insert(
            "b.toml".to_string(),
            InstanceMeta {
                accept_dns: true,
                manual_routes: vec!["10.1.0.0/16".into()],
                mtu: 1280,
                no_tun: false,
            },
        );
        let mut raw = BTreeMap::new();
        raw.insert(
            "a.toml".to_string(),
            raw_info(1, json!("2048"), json!("4096"), "192.168.1.0/24"),
        );
        raw.insert(
            "b.toml".to_string(),
            raw_info(2, json!(1024), json!(1024), "192.168.1.0/24"),
        );
        let instances = vec!["a.toml".to_string(), "b.toml".to_string()];
        let agg = aggregate_vpn_info(&instances, &metas, &raw);
        assert_eq!(agg.ipv4_list, vec!["10.99.0.1/24", "10.99.0.2/24"]);
        assert_eq!(agg.ipv6_list, vec![DEFAULT_VIRTUAL_IPV6]);
        assert_eq!(
            agg.routes,
            vec!["192.168.1.0/24", "10.1.0.0/16", "100.100.100.101/32"]
        );
        assert_eq!(agg.dns_servers, vec!["100.100.100.101"]);
        assert_eq!(agg.mtu, 1280);
        assert_eq!(agg.total_download_bytes, 3072.0);
        assert_eq!(agg.total_upload_bytes, 5120.0);
        assert_eq!(agg.total_download, "3.00 KB");
        assert_eq!(agg.total_upload, "5.00 KB");
        // mock 两个实例使用同网段虚拟地址（10.99.0.0/24），应被识别为冲突。
        assert_eq!(
            agg.conflicts,
            vec![("10.99.0.1/24".to_string(), "10.99.0.2/24".to_string())]
        );
    }

    #[test]
    fn conflicts_skip_default_route_and_magic_dns_pair() {
        let conflicts = detect_subnet_conflicts(
            &["10.0.0.1/24".to_string(), "10.0.0.2/24".to_string()],
            &[
                "0.0.0.0/0".to_string(),
                "100.100.100.101/32".to_string(),
                "10.0.0.0/16".to_string(),
            ],
        );
        assert!(conflicts.contains(&("10.0.0.1/24".to_string(), "10.0.0.2/24".to_string())));
        assert!(conflicts.contains(&("10.0.0.1/24".to_string(), "10.0.0.0/16".to_string())));
        assert!(!conflicts
            .iter()
            .any(|(a, b)| a == "0.0.0.0/0" || b == "0.0.0.0/0"));
        assert!(!conflicts
            .iter()
            .any(|(a, b)| a == "100.100.100.101/32" && b == "100.100.100.101/32"));

        let conflicts = detect_subnet_conflicts(&[], &["100.100.100.101/32".to_string()]);
        assert!(conflicts.is_empty());
    }

    #[test]
    fn notifications_cover_chinese_english_connecting_and_uptime() {
        let agg = AggregatedVpn {
            total_upload: "1.00 MB".into(),
            total_download: "2.00 MB".into(),
            ipv4_list: vec!["10.99.0.1/24".into()],
            ..Default::default()
        };
        let inst = vec!["demo.toml".to_string()];
        let (title, text) = build_aggregate_notification(&inst, &agg, Some(3665), true);
        assert_eq!(title, "易组网 - demo 运行中");
        assert!(
            text.contains("运行中  ↑1.00 MB  ↓2.00 MB  🕓  1小时1分钟"),
            "text={text:?}"
        );

        let (title, text) = build_aggregate_notification(&inst, &agg, Some(90061), false);
        assert_eq!(title, "EasyTier-EUI - demo Running");
        assert!(
            text.contains("Running  ↑1.00 MB  ↓2.00 MB  🕓  1d 1h 1m"),
            "text={text:?}"
        );

        let inst2 = vec!["a.toml".to_string(), "b.toml".to_string()];
        let (title, _) = build_aggregate_notification(&inst2, &agg, None, true);
        assert_eq!(title, "易组网 - 2 个网络运行中");

        let empty_route = RouteInfo {
            virtual_ipv4: String::new(),
            virtual_ipv6: DEFAULT_VIRTUAL_IPV6.into(),
            dns_servers: vec![],
            routes: vec![],
            total_upload_bytes: 0.0,
            total_download_bytes: 0.0,
            total_upload: String::new(),
            total_download: String::new(),
            mtu: 1300,
        };
        let (title, text) = build_single_notification("x.toml", &empty_route, None, true);
        assert_eq!(title, "易组网 - x 运行中");
        assert_eq!(text, "连接中...");
        let (_, text) = build_single_notification("x.toml", &empty_route, None, false);
        assert_eq!(text, "Connecting...");

        let info = RouteInfo {
            virtual_ipv4: "10.99.0.1/24".into(),
            total_upload: "0.00 B".into(),
            total_download: "0.00 B".into(),
            ..empty_route
        };
        let (_, text) = build_single_notification("x.toml", &info, None, true);
        assert!(
            text.contains("运行中  ↑0.00 B  ↓0.00 B  🕓  0分钟"),
            "text={text:?}"
        );

        assert_eq!(format_uptime(0, true), "0分钟");
        assert_eq!(format_uptime(0, false), "0m");
        assert_eq!(format_uptime(90061, true), "1天1小时1分钟");
    }

    #[test]
    fn vpn_payload_json_matches_kotlin_fields() {
        let mut agg = AggregatedVpn {
            ipv4_list: vec!["10.99.0.1/24".into()],
            ipv6_list: vec![DEFAULT_VIRTUAL_IPV6.into()],
            routes: vec!["10.1.0.0/16".into()],
            dns_servers: vec!["100.100.100.101".into()],
            mtu: 1300,
            ..Default::default()
        };
        agg.conflicts = vec![("a".into(), "b".into())];
        let payload: Value =
            serde_json::from_str(&vpn_payload_json(&agg, "title", "text", &["a.toml".into()]))
                .unwrap();
        assert_eq!(payload["ipv4s"], json!(["10.99.0.1/24"]));
        assert_eq!(payload["proxyCidrs"], json!(["10.1.0.0/16"]));
        assert_eq!(payload["dnsServers"], json!(["100.100.100.101"]));
        assert_eq!(payload["mtu"], json!(1300));
        assert_eq!(payload["instanceNames"], json!(["a.toml"]));
        assert_eq!(payload["notificationTitle"], json!("title"));
    }
}
