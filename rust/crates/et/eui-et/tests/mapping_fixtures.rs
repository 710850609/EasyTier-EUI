//! M3 双样本映射验收：CLI `route list` / `peer` 与 FFI `collect_network_infos` 脱敏样本映射为同一 `PeerView`。

use eui_et::mapping::{
    self, group_proxy_map, peers_from_collect_info, peers_from_peer_list, peers_from_route_list,
};
use eui_et::models::{NetworkInstanceInfo, PeerQuery};
use std::collections::BTreeMap;

const ROUTE_LIST_CLI: &str = include_str!("fixtures/cli_route_list.json");
const COLLECT_FFI: &str = include_str!("fixtures/ffi_collect_network_infos.json");
const PEER_CLI: &str = include_str!("fixtures/cli_peer.json");
const PROXY_CLI: &str = include_str!("fixtures/cli_proxy.json");

#[test]
fn cli_route_list_and_ffi_collect_produce_identical_peer_views() {
    let opts = PeerQuery {
        relay_path: true,
        proxy_info: false,
    };
    let from_cli = peers_from_route_list(ROUTE_LIST_CLI, &opts);

    let collect_map: serde_json::Value = serde_json::from_str(COLLECT_FFI).unwrap();
    let inst_info = &collect_map["eui-main"];
    let from_ffi = peers_from_collect_info(inst_info, &opts);

    assert_eq!(
        from_cli, from_ffi,
        "CLI 与 FFI 必须映射出同一 PeerView 列表"
    );
    assert_eq!(from_cli.len(), 4);

    // 1. Local 自节点排第一
    let local = &from_cli[0];
    assert_eq!(local.cost, "Local");
    assert_eq!(local.ipv4, "10.10.0.1");
    assert_eq!(local.cidr, "10.10.0.1/24");
    assert_eq!(local.hostname, "eui-local-node");
    assert_eq!(local.nat_type, "FullCone");
    assert_eq!(local.id, "1001");
    assert_eq!(local.lat_ms, "-");

    // 2. p2p 直连节点（cost=1）：延迟取 peer 默认/最小延迟
    let alpha = &from_cli[1];
    assert_eq!(alpha.cost, "p2p");
    assert_eq!(alpha.ipv4, "10.10.0.2");
    assert_eq!(alpha.lat_ms, "12.34");
    assert_eq!(alpha.loss_rate, "2.0%");
    assert_eq!(alpha.rx_bytes, "4.00 KB");
    assert_eq!(alpha.tx_bytes, "8.00 KB");
    assert_eq!(alpha.tunnel_proto, "tcp");
    assert_eq!(alpha.nat_type, "Restricted");
    assert_eq!(alpha.peer_uri.as_deref(), Some("tcp://198.51.100.11:11010"));
    assert!(alpha.relay_path.is_empty());

    // 3. relay 节点（cost=2）：延迟取 path_latency_latency_first，relay_path 保留上游首跳
    let beta = &from_cli[2];
    assert_eq!(beta.cost, "relay(2)");
    assert_eq!(beta.lat_ms, "28.50");
    assert_eq!(beta.tunnel_proto, "udp");
    assert_eq!(beta.nat_type, "Symmetric");
    assert_eq!(beta.relay_path.len(), 1);
    assert_eq!(beta.relay_path[0].hostname, "eui-peer-alpha");
    assert_eq!(
        beta.relay_path[0].remote_addrs,
        vec!["tcp://198.51.100.11:11010".to_string()]
    );

    // 4. 仅路由无连接节点（peer=null, cost=3）：默认值对齐 Python
    let gamma = &from_cli[3];
    assert_eq!(gamma.cost, "relay(3)");
    assert_eq!(gamma.lat_ms, "-");
    assert_eq!(gamma.loss_rate, "0.0%");
    assert_eq!(gamma.rx_bytes, "0 B");
    assert_eq!(gamma.tx_bytes, "0 B");
    assert_eq!(gamma.tunnel_proto, "");
    assert_eq!(gamma.version, "2.6.5");
    assert_eq!(gamma.peer_uri, None);
}

#[test]
fn peer_cli_fixture_maps_non_local_rows_consistently() {
    let from_peer = peers_from_peer_list(PEER_CLI);
    let route_views = peers_from_route_list(
        ROUTE_LIST_CLI,
        &PeerQuery {
            relay_path: false,
            proxy_info: false,
        },
    );
    let non_local: Vec<_> = route_views
        .into_iter()
        .filter(|v| v.cost != "Local")
        .collect();
    assert_eq!(from_peer, non_local);
}

#[test]
fn ffi_fixture_deserializes_into_contract_models() {
    let collect: BTreeMap<String, NetworkInstanceInfo> = serde_json::from_str(COLLECT_FFI).unwrap();
    let info = &collect["eui-main"];
    assert_eq!(info.dev_name, "tun-eui0");
    assert!(info.running);
    assert_eq!(info.peer_route_pairs.len(), 3);
    assert_eq!(info.peer_route_pairs[2].peer, None);
}

#[test]
fn proxy_fixture_matching_and_cidr_backfill_match_python() {
    let opts = PeerQuery {
        relay_path: false,
        proxy_info: true,
    };
    let mut views = peers_from_route_list(ROUTE_LIST_CLI, &opts);
    mapping::apply_proxy_map(&mut views, &group_proxy_map(PROXY_CLI));

    // alpha：node_ipv4 直接命中 proxy_map，且 10.10.0.2 不在 172.16.8.0/24 内 → 前插到 proxy_cidrs[0]
    let alpha = views.iter().find(|v| v.ipv4 == "10.10.0.2").unwrap();
    assert_eq!(alpha.proxy_info.len(), 1);
    assert_eq!(alpha.proxy_info[0].proxy_ip, "10.10.0.2");
    assert_eq!(alpha.proxy_info[0].transport_type, vec!["tcp".to_string()]);
    assert_eq!(
        alpha.proxy_cidrs,
        vec!["10.10.0.2".to_string(), "172.16.8.0/24".to_string()]
    );

    // beta：proxy_cidrs 覆盖 10.20.30.50/51 → 命中 2 个代理 IP，proxy_cidrs 不变
    let beta = views.iter().find(|v| v.ipv4 == "10.10.0.3").unwrap();
    assert_eq!(beta.proxy_info.len(), 2);
    assert_eq!(beta.proxy_info[0].proxy_ip, "10.20.30.50");
    assert_eq!(
        beta.proxy_info[0].transport_type,
        vec!["tcp".to_string(), "udp".to_string()]
    );
    assert_eq!(beta.proxy_info[1].proxy_ip, "10.20.30.51");
    assert_eq!(beta.proxy_cidrs, vec!["10.20.30.0/24".to_string()]);

    // Local/gamma：无匹配代理
    assert!(views
        .iter()
        .filter(|v| v.ipv4 != "10.10.0.2" && v.ipv4 != "10.10.0.3")
        .all(|v| v.proxy_info.is_empty()));
}
