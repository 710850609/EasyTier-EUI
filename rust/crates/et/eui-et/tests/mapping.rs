//! 映射 parity 测试：`route_to_view` 输出与 Python `et_util.py` 手算值一致。

use eui_et::mapping::{
    addr_to_ipv4, format_cost, format_nat_type, humanize_bytes, normalize_version, route_to_view,
};
use serde_json::json;

/// route + peer（CLI/FFI 同构）→ `PeerView`，期望值由 Python 代码逐字段手算。
#[test]
fn route_to_view_matches_python() {
    let route = json!({
        "ipv4_addr": { "address": { "addr": 167772161 }, "network_length": 24 },
        "cost": 1,
        "hostname": "node-b",
        "peer_id": 222,
        "version": "2.7.0",
        "stun_info": { "udp_nat_type": 3 },
        "proxy_cidrs": ["10.1.0.0/16"]
    });
    let peer = json!({
        "peer_id": 222,
        "conns": [{
            "conn_id": "c1",
            "tunnel": { "tunnel_type": "tcp", "remote_addr": { "url": "tcp://1.2.3.4:11010" } },
            "stats": { "latency_us": 5000, "rx_bytes": 1000, "tx_bytes": 2000 },
            "loss_rate": 0.01
        }]
    });

    let v = route_to_view(&route, &peer);

    assert_eq!(v.cidr, "10.0.0.1/24");
    assert_eq!(v.ipv4, "10.0.0.1");
    assert_eq!(v.hostname, "node-b");
    assert_eq!(v.cost, "p2p");
    assert_eq!(v.lat_ms, "5.00");
    assert_eq!(v.loss_rate, "1.0%");
    assert_eq!(v.rx_bytes, "1000.00 B");
    assert_eq!(v.tx_bytes, "1.95 KB"); // humanize_bytes(2000) = 2000/1024 → "1.95 KB"
    assert_eq!(v.tunnel_proto, "tcp");
    assert_eq!(v.nat_type, "FullCone");
    assert_eq!(v.id, "222");
    assert_eq!(v.version, "2.7.0");
    assert_eq!(v.proxy_cidrs, vec!["10.1.0.0/16".to_string()]);
    assert_eq!(v.peer_uri.as_deref(), Some("tcp://1.2.3.4:11010"));
}

#[test]
fn helpers_match_python() {
    // addr_to_ipv4: 167772161 = 10.0.0.1
    assert_eq!(addr_to_ipv4(&json!({"addr": 167772161})), "10.0.0.1");
    assert_eq!(addr_to_ipv4(&json!(0)), "");

    // format_cost
    assert_eq!(format_cost(0), "Local");
    assert_eq!(format_cost(1), "p2p");
    assert_eq!(format_cost(2), "relay(2)");

    // format_nat_type
    assert_eq!(format_nat_type(&json!(0)), "Unknown");
    assert_eq!(format_nat_type(&json!(3)), "FullCone");
    assert_eq!(format_nat_type(&json!(6)), "Symmetric");
    assert_eq!(format_nat_type(&json!(999)), "Unknown");

    // humanize_bytes
    assert_eq!(humanize_bytes(1000.0, false), "1000.00 B");
    assert_eq!(humanize_bytes(2048.0, false), "2.00 KB");

    // normalize_version
    assert_eq!(normalize_version("v2.7.1"), "2.7.1");
    assert_eq!(normalize_version("2.7.1-8428a89d"), "2.7.1");
    assert_eq!(normalize_version("Nightly"), "nightly");
}

#[test]
fn pbjson_uint64_string_stats_are_parsed() {
    // protobuf JSON（pbjson）将 uint64 序列化为字符串：rx_bytes/tx_bytes/latency_us。
    let route = json!({
        "ipv4_addr": { "address": { "addr": 167772162 }, "network_length": 24 },
        "cost": 1,
        "hostname": "peer-str",
        "peer_id": 223,
        "stun_info": { "udp_nat_type": 3 }
    });
    let peer = json!({
        "peer_id": 223,
        "conns": [{
            "conn_id": "c1",
            "stats": { "latency_us": "23500", "rx_bytes": "4096", "tx_bytes": "2048" }
        }]
    });
    let v = route_to_view(&route, &peer);
    assert_eq!(v.lat_ms, "23.50");
    assert_eq!(v.rx_bytes, "4.00 KB");
    assert_eq!(v.tx_bytes, "2.00 KB");
}
