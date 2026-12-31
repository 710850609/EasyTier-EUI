//! 统一数据模型（对外快照 / 查询 / 结果）。

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// 统一节点快照行（对应 `_get_peers_by_route` / `_get_route_info_dict` 输出）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeerView {
    pub cidr: String,
    pub ipv4: String,
    pub hostname: String,
    pub cost: String,
    pub lat_ms: String,
    pub loss_rate: String,
    pub rx_bytes: String,
    pub tx_bytes: String,
    pub tunnel_proto: String,
    pub nat_type: String,
    pub id: String,
    pub version: String,
    pub relay_path: Vec<RelayHop>,
    pub proxy_cidrs: Vec<String>,
    pub proxy_info: Vec<ProxyInfo>,
    pub peer_uri: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelayHop {
    pub hostname: String,
    pub remote_addrs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProxyInfo {
    pub proxy_ip: String,
    pub transport_type: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerCheckResult {
    pub success: BTreeMap<String, PeerReach>,
    pub fail: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerReach {
    pub relay: bool,
    pub hostname: String,
    /// 冗余字段：与 success map 的 key 相同。
    pub uri: String,
    /// max(1, latency_us // 1000)
    pub latency: u64,
    /// uri 是否为 txt 动态地址。
    pub dynamic: bool,
}

// ── 契约 §2.4：ET 原始数据结构（与 Python `models.py` / `collect_network_infos` JSON 同构） ──

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NetworkInstanceInfo {
    #[serde(default)]
    pub dev_name: String,
    #[serde(default)]
    pub my_node_info: Option<NodeInfo>,
    #[serde(default)]
    pub events: Vec<String>,
    #[serde(default)]
    pub routes: Vec<Route>,
    #[serde(default)]
    pub peers: Vec<PeerInfo>,
    #[serde(default)]
    pub peer_route_pairs: Vec<PeerRoutePair>,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub error_msg: Option<String>,
    #[serde(default)]
    pub foreign_network_summary: Option<RouteForeignNetworkSummary>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct NodeInfo {
    #[serde(default)]
    pub virtual_ipv4: Option<Ipv4Inet>,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub peer_id: Option<serde_json::Value>,
    #[serde(default)]
    pub ips: Option<serde_json::Value>,
    #[serde(default)]
    pub stun_info: Option<StunInfo>,
    #[serde(default)]
    pub listeners: Vec<Url>,
    #[serde(default)]
    pub vpn_portal_cfg: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct StunInfo {
    #[serde(default)]
    pub udp_nat_type: i32,
    #[serde(default)]
    pub tcp_nat_type: i32,
    #[serde(default)]
    pub last_update_time: i64,
    #[serde(default)]
    pub public_ip: Vec<String>,
    #[serde(default)]
    pub min_port: i32,
    #[serde(default)]
    pub max_port: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Route {
    #[serde(default)]
    pub peer_id: i64,
    #[serde(default)]
    pub ipv4_addr: Option<Ipv4Inet>,
    #[serde(default)]
    pub next_hop_peer_id: i64,
    #[serde(default)]
    pub cost: i32,
    #[serde(default)]
    pub proxy_cidrs: Vec<String>,
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub stun_info: Option<StunInfo>,
    #[serde(default)]
    pub inst_id: String,
    #[serde(default)]
    pub version: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PeerInfo {
    #[serde(default)]
    pub peer_id: i64,
    #[serde(default)]
    pub conns: Vec<PeerConnInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PeerConnInfo {
    #[serde(default)]
    pub conn_id: String,
    #[serde(default)]
    pub my_peer_id: i64,
    #[serde(default)]
    pub is_client: bool,
    #[serde(default)]
    pub peer_id: i64,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub tunnel: Option<TunnelInfo>,
    #[serde(default)]
    pub stats: Option<PeerConnStats>,
    #[serde(default)]
    pub loss_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct TunnelInfo {
    #[serde(default)]
    pub tunnel_type: String,
    #[serde(default)]
    pub local_addr: Option<Url>,
    #[serde(default)]
    pub remote_addr: Option<Url>,
    #[serde(default)]
    pub resolved_remote_addr: Option<Url>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PeerConnStats {
    #[serde(default)]
    pub rx_bytes: i64,
    #[serde(default)]
    pub tx_bytes: i64,
    #[serde(default)]
    pub rx_packets: i64,
    #[serde(default)]
    pub tx_packets: i64,
    #[serde(default)]
    pub latency_us: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Url {
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Ipv4Inet {
    #[serde(default)]
    pub address: Option<Ipv4Addr>,
    #[serde(default)]
    pub network_length: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct Ipv4Addr {
    #[serde(default)]
    pub addr: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct PeerRoutePair {
    #[serde(default)]
    pub route: Option<Route>,
    #[serde(default)]
    pub peer: Option<PeerInfo>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RouteForeignNetworkSummary {
    #[serde(default)]
    pub hostname: String,
    #[serde(default)]
    pub virtual_ipv4: Option<Ipv4Inet>,
    #[serde(default)]
    pub cost: i32,
}

#[derive(Debug, Clone, Default)]
pub struct PeerQuery {
    pub relay_path: bool,
    pub proxy_info: bool,
}

#[derive(Debug, Clone, Default)]
pub struct LogQuery {
    pub lines: u32,
    pub offset: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogPage {
    pub lines: String,
    pub offset: u64,
    pub appending: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
    Off,
}

impl LogLevel {
    /// 解析日志级别字符串（兼容 `warning` / `disabled` 别名）；未知值返回 `None`。
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_lowercase().as_str() {
            "error" => Some(LogLevel::Error),
            "warn" | "warning" => Some(LogLevel::Warn),
            "info" => Some(LogLevel::Info),
            "debug" => Some(LogLevel::Debug),
            "trace" => Some(LogLevel::Trace),
            "off" | "disabled" => Some(LogLevel::Off),
            _ => None,
        }
    }

    /// 转为 `easytier-cli logger set` 接受的级别（off→disabled，warn→warning）。
    pub fn to_core_level(&self) -> &'static str {
        match self {
            LogLevel::Error => "error",
            LogLevel::Warn => "warning",
            LogLevel::Info => "info",
            LogLevel::Debug => "debug",
            LogLevel::Trace => "trace",
            LogLevel::Off => "disabled",
        }
    }
}
