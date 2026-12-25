//! Process 实现纯逻辑测试：peer 检测解析 + route list 解析（对齐 Python 手算值）。

use eui_et::mapping::parse_route_list;
use eui_et_process::check_peers::parse_peer_check;

#[test]
fn parse_peer_check_matches_python() {
    // `easytier-cli -v -p ... -o json peer` 输出（脱敏样本）
    let stdout = r#"[
        {
            "route": { "hostname": "PublicServer_node-b", "feature_flag": { "avoid_relay_data": true } },
            "peer": { "conns": [
                { "tunnel": { "remote_addr": { "url": "tcp://1.2.3.4:11010" } },
                  "stats": { "latency_us": 5000 } }
            ] }
        }
    ]"#;
    let uris = vec![
        "tcp://1.2.3.4:11010".to_string(),
        "tcp://5.6.7.8:22020".to_string(),
    ];

    let r = parse_peer_check(stdout, &uris).unwrap();

    assert_eq!(r.fail, vec!["tcp://5.6.7.8:22020"]);
    let hit = r.success.get("tcp://1.2.3.4:11010").unwrap();
    assert!(!hit.relay); // avoid_relay_data=true → relay=false
    assert_eq!(hit.hostname, "node-b"); // 去掉 PublicServer_ 前缀
    assert_eq!(hit.latency, 5); // 5000us // 1000
    assert!(!hit.dynamic);
}

#[test]
fn parse_route_list_matches_python() {
    let stdout = r#"{
        "node_info": { "ipv4_addr": "10.0.0.1/24", "hostname": "node-a" },
        "peer_routes": [
            {
                "route": {
                    "ipv4_addr": { "address": { "addr": 167772161 }, "network_length": 24 },
                    "cost": 1,
                    "hostname": "node-b",
                    "peer_id": 222,
                    "version": "2.7.0",
                    "stun_info": { "udp_nat_type": 3 },
                    "proxy_cidrs": []
                },
                "peer": {
                    "peer_id": 222,
                    "conns": [{
                        "conn_id": "c1",
                        "tunnel": { "tunnel_type": "tcp", "remote_addr": { "url": "tcp://1.2.3.4:11010" } },
                        "stats": { "latency_us": 5000, "rx_bytes": 1000, "tx_bytes": 2000 },
                        "loss_rate": 0.01
                    }]
                }
            }
        ]
    }"#;

    let views = parse_route_list(stdout);
    assert_eq!(views.len(), 1);
    let v = &views[0];
    assert_eq!(v.ipv4, "10.0.0.1");
    assert_eq!(v.cidr, "10.0.0.1/24");
    assert_eq!(v.hostname, "node-b");
    assert_eq!(v.cost, "p2p");
    assert_eq!(v.nat_type, "FullCone");
    assert_eq!(v.id, "222");
    assert_eq!(v.peer_uri.as_deref(), Some("tcp://1.2.3.4:11010"));
}
