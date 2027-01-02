//! OpenWrt / ImmortalWrt / iStoreOS 网络集成（netifd 接口、防火墙区域、WAN 放行、访问控制）。
//!
//! 仅 OpenWrt 运行时启用；所有 UCI 操作仅触碰 manifest 记录的 `eui_` section。
//! IP/路由由 EasyTier core 权威管理，netifd 接口只绑定 TUN 设备（`proto=none`）。
//! 不包含通断检测、ping 监控或自动重启逻辑。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use eui_config::Layout;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use toml_edit::{DocumentMut, Item, Table, Value as TomlValue};

use crate::service::InstanceService;

const CONFIG_VERSION: u32 = 1;

static RECONCILE_LOCK: Mutex<()> = Mutex::new(());

fn default_version() -> u32 {
    CONFIG_VERSION
}

fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccessControl {
    #[serde(default)]
    pub et_to_lan: bool,
    #[serde(default)]
    pub et_to_wan: bool,
    #[serde(default)]
    pub lan_to_et: bool,
    #[serde(default)]
    pub wan_to_et: bool,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, Value>,
}

impl AccessControl {
    pub fn from_value(value: &Value) -> Option<Self> {
        let obj = value.as_object()?;
        let mut out = Self::default();
        for key in ["et_to_lan", "et_to_wan", "lan_to_et", "wan_to_et"] {
            match obj.get(key) {
                Some(Value::Bool(v)) => match key {
                    "et_to_lan" => out.et_to_lan = *v,
                    "et_to_wan" => out.et_to_wan = *v,
                    "lan_to_et" => out.lan_to_et = *v,
                    "wan_to_et" => out.wan_to_et = *v,
                    _ => {}
                },
                None => {}
                Some(_) => return None,
            }
        }
        for (key, value) in obj {
            if !matches!(
                key.as_str(),
                "et_to_lan" | "et_to_wan" | "lan_to_et" | "wan_to_et"
            ) {
                out.unknown.insert(key.clone(), value.clone());
            }
        }
        Some(out)
    }

    pub fn to_json(&self) -> Value {
        json!({
            "et_to_lan": self.et_to_lan,
            "et_to_wan": self.et_to_wan,
            "lan_to_et": self.lan_to_et,
            "wan_to_et": self.wan_to_et,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProfileSettings {
    #[serde(default)]
    pub access: AccessControl,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ManagedProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub device: String,
    #[serde(default)]
    pub network_section: String,
    #[serde(default)]
    pub zone_section: String,
    #[serde(default)]
    pub zone_name: String,
    #[serde(default)]
    pub rules: Vec<String>,
    #[serde(default)]
    pub forwards: Vec<String>,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ManagedState {
    #[serde(default)]
    pub profiles: BTreeMap<String, ManagedProfile>,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IntegrationConfig {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub profiles: BTreeMap<String, ProfileSettings>,
    #[serde(default)]
    pub managed: ManagedState,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub last_warnings: Vec<String>,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, Value>,
}

impl Default for IntegrationConfig {
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            enabled: true,
            profiles: BTreeMap::new(),
            managed: ManagedState::default(),
            last_error: None,
            last_warnings: Vec::new(),
            unknown: BTreeMap::new(),
        }
    }
}

impl IntegrationConfig {
    pub fn load(path: &Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let bytes = std::fs::read(path).map_err(|e| format!("读取配置失败: {e}"))?;
        let mut cfg: Self =
            serde_json::from_slice(&bytes).map_err(|e| format!("解析配置失败: {e}"))?;
        if cfg.version == 0 {
            cfg.version = CONFIG_VERSION;
        }
        Ok(cfg)
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| format!("序列化配置失败: {e}"))?;
        eui_config::atomic::write_atomic(path, &bytes).map_err(|e| format!("写入配置失败: {e}"))
    }

    pub fn access_for(&self, profile: &str) -> AccessControl {
        self.profiles
            .get(profile)
            .map(|p| p.access.clone())
            .unwrap_or_default()
    }
}

pub fn config_path(layout: &Layout) -> PathBuf {
    layout.openwrt_integration_file()
}

pub fn is_supported() -> bool {
    eui_platform::env::is_openwrt()
}

/// UCI / 服务重载执行抽象，便于注入 fake 后端做单元测试。
pub trait OpenWrtBackend: Send + Sync {
    fn uci(&self, args: &[&str]) -> Result<String, String>;
    fn reload_network(&self) -> Result<(), String>;
    fn reload_firewall(&self) -> Result<(), String>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct SystemBackend;

fn run_command(program: &str, args: &[&str]) -> Result<String, String> {
    let output = eui_process::command::run_cmd(program, args)
        .map_err(|e| format!("执行 {program} 失败: {e}"))?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if !stderr.is_empty() { stderr } else { stdout };
        Err(format!(
            "{program} {} 失败: {}",
            args.join(" "),
            if detail.is_empty() {
                format!("exit={:?}", output.status.code())
            } else {
                detail
            }
        ))
    }
}

impl OpenWrtBackend for SystemBackend {
    fn uci(&self, args: &[&str]) -> Result<String, String> {
        run_command("uci", args)
    }

    fn reload_network(&self) -> Result<(), String> {
        run_command("/etc/init.d/network", &["reload"]).map(|_| ())
    }

    fn reload_firewall(&self) -> Result<(), String> {
        run_command("/etc/init.d/firewall", &["reload"]).map(|_| ())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReconcileOutcome {
    pub changed_network: bool,
    pub changed_firewall: bool,
    pub warnings: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct DevNamePlan {
    names: BTreeMap<String, String>,
    warnings: Vec<String>,
}

fn fnv1a64(text: &str) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

pub fn is_valid_dev_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 15
        && name != "."
        && name != ".."
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

fn unique_name(used: &BTreeSet<String>, base: &str, suffix_sep: &str, max_len: usize) -> String {
    if !used.contains(base) && base.len() <= max_len {
        return base.to_string();
    }
    for index in 2..100_000u32 {
        let suffix = format!("{suffix_sep}{index}");
        let keep = max_len.saturating_sub(suffix.len()).min(base.len());
        let candidate = format!("{}{}", &base[..keep], suffix);
        if !used.contains(&candidate) {
            return candidate;
        }
    }
    format!(
        "{}{}",
        &base[..base.len().min(max_len.saturating_sub(8))],
        fnv1a64(base)
    )
}

/// 纯函数：给定 (profile, no_tun, existing_dev_name) 分配唯一稳定设备名。
pub fn assign_dev_names(entries: &[(String, bool, Option<String>)]) -> DevNamePlan {
    let mut used: BTreeSet<String> = BTreeSet::new();
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut warnings: Vec<String> = Vec::new();
    let mut pending: Vec<String> = Vec::new();

    for (profile, no_tun, existing) in entries {
        if *no_tun {
            warnings.push(format!("{profile}: no_tun=true，跳过 OpenWrt 网络集成"));
            continue;
        }
        let trimmed = existing.as_deref().map(str::trim).unwrap_or("");
        if is_valid_dev_name(trimmed) && !used.contains(trimmed) {
            used.insert(trimmed.to_string());
            names.insert(profile.clone(), trimmed.to_string());
        } else {
            pending.push(profile.clone());
        }
    }

    for profile in pending {
        let base = format!("eu{:08x}", fnv1a64(&format!("dev:{profile}")) as u32);
        let device = unique_name(&used, &base, "", 15);
        used.insert(device.clone());
        names.insert(profile.clone(), device);
    }

    DevNamePlan { names, warnings }
}

fn list_profile_files(layout: &Layout) -> Vec<String> {
    let dir = layout.config_dir();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.to_lowercase().ends_with(".toml") {
            files.push(name);
        }
    }
    files.sort();
    files
}

fn parse_profile_doc(layout: &Layout, profile: &str) -> Result<DocumentMut, String> {
    let path = layout.et_config_file(profile);
    let raw =
        std::fs::read_to_string(&path).map_err(|e| format!("{profile}: 读取配置失败: {e}"))?;
    raw.parse::<DocumentMut>()
        .map_err(|e| format!("{profile}: 解析配置失败: {e}"))
}

fn flag_bool(doc: &DocumentMut, key: &str) -> bool {
    let Some(flags) = doc.get("flags") else {
        return false;
    };
    let value = match flags {
        Item::Table(table) => table.get(key).and_then(Item::as_value),
        Item::Value(TomlValue::InlineTable(table)) => table.get(key),
        _ => None,
    };
    value.and_then(TomlValue::as_bool).unwrap_or(false)
}

fn flag_string(doc: &DocumentMut, key: &str) -> Option<String> {
    let flags = doc.get("flags")?;
    let value = match flags {
        Item::Table(table) => table.get(key).and_then(Item::as_value),
        Item::Value(TomlValue::InlineTable(table)) => table.get(key),
        _ => None,
    };
    value.and_then(TomlValue::as_str).map(str::to_string)
}

fn set_flag_string(doc: &mut DocumentMut, key: &str, value: &str) {
    match doc.get_mut("flags") {
        Some(Item::Table(table)) => {
            table.insert(key, toml_edit::value(value));
        }
        Some(Item::Value(TomlValue::InlineTable(table))) => {
            table.insert(key, toml_edit::Value::from(value));
        }
        _ => {
            let mut table = Table::new();
            table.insert(key, toml_edit::value(value));
            doc.insert("flags", Item::Table(table));
        }
    }
}

fn prepare_dev_names_unlocked(layout: &Layout) -> DevNamePlan {
    let files = list_profile_files(layout);
    let mut docs: BTreeMap<String, DocumentMut> = BTreeMap::new();
    let mut entries = Vec::new();
    let mut warnings = Vec::new();
    for profile in &files {
        match parse_profile_doc(layout, profile) {
            Ok(doc) => {
                let no_tun = flag_bool(&doc, "no_tun");
                let existing = flag_string(&doc, "dev_name");
                entries.push((profile.clone(), no_tun, existing));
                docs.insert(profile.clone(), doc);
            }
            Err(err) => warnings.push(err),
        }
    }
    let mut plan = assign_dev_names(&entries);
    warnings.append(&mut plan.warnings);
    let names_snapshot = plan.names.clone();
    for (profile, device) in &names_snapshot {
        let Some(doc) = docs.get_mut(profile) else {
            continue;
        };
        let existing = flag_string(doc, "dev_name");
        if existing.as_deref().map(str::trim) == Some(device.as_str()) {
            continue;
        }
        set_flag_string(doc, "dev_name", device);
        let path = layout.et_config_file(profile);
        if let Err(err) = eui_config::atomic::write_atomic(&path, doc.to_string().as_bytes()) {
            warnings.push(format!("{profile}: 写入 dev_name 失败: {err}"));
            plan.names.remove(profile);
        } else {
            tracing::info!("OpenWrt 网络集成已分配设备名: profile={profile} dev_name={device}");
        }
    }
    plan.warnings = warnings;
    plan
}

/// 启动 profile 前确保其 dev_name 已写入配置。
pub fn prepare_for_profile_start(layout: &Layout, profile: &str) {
    if !is_supported() {
        return;
    }
    let path = config_path(layout);
    let _guard = RECONCILE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    match IntegrationConfig::load(&path) {
        Ok(cfg) if cfg.enabled => {
            let plan = prepare_dev_names_unlocked(layout);
            if let Some(warning) = plan
                .warnings
                .iter()
                .find(|item| item.starts_with(&format!("{profile}:")))
            {
                tracing::warn!("OpenWrt dev_name 准备: {warning}");
            }
        }
        Ok(_) => {}
        Err(err) => tracing::warn!("OpenWrt 网络集成配置异常: {err}"),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ProfileIdentity {
    id: String,
    zone_name: String,
}

fn assign_profile_identities(profiles: &[String]) -> BTreeMap<String, ProfileIdentity> {
    let mut used_ids = BTreeSet::new();
    let mut used_zones = BTreeSet::new();
    let mut out = BTreeMap::new();
    for profile in profiles {
        let hash = fnv1a64(&format!("id:{profile}")) as u32;
        let id_base = format!("eui_{hash:08x}");
        let id = unique_name(&used_ids, &id_base, "_", 64);
        used_ids.insert(id.clone());
        // fw3（OpenWrt 21.02 及更早的 fw3）限制 zone name 最长 11 字节；
        // UCI section 名可继续使用较长的 eui_<8hex>，而防火墙 zone name 使用
        // eui<8hex>（11 字节），同时兼容 fw3 与 fw4。
        let zone_base = format!("eui{hash:08x}");
        let zone_name = unique_name(&used_zones, &zone_base, "", 11);
        used_zones.insert(zone_name.clone());
        out.insert(profile.clone(), ProfileIdentity { id, zone_name });
    }
    out
}

fn safe_section(name: &str) -> bool {
    name.starts_with("eui_")
        && name.len() <= 96
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn safe_zone_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 11
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct RuleDesired {
    name: String,
    proto: &'static str,
    port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ForwardDesired {
    name: String,
    src: String,
    dest: String,
}

#[derive(Debug, Clone)]
struct DesiredProfile {
    profile: String,
    device: String,
    rules: Vec<RuleDesired>,
    forwards: Vec<ForwardDesired>,
    record: ManagedProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FirewallProto {
    Tcp,
    Udp,
}

impl FirewallProto {
    fn as_str(self) -> &'static str {
        match self {
            FirewallProto::Tcp => "tcp",
            FirewallProto::Udp => "udp",
        }
    }
}

/// 解析一个监听 URI，返回 (防火墙协议, 端口)；仅包含公网/通配绑定且受支持的协议。
pub fn parse_listener_for_firewall(uri: &str) -> Option<(FirewallProto, u16)> {
    let trimmed = uri.trim();
    let (scheme, rest) = trimmed.split_once("://")?;
    let proto = match scheme.to_ascii_lowercase().as_str() {
        "tcp" | "ws" | "wss" => FirewallProto::Tcp,
        "udp" | "wg" | "quic" => FirewallProto::Udp,
        _ => return None,
    };
    // 去掉 path/query/fragment 后取 authority。
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("").trim();
    if authority.is_empty() {
        return None;
    }
    let (host, port_text) = if let Some(rest) = authority.strip_prefix('[') {
        let (host, after) = rest.split_once(']')?;
        let port = after.strip_prefix(':')?;
        (host, port)
    } else if let Some((host, port)) = authority.rsplit_once(':') {
        (host, port)
    } else {
        return None;
    };
    let port: u16 = port_text.parse().ok()?;
    if port == 0 {
        return None;
    }
    let host = host.trim();
    if host.is_empty() || host == "*" {
        return Some((proto, port));
    }
    let Ok(ip) = host.parse::<std::net::IpAddr>() else {
        return None;
    };
    if ip.is_unspecified() {
        return Some((proto, port));
    }
    if ip.is_loopback() || is_private_or_link_local(&ip) {
        return None;
    }
    Some((proto, port))
}

fn is_private_or_link_local(ip: &std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => {
            v4.is_private() || v4.is_link_local() || v4.is_broadcast() || v4.is_multicast()
        }
        std::net::IpAddr::V6(v6) => {
            v6.is_unique_local()
                || v6.is_unicast_link_local()
                || v6.is_multicast()
                || v6.is_loopback()
        }
    }
}

fn profile_listeners(doc: &DocumentMut) -> Vec<String> {
    let Some(item) = doc.get("listeners") else {
        return Vec::new();
    };
    let Some(array) = item.as_array() else {
        return Vec::new();
    };
    array
        .iter()
        .filter_map(TomlValue::as_str)
        .map(str::to_string)
        .collect()
}

fn parse_firewall_zones(output: &str) -> BTreeSet<String> {
    let mut zone_sections: BTreeSet<String> = BTreeSet::new();
    let mut zones: BTreeSet<String> = BTreeSet::new();
    for line in output.lines() {
        let line = line.trim();
        let Some((left, right)) = line.split_once('=') else {
            continue;
        };
        let Some((_package, rest)) = left.split_once('.') else {
            continue;
        };
        match rest.rsplit_once('.') {
            None => {
                if right.trim().trim_matches('\'') == "zone" {
                    zone_sections.insert(rest.trim().to_string());
                }
            }
            Some((section, attr)) => {
                if attr == "name" && zone_sections.contains(section.trim()) {
                    let name = right.trim().trim_matches('\'').trim_matches('"');
                    if !name.is_empty() {
                        zones.insert(name.to_string());
                    }
                }
            }
        }
    }
    zones
}

fn uci_failure(args: &[&str], error: String) -> String {
    format!("uci {}: {error}", args.join(" "))
}

fn uci_delete(backend: &dyn OpenWrtBackend, package: &str, section: &str) -> Result<(), String> {
    if !safe_section(section) {
        return Ok(());
    }
    let target = format!("{package}.{section}");
    let args = ["delete", target.as_str()];
    match backend.uci(&args) {
        Ok(_) => Ok(()),
        // 清理必须幂等：老版本/新版本的 uci 对不存在的 section 都返回非零，
        // 且 stderr 为 "uci: Entry not found"（本地化差异用关键字匹配）。
        Err(err) => {
            let lower = err.to_ascii_lowercase();
            if lower.contains("not found") || lower.contains("no such") {
                Ok(())
            } else {
                Err(uci_failure(&args, err))
            }
        }
    }
}

fn uci_set(backend: &dyn OpenWrtBackend, key: &str, value: &str) -> Result<(), String> {
    let expr = format!("{key}={value}");
    let args = ["set", expr.as_str()];
    backend
        .uci(&args)
        .map(|_| ())
        .map_err(|e| uci_failure(&args, e))
}

fn uci_add_list(backend: &dyn OpenWrtBackend, key: &str, value: &str) -> Result<(), String> {
    let expr = format!("{key}={value}");
    let args = ["add_list", expr.as_str()];
    backend
        .uci(&args)
        .map(|_| ())
        .map_err(|e| uci_failure(&args, e))
}

fn uci_commit(backend: &dyn OpenWrtBackend, package: &str) -> Result<(), String> {
    let args = ["commit", package];
    backend
        .uci(&args)
        .map(|_| ())
        .map_err(|e| uci_failure(&args, e))
}

struct ApplyTracker {
    created_network: Vec<String>,
    created_firewall: Vec<String>,
}

fn write_network_section(
    backend: &dyn OpenWrtBackend,
    tracker: &mut ApplyTracker,
    section: &str,
    device: &str,
) -> Result<(), String> {
    if !safe_section(section) {
        return Err(format!("非法网络 section 名: {section}"));
    }
    tracker.created_network.push(section.to_string());
    uci_set(backend, &format!("network.{section}"), "interface")?;
    uci_set(backend, &format!("network.{section}.proto"), "none")?;
    uci_set(backend, &format!("network.{section}.device"), device)?;
    Ok(())
}

fn write_zone_section(
    backend: &dyn OpenWrtBackend,
    tracker: &mut ApplyTracker,
    section: &str,
    zone_name: &str,
    network_section: &str,
) -> Result<(), String> {
    if !safe_section(section) {
        return Err(format!("非法防火墙 zone section 名: {section}"));
    }
    if !safe_zone_name(zone_name) {
        return Err(format!("非法防火墙 zone 名: {zone_name}"));
    }
    tracker.created_firewall.push(section.to_string());
    uci_set(backend, &format!("firewall.{section}"), "zone")?;
    uci_set(backend, &format!("firewall.{section}.name"), zone_name)?;
    uci_add_list(
        backend,
        &format!("firewall.{section}.network"),
        network_section,
    )?;
    uci_set(backend, &format!("firewall.{section}.input"), "ACCEPT")?;
    uci_set(backend, &format!("firewall.{section}.output"), "ACCEPT")?;
    uci_set(backend, &format!("firewall.{section}.forward"), "ACCEPT")?;
    uci_set(backend, &format!("firewall.{section}.masq"), "1")?;
    uci_set(backend, &format!("firewall.{section}.mtu_fix"), "1")?;
    Ok(())
}

fn write_rule_section(
    backend: &dyn OpenWrtBackend,
    tracker: &mut ApplyTracker,
    rule: &RuleDesired,
) -> Result<(), String> {
    if !safe_section(&rule.name) {
        return Err(format!("非法防火墙规则名: {}", rule.name));
    }
    tracker.created_firewall.push(rule.name.clone());
    uci_set(backend, &format!("firewall.{}", rule.name), "rule")?;
    uci_set(backend, &format!("firewall.{}.name", rule.name), &rule.name)?;
    uci_set(backend, &format!("firewall.{}.src", rule.name), "wan")?;
    uci_set(
        backend,
        &format!("firewall.{}.proto", rule.name),
        rule.proto,
    )?;
    uci_set(
        backend,
        &format!("firewall.{}.dest_port", rule.name),
        &rule.port.to_string(),
    )?;
    uci_set(backend, &format!("firewall.{}.target", rule.name), "ACCEPT")?;
    uci_set(backend, &format!("firewall.{}.enabled", rule.name), "1")?;
    Ok(())
}

fn write_forward_section(
    backend: &dyn OpenWrtBackend,
    tracker: &mut ApplyTracker,
    forward: &ForwardDesired,
) -> Result<(), String> {
    if !safe_section(&forward.name) {
        return Err(format!("非法防火墙转发规则名: {}", forward.name));
    }
    tracker.created_firewall.push(forward.name.clone());
    uci_set(backend, &format!("firewall.{}", forward.name), "forwarding")?;
    uci_set(
        backend,
        &format!("firewall.{}.src", forward.name),
        &forward.src,
    )?;
    uci_set(
        backend,
        &format!("firewall.{}.dest", forward.name),
        &forward.dest,
    )?;
    Ok(())
}

fn rollback_created(backend: &dyn OpenWrtBackend, tracker: &ApplyTracker) {
    let mut touched_network = false;
    let mut touched_firewall = false;
    for section in &tracker.created_network {
        if safe_section(section) {
            let target = format!("network.{section}");
            let _ = backend.uci(&["-q", "delete", target.as_str()]);
            touched_network = true;
        }
    }
    for section in &tracker.created_firewall {
        if safe_section(section) {
            let target = format!("firewall.{section}");
            let _ = backend.uci(&["-q", "delete", target.as_str()]);
            touched_firewall = true;
        }
    }
    if touched_network {
        let _ = backend.uci(&["commit", "network"]);
    }
    if touched_firewall {
        let _ = backend.uci(&["commit", "firewall"]);
    }
}

fn delete_managed_profile(
    backend: &dyn OpenWrtBackend,
    record: &ManagedProfile,
) -> Result<(bool, bool), String> {
    let mut changed_network = false;
    let mut changed_firewall = false;
    if !record.network_section.is_empty() {
        uci_delete(backend, "network", &record.network_section)?;
        changed_network = true;
    }
    if !record.zone_section.is_empty() {
        uci_delete(backend, "firewall", &record.zone_section)?;
        changed_firewall = true;
    }
    for rule in &record.rules {
        uci_delete(backend, "firewall", rule)?;
        changed_firewall = true;
    }
    for forward in &record.forwards {
        uci_delete(backend, "firewall", forward)?;
        changed_firewall = true;
    }
    Ok((changed_network, changed_firewall))
}

fn build_desired_profiles(
    layout: &Layout,
    cfg: &IntegrationConfig,
    running: &BTreeSet<String>,
    dev_plan: &DevNamePlan,
    zones: &BTreeSet<String>,
) -> (Vec<DesiredProfile>, Vec<String>) {
    let files = list_profile_files(layout);
    let identities = assign_profile_identities(&files);
    let mut warnings: Vec<String> = Vec::new();
    let mut basic: Vec<(String, ProfileIdentity, String, DocumentMut)> = Vec::new();
    for profile in &files {
        if !running.contains(profile) {
            continue;
        }
        let Some(device) = dev_plan.names.get(profile).cloned() else {
            continue;
        };
        let Some(identity) = identities.get(profile).cloned() else {
            continue;
        };
        match parse_profile_doc(layout, profile) {
            Ok(doc) => basic.push((profile.clone(), identity, device, doc)),
            Err(err) => warnings.push(err),
        }
    }

    let has_lan = zones.contains("lan");
    let has_wan = zones.contains("wan");
    let mut used_rules: BTreeSet<(FirewallProto, u16)> = BTreeSet::new();
    let mut desired = Vec::new();

    for (profile, identity, device, doc) in basic {
        let id = identity.id;
        let zone_name = identity.zone_name;
        let mut rules: Vec<RuleDesired> = Vec::new();
        let public_listeners: BTreeSet<(FirewallProto, u16)> = profile_listeners(&doc)
            .iter()
            .filter_map(|uri| parse_listener_for_firewall(uri))
            .collect();
        if !has_wan {
            if !public_listeners.is_empty() {
                warnings.push(format!(
                    "{profile}: 缺少 wan 防火墙区域，跳过 WAN 监听端口放行"
                ));
            }
        } else {
            for (proto, port) in public_listeners {
                if used_rules.insert((proto, port)) {
                    rules.push(RuleDesired {
                        name: format!("{id}_{}_{}", proto.as_str(), port),
                        proto: proto.as_str(),
                        port,
                    });
                }
            }
        }

        let access = cfg.access_for(&profile);
        let mut forwards: Vec<ForwardDesired> = Vec::new();
        let mut add_forward = |enabled: bool, suffix: &str, src: &str, dest: &str| {
            let exists = if src == "lan" {
                has_lan
            } else if src == "wan" {
                has_wan
            } else {
                true
            };
            let dest_exists = if dest == "lan" {
                has_lan
            } else if dest == "wan" {
                has_wan
            } else {
                true
            };
            if !enabled {
                return;
            }
            if !exists || !dest_exists {
                let missing_zone = if !exists {
                    if src == "lan" {
                        "lan"
                    } else {
                        "wan"
                    }
                } else if dest == "lan" {
                    "lan"
                } else {
                    "wan"
                };
                warnings.push(format!(
                    "{profile}: 缺少 {missing_zone} 防火墙区域，跳过访问控制规则"
                ));
                return;
            }
            forwards.push(ForwardDesired {
                name: format!("{id}_{suffix}"),
                src: src.to_string(),
                dest: dest.to_string(),
            });
        };
        add_forward(access.lan_to_et, "lan2et", "lan", &zone_name);
        add_forward(access.et_to_lan, "et2lan", &zone_name, "lan");
        add_forward(access.et_to_wan, "et2wan", &zone_name, "wan");
        add_forward(access.wan_to_et, "wan2et", "wan", &zone_name);

        rules.sort_by(|a, b| a.name.cmp(&b.name));
        forwards.sort_by(|a, b| a.name.cmp(&b.name));
        let record = ManagedProfile {
            id: id.clone(),
            device: device.clone(),
            network_section: id.clone(),
            zone_section: id.clone(),
            zone_name,
            rules: rules.iter().map(|r| r.name.clone()).collect(),
            forwards: forwards.iter().map(|f| f.name.clone()).collect(),
            unknown: BTreeMap::new(),
        };
        desired.push(DesiredProfile {
            profile,
            device,
            rules,
            forwards,
            record,
        });
    }
    desired.sort_by(|a, b| a.profile.cmp(&b.profile));
    (desired, warnings)
}

fn reconcile_inner(
    layout: &Layout,
    running: &BTreeSet<String>,
    backend: &dyn OpenWrtBackend,
) -> ReconcileOutcome {
    let path = config_path(layout);
    let mut cfg = match IntegrationConfig::load(&path) {
        Ok(cfg) => cfg,
        Err(err) => {
            return ReconcileOutcome {
                error: Some(err),
                ..ReconcileOutcome::default()
            }
        }
    };
    let mut warnings: Vec<String> = Vec::new();
    let dev_plan = if cfg.enabled {
        let plan = prepare_dev_names_unlocked(layout);
        warnings.extend(plan.warnings.clone());
        plan
    } else {
        DevNamePlan::default()
    };

    let need_zones = cfg.enabled
        && running
            .iter()
            .any(|profile| dev_plan.names.contains_key(profile));
    let zones = if need_zones {
        match backend.uci(&["show", "firewall"]) {
            Ok(output) => parse_firewall_zones(&output),
            Err(err) => {
                warnings.push(format!("读取防火墙区域失败: {err}"));
                BTreeSet::new()
            }
        }
    } else {
        BTreeSet::new()
    };

    let desired: Vec<DesiredProfile> = if cfg.enabled {
        let (list, mut more_warnings) =
            build_desired_profiles(layout, &cfg, running, &dev_plan, &zones);
        warnings.append(&mut more_warnings);
        list
    } else {
        Vec::new()
    };
    warnings.sort();
    warnings.dedup();

    let desired_map: BTreeMap<String, &DesiredProfile> = desired
        .iter()
        .map(|item| (item.profile.clone(), item))
        .collect();
    // 上次 reconcile 失败后，manifest 可能指向被部分删除/改写的 section。
    // 本次强制清理旧托管项并重建全部 desired，保证幂等自愈。
    let had_error = cfg.last_error.is_some();

    let mut changed_network = false;
    let mut changed_firewall = false;
    let mut removed_profiles: BTreeSet<String> = BTreeSet::new();
    let mut tracker = ApplyTracker {
        created_network: Vec::new(),
        created_firewall: Vec::new(),
    };

    let apply_result: Result<(), String> = (|| {
        // 1. 删除不再需要的旧 profile、id/device/zone 名变化的旧记录或失败后的全部旧记录。
        for (profile, record) in &cfg.managed.profiles {
            let replace = had_error
                || match desired_map.get(profile) {
                    None => true,
                    Some(item) => {
                        item.record.id != record.id
                            || item.record.device != record.device
                            || item.record.network_section != record.network_section
                            || item.record.zone_section != record.zone_section
                            || item.record.zone_name != record.zone_name
                    }
                };
            if replace {
                let (net, fw) = delete_managed_profile(backend, record)?;
                changed_network |= net;
                changed_firewall |= fw;
                removed_profiles.insert(profile.clone());
            }
        }

        // 2. 针对保留的 profile 删除过期规则/转发。
        for item in &desired {
            let old = if had_error || removed_profiles.contains(&item.profile) {
                None
            } else {
                cfg.managed
                    .profiles
                    .get(&item.profile)
                    .filter(|old| old.id == item.record.id)
            };
            if let Some(old) = old {
                let desired_rules: BTreeSet<&str> =
                    item.record.rules.iter().map(String::as_str).collect();
                for rule in &old.rules {
                    if !desired_rules.contains(rule.as_str()) {
                        uci_delete(backend, "firewall", rule)?;
                        changed_firewall = true;
                    }
                }
                let desired_forwards: BTreeSet<&str> =
                    item.record.forwards.iter().map(String::as_str).collect();
                for forward in &old.forwards {
                    if !desired_forwards.contains(forward.as_str()) {
                        uci_delete(backend, "firewall", forward)?;
                        changed_firewall = true;
                    }
                }
            }
        }

        // 3. 写入新增/变更的接口、zone、规则与转发。
        for item in &desired {
            let old = if had_error || removed_profiles.contains(&item.profile) {
                None
            } else {
                cfg.managed.profiles.get(&item.profile)
            };
            let unchanged_base = old
                .map(|old| {
                    old.id == item.record.id
                        && old.device == item.record.device
                        && old.network_section == item.record.network_section
                        && old.zone_section == item.record.zone_section
                        && old.zone_name == item.record.zone_name
                })
                .unwrap_or(false);
            if !unchanged_base {
                write_network_section(
                    backend,
                    &mut tracker,
                    &item.record.network_section,
                    &item.device,
                )?;
                write_zone_section(
                    backend,
                    &mut tracker,
                    &item.record.zone_section,
                    &item.record.zone_name,
                    &item.record.network_section,
                )?;
                changed_network = true;
                changed_firewall = true;
            }
            let old_rules: BTreeSet<&str> = old
                .map(|old| old.rules.iter().map(String::as_str).collect())
                .unwrap_or_default();
            for rule in &item.rules {
                if !old_rules.contains(rule.name.as_str()) {
                    write_rule_section(backend, &mut tracker, rule)?;
                    changed_firewall = true;
                }
            }
            let old_forwards: BTreeSet<&str> = old
                .filter(|old| old.id == item.record.id)
                .map(|old| old.forwards.iter().map(String::as_str).collect())
                .unwrap_or_default();
            for forward in &item.forwards {
                if !old_forwards.contains(forward.name.as_str()) {
                    write_forward_section(backend, &mut tracker, forward)?;
                    changed_firewall = true;
                }
            }
        }

        if changed_network {
            uci_commit(backend, "network")?;
        }
        if changed_firewall {
            uci_commit(backend, "firewall")?;
        }
        if changed_network {
            backend.reload_network()?;
        }
        if changed_firewall {
            backend.reload_firewall()?;
        }
        Ok(())
    })();

    if let Err(err) = apply_result {
        rollback_created(backend, &tracker);
        cfg.last_error = Some(err.clone());
        cfg.last_warnings = warnings.clone();
        if let Err(save_err) = cfg.save(&path) {
            warnings.push(save_err);
        }
        return ReconcileOutcome {
            changed_network: false,
            changed_firewall: false,
            warnings,
            error: Some(err),
        };
    }

    let mut new_managed: BTreeMap<String, ManagedProfile> = BTreeMap::new();
    for item in &desired {
        let mut record = item.record.clone();
        if let Some(old) = cfg.managed.profiles.get(&item.profile) {
            if old.id == record.id {
                record.unknown = old.unknown.clone();
            }
        }
        new_managed.insert(item.profile.clone(), record);
    }
    cfg.managed.profiles = new_managed;
    cfg.last_error = None;
    cfg.last_warnings = warnings.clone();
    if let Err(err) = cfg.save(&path) {
        return ReconcileOutcome {
            changed_network,
            changed_firewall,
            warnings,
            error: Some(err),
        };
    }
    ReconcileOutcome {
        changed_network,
        changed_firewall,
        warnings,
        error: None,
    }
}

/// 通过注入后端执行一次完整 reconcile（仍需满足运行时支持；测试可直接调用）。
pub fn reconcile_with_backend(
    layout: &Layout,
    running: &BTreeSet<String>,
    backend: &dyn OpenWrtBackend,
) -> ReconcileOutcome {
    let _guard = RECONCILE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    reconcile_inner(layout, running, backend)
}

pub fn reconcile(layout: &Layout, running: &BTreeSet<String>) -> ReconcileOutcome {
    if !is_supported() {
        return ReconcileOutcome::default();
    }
    reconcile_with_backend(layout, running, &SystemBackend)
}

fn status_for_cfg(cfg: &IntegrationConfig, supported: bool, running: &BTreeSet<String>) -> Value {
    if !supported {
        return json!({
            "supported": false,
            "enabled": false,
            "managed_profiles": [],
            "warnings": [],
            "last_error": Value::Null,
            "profiles": {},
        });
    }
    let managed: Vec<Value> = cfg
        .managed
        .profiles
        .iter()
        .map(|(profile, record)| {
            let prefix = format!("{profile}:");
            let profile_warnings: Vec<&String> = cfg
                .last_warnings
                .iter()
                .filter(|warning| warning.starts_with(&prefix))
                .collect();
            let zone_label = if record.zone_name.is_empty() {
                &record.zone_section
            } else {
                &record.zone_name
            };
            json!({
                "profile": profile,
                "id": record.id,
                "device": record.device,
                "interface": record.network_section,
                "zone": zone_label,
                "zone_section": record.zone_section,
                "running": running.contains(profile),
                "warnings": profile_warnings,
            })
        })
        .collect();
    let profiles: BTreeMap<String, Value> = cfg
        .profiles
        .iter()
        .map(|(profile, settings)| {
            (
                profile.clone(),
                json!({ "access": settings.access.to_json() }),
            )
        })
        .collect();
    json!({
        "supported": true,
        "enabled": cfg.enabled,
        "managed_profiles": managed,
        "warnings": cfg.last_warnings,
        "last_error": cfg.last_error,
        "profiles": profiles,
    })
}

pub fn get_status(layout: &Layout, running: &BTreeSet<String>) -> Value {
    let supported = is_supported();
    if !supported {
        return status_for_cfg(&IntegrationConfig::default(), false, running);
    }
    let path = config_path(layout);
    match IntegrationConfig::load(&path) {
        Ok(cfg) => status_for_cfg(&cfg, true, running),
        Err(err) => json!({
            "supported": true,
            "enabled": false,
            "managed_profiles": [],
            "warnings": [],
            "last_error": err,
            "profiles": {},
        }),
    }
}

fn lock_reconcile() -> std::sync::MutexGuard<'static, ()> {
    RECONCILE_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn set_enabled_inner(
    layout: &Layout,
    enabled: bool,
    running: &BTreeSet<String>,
    backend: &dyn OpenWrtBackend,
) -> Result<Value, String> {
    let path = config_path(layout);
    let previous = IntegrationConfig::load(&path)?;
    let mut cfg = previous.clone();
    cfg.enabled = enabled;
    cfg.save(&path)?;
    let outcome = reconcile_inner(layout, running, backend);
    if let Some(err) = outcome.error {
        let mut restored = previous;
        restored.last_error = Some(err.clone());
        restored.last_warnings = outcome.warnings;
        let _ = restored.save(&path);
        return Err(err);
    }
    let latest = IntegrationConfig::load(&path).unwrap_or(cfg);
    Ok(status_for_cfg(&latest, true, running))
}

pub fn set_enabled(
    layout: &Layout,
    enabled: bool,
    running: &BTreeSet<String>,
) -> Result<Value, String> {
    if !is_supported() {
        return Err("unsupported".to_string());
    }
    let _guard = lock_reconcile();
    set_enabled_inner(layout, enabled, running, &SystemBackend)
}

fn set_profile_inner(
    layout: &Layout,
    profile: &str,
    access: AccessControl,
    running: &BTreeSet<String>,
    backend: &dyn OpenWrtBackend,
) -> Result<Value, String> {
    let path = config_path(layout);
    let previous = IntegrationConfig::load(&path)?;
    let mut cfg = previous.clone();
    let settings = cfg.profiles.entry(profile.to_string()).or_default();
    settings.access = access;
    cfg.save(&path)?;
    let outcome = reconcile_inner(layout, running, backend);
    if let Some(err) = outcome.error {
        let mut restored = previous;
        restored.last_error = Some(err.clone());
        restored.last_warnings = outcome.warnings;
        let _ = restored.save(&path);
        return Err(err);
    }
    let latest = IntegrationConfig::load(&path).unwrap_or(cfg);
    Ok(status_for_cfg(&latest, true, running))
}

pub fn set_profile(
    layout: &Layout,
    profile: &str,
    access: AccessControl,
    running: &BTreeSet<String>,
) -> Result<Value, String> {
    if !is_supported() {
        return Err("unsupported".to_string());
    }
    let _guard = lock_reconcile();
    set_profile_inner(layout, profile, access, running, &SystemBackend)
}

fn cleanup_inner(layout: &Layout, backend: &dyn OpenWrtBackend) -> Result<(), String> {
    let path = config_path(layout);
    let mut cfg = IntegrationConfig::load(&path)?;
    let mut changed_network = false;
    let mut changed_firewall = false;
    let mut first_error: Option<String> = None;
    for record in cfg.managed.profiles.values() {
        match delete_managed_profile(backend, record) {
            Ok((net, fw)) => {
                changed_network |= net;
                changed_firewall |= fw;
            }
            Err(err) => {
                if first_error.is_none() {
                    first_error = Some(err);
                }
            }
        }
    }
    if let Some(err) = first_error {
        cfg.last_error = Some(err.clone());
        let _ = cfg.save(&path);
        return Err(err);
    }
    if changed_network {
        uci_commit(backend, "network")?;
        backend.reload_network()?;
    }
    if changed_firewall {
        uci_commit(backend, "firewall")?;
        backend.reload_firewall()?;
    }
    cfg.managed.profiles.clear();
    cfg.last_error = None;
    cfg.last_warnings.clear();
    cfg.save(&path)?;
    Ok(())
}

/// 清理 manifest 中记录的所有托管 UCI section（供卸载/异常恢复）。
pub fn cleanup_with_backend(layout: &Layout, backend: &dyn OpenWrtBackend) -> Result<(), String> {
    let _guard = lock_reconcile();
    cleanup_inner(layout, backend)
}

pub fn cleanup(layout: &Layout) -> Result<(), String> {
    if !is_supported() {
        return Ok(());
    }
    cleanup_with_backend(layout, &SystemBackend)
}

/// 通过当前实例服务状态触发 reconcile。
pub fn reconcile_for_instances(instances: &InstanceService<'_>) -> ReconcileOutcome {
    if !is_supported() {
        return ReconcileOutcome::default();
    }
    let running = instances.running_profiles();
    reconcile(instances.layout(), &running)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex as StdMutex;

    #[derive(Default)]
    struct FakeBackend {
        calls: StdMutex<Vec<String>>,
        fail_on: StdMutex<Option<String>>,
        firewall_show: StdMutex<String>,
    }

    impl FakeBackend {
        fn with_zones(zones: &[&str]) -> Self {
            let mut lines = String::new();
            for (i, zone) in zones.iter().enumerate() {
                lines.push_str(&format!("firewall.@zone[{i}]=zone\n"));
                lines.push_str(&format!("firewall.@zone[{i}].name='{zone}'\n"));
            }
            Self {
                calls: StdMutex::new(Vec::new()),
                fail_on: StdMutex::new(None),
                firewall_show: StdMutex::new(lines),
            }
        }

        fn calls(&self) -> Vec<String> {
            self.calls.lock().unwrap().clone()
        }

        fn set_fail(&self, needle: &str) {
            *self.fail_on.lock().unwrap() = Some(needle.to_string());
        }
    }

    impl OpenWrtBackend for FakeBackend {
        fn uci(&self, args: &[&str]) -> Result<String, String> {
            let line = args.join(" ");
            self.calls.lock().unwrap().push(format!("uci {line}"));
            if line == "show firewall" {
                return Ok(self.firewall_show.lock().unwrap().clone());
            }
            if let Some(needle) = self.fail_on.lock().unwrap().as_deref() {
                if line.contains(needle) {
                    return Err(format!("fake failure: {line}"));
                }
            }
            Ok(String::new())
        }

        fn reload_network(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("reload network".into());
            if let Some(needle) = self.fail_on.lock().unwrap().as_deref() {
                if needle == "reload network" {
                    return Err("fake reload network failure".into());
                }
            }
            Ok(())
        }

        fn reload_firewall(&self) -> Result<(), String> {
            self.calls.lock().unwrap().push("reload firewall".into());
            if let Some(needle) = self.fail_on.lock().unwrap().as_deref() {
                if needle == "reload firewall" {
                    return Err("fake reload firewall failure".into());
                }
            }
            Ok(())
        }
    }

    fn temp_layout(tag: &str) -> Layout {
        let dir = std::env::temp_dir().join(format!(
            "eui-openwrt-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        Layout::new(dir)
    }

    fn cleanup_dir(layout: &Layout) {
        let dir = layout.base();
        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-openwrt-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    fn write_profile(layout: &Layout, name: &str, content: &str) {
        std::fs::write(layout.et_config_file(name), content).unwrap();
    }

    #[test]
    fn config_defaults_enabled_and_preserves_unknown_keys() {
        let layout = temp_layout("config");
        let path = config_path(&layout);
        let cfg = IntegrationConfig::load(&path).unwrap();
        assert!(cfg.enabled);
        assert_eq!(cfg.version, 1);
        let raw = serde_json::json!({
            "version": 1,
            "enabled": false,
            "profiles": {
                "a.toml": {
                    "access": {"lan_to_et": true, "future": 1},
                    "future_profile": "keep"
                }
            },
            "managed": {"profiles": {}, "future_managed": true},
            "future_top": {"x": 1}
        });
        std::fs::write(&path, serde_json::to_vec_pretty(&raw).unwrap()).unwrap();
        let mut cfg = IntegrationConfig::load(&path).unwrap();
        assert!(!cfg.enabled);
        assert!(cfg.profiles["a.toml"].access.lan_to_et);
        cfg.enabled = true;
        cfg.save(&path).unwrap();
        let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["future_top"]["x"], 1);
        assert_eq!(saved["profiles"]["a.toml"]["future_profile"], "keep");
        assert_eq!(saved["profiles"]["a.toml"]["access"]["future"], 1);
        assert_eq!(saved["managed"]["future_managed"], true);
        assert!(saved.as_object().unwrap().contains_key("last_error"));
        cleanup_dir(&layout);
    }

    #[test]
    fn dev_name_generation_is_valid_stable_and_unique() {
        let plan = assign_dev_names(&[
            ("中文 配置.toml".into(), false, None),
            ("dup1.toml".into(), false, Some("tun0".into())),
            ("dup2.toml".into(), false, Some("tun0".into())),
            ("custom.toml".into(), false, Some("mydev".into())),
            (
                "too-long.toml".into(),
                false,
                Some("1234567890123456".into()),
            ),
            ("notun.toml".into(), true, None),
        ]);
        let zh = &plan.names["中文 配置.toml"];
        assert!(is_valid_dev_name(zh));
        assert_eq!(plan.names["dup1.toml"], "tun0");
        assert!(is_valid_dev_name(&plan.names["dup2.toml"]));
        assert_ne!(plan.names["dup2.toml"], "tun0");
        assert_eq!(plan.names["custom.toml"], "mydev");
        assert!(is_valid_dev_name(&plan.names["too-long.toml"]));
        assert!(!plan.names.contains_key("notun.toml"));
        assert!(plan.warnings.iter().any(|w| w.contains("no_tun")));
        let again = assign_dev_names(&[
            ("中文 配置.toml".into(), false, None),
            ("dup1.toml".into(), false, Some("tun0".into())),
            ("dup2.toml".into(), false, Some("tun0".into())),
        ]);
        assert_eq!(again.names["中文 配置.toml"], *zh);
        let names: BTreeSet<_> = plan.names.values().collect();
        assert_eq!(names.len(), plan.names.len());
    }

    #[test]
    fn profile_identities_keep_zone_names_fw3_safe_and_unique() {
        let profiles: Vec<String> = (0..128)
            .map(|i| {
                if i % 2 == 0 {
                    format!("中文 配置 {i}.toml")
                } else {
                    format!("profile-{i}.toml")
                }
            })
            .collect();
        let identities = assign_profile_identities(&profiles);
        let mut ids = BTreeSet::new();
        let mut zones = BTreeSet::new();
        for profile in &profiles {
            let identity = &identities[profile];
            assert!(identity.id.starts_with("eui_"));
            assert!(identity.zone_name.starts_with("eui"));
            assert!(identity.zone_name.len() <= 11);
            assert!(safe_section(&identity.id));
            assert!(safe_zone_name(&identity.zone_name));
            assert!(ids.insert(identity.id.clone()));
            assert!(zones.insert(identity.zone_name.clone()));
        }
        // 确定性：相同输入再次分配得到相同结果
        assert_eq!(assign_profile_identities(&profiles), identities);
        // 冲突时也要保持 ≤ 11 字节
        let mut used = BTreeSet::new();
        used.insert("eui12345678".to_string());
        let collision = unique_name(&used, "eui12345678", "", 11);
        assert_eq!(collision.len(), 11);
        assert!(safe_zone_name(&collision));
        assert_ne!(collision, "eui12345678");
        let mut used2 = BTreeSet::new();
        used2.insert("eui_12345678".to_string());
        let id_collision = unique_name(&used2, "eui_12345678", "_", 64);
        assert!(safe_section(&id_collision));
        assert_ne!(id_collision, "eui_12345678");
    }

    #[test]
    fn listener_parser_filters_private_and_management_ports() {
        assert_eq!(
            parse_listener_for_firewall("tcp://0.0.0.0:11010"),
            Some((FirewallProto::Tcp, 11010))
        );
        assert_eq!(
            parse_listener_for_firewall("udp://[::]:11010"),
            Some((FirewallProto::Udp, 11010))
        );
        assert_eq!(
            parse_listener_for_firewall("ws://0.0.0.0:11011/"),
            Some((FirewallProto::Tcp, 11011))
        );
        assert_eq!(
            parse_listener_for_firewall("wss://[::]:11012"),
            Some((FirewallProto::Tcp, 11012))
        );
        assert_eq!(
            parse_listener_for_firewall("wg://0.0.0.0:11011"),
            Some((FirewallProto::Udp, 11011))
        );
        assert_eq!(
            parse_listener_for_firewall("quic://0.0.0.0:11012"),
            Some((FirewallProto::Udp, 11012))
        );
        assert_eq!(parse_listener_for_firewall("socks5://0.0.0.0:1080"), None);
        assert_eq!(parse_listener_for_firewall("tcp://127.0.0.1:11010"), None);
        assert_eq!(parse_listener_for_firewall("tcp://192.168.1.2:11010"), None);
        assert_eq!(parse_listener_for_firewall("tcp://10.0.0.1:11010"), None);
        assert_eq!(parse_listener_for_firewall("tcp://[fe80::1]:11010"), None);
        assert_eq!(parse_listener_for_firewall("tcp://example.com:11010"), None);
        assert_eq!(parse_listener_for_firewall("tcp://0.0.0.0:0"), None);
        assert_eq!(parse_listener_for_firewall("tcp://0.0.0.0"), None);
        assert_eq!(parse_listener_for_firewall("faketcp://0.0.0.0:11013"), None);
    }

    #[test]
    fn reconcile_creates_interface_zone_rules_and_forwards() {
        let layout = temp_layout("create");
        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\", \"udp://[::]:11010\", \"ws://0.0.0.0:11011\", \"socks5://0.0.0.0:1080\"]\n[flags]\n",
        );
        write_profile(
            &layout,
            "b.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\n",
        );
        let cfg_path = config_path(&layout);
        let mut cfg = IntegrationConfig::default();
        cfg.profiles.insert(
            "a.toml".into(),
            ProfileSettings {
                access: AccessControl {
                    lan_to_et: true,
                    et_to_wan: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        cfg.save(&cfg_path).unwrap();
        let running: BTreeSet<String> =
            ["a.toml", "b.toml"].into_iter().map(String::from).collect();
        let backend = FakeBackend::with_zones(&["lan", "wan"]);
        let outcome = reconcile_with_backend(&layout, &running, &backend);
        assert_eq!(outcome.error, None);
        assert!(outcome.changed_network && outcome.changed_firewall);
        let calls = backend.calls();
        assert!(calls
            .iter()
            .any(|c| c.starts_with("uci set network.eui_") && c.ends_with("=interface")));
        assert!(calls.iter().any(|c| c.contains("proto=none")));
        assert!(calls.iter().any(|c| c.contains("dest_port=11010")));
        assert!(calls.iter().any(|c| c.contains("dest_port=11011")));
        assert!(!calls.iter().any(|c| c.contains("1080")));
        assert!(calls.iter().any(|c| c == "uci commit network"));
        assert!(calls.iter().any(|c| c == "reload network"));
        assert!(calls.iter().any(|c| c == "reload firewall"));
        let saved = IntegrationConfig::load(&cfg_path).unwrap();
        assert_eq!(saved.managed.profiles.len(), 2);
        let a = &saved.managed.profiles["a.toml"];
        assert!(a.device.starts_with("eu"));
        assert!(a.zone_name.starts_with("eui"));
        assert!(a.zone_name.len() <= 11);
        assert_ne!(a.zone_name, a.id);
        assert!(calls
            .iter()
            .any(|c| c == &format!("uci set firewall.{}.name={}", a.id, a.zone_name)));
        let lan_forward = a
            .forwards
            .iter()
            .find(|f| f.ends_with("_lan2et"))
            .expect("lan_to_et forward");
        assert!(calls
            .iter()
            .any(|c| c == &format!("uci set firewall.{lan_forward}.dest={}", a.zone_name)));
        assert!(a.forwards.iter().any(|f| f.ends_with("_et2wan")));
        let zone_names: BTreeSet<&str> = saved
            .managed
            .profiles
            .values()
            .map(|p| p.zone_name.as_str())
            .collect();
        assert_eq!(zone_names.len(), saved.managed.profiles.len());
        assert!(zone_names.iter().all(|z| z.len() <= 11));
        // a.toml 与 b.toml 共用 tcp:11010，全局只生成一条规则
        let tcp_rules: usize = saved
            .managed
            .profiles
            .values()
            .map(|p| p.rules.iter().filter(|r| r.ends_with("_tcp_11010")).count())
            .sum();
        assert_eq!(tcp_rules, 1);

        // 幂等：第二次 reconcile 不应 commit/reload
        let backend2 = FakeBackend::with_zones(&["lan", "wan"]);
        let outcome2 = reconcile_with_backend(&layout, &running, &backend2);
        assert_eq!(outcome2.error, None);
        assert!(!outcome2.changed_network && !outcome2.changed_firewall);
        assert!(!backend2.calls().iter().any(|c| c.contains("commit")));

        // 停止 b.toml、关闭总开关：清理所有托管 section
        let backend3 = FakeBackend::with_zones(&["lan", "wan"]);
        let mut cfg = IntegrationConfig::load(&cfg_path).unwrap();
        cfg.enabled = false;
        cfg.save(&cfg_path).unwrap();
        let outcome3 = reconcile_with_backend(&layout, &running, &backend3);
        assert_eq!(outcome3.error, None);
        assert!(outcome3.changed_network && outcome3.changed_firewall);
        let calls3 = backend3.calls();
        assert!(calls3.iter().any(|c| c.contains("delete")));
        assert!(calls3.iter().any(|c| c == "reload firewall"));
        let saved3 = IntegrationConfig::load(&cfg_path).unwrap();
        assert!(saved3.managed.profiles.is_empty());
        cleanup_dir(&layout);
    }

    #[test]
    fn reconcile_skips_no_tun_and_missing_zones_without_invalid_refs() {
        let layout = temp_layout("zones");
        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\nno_tun = true\n",
        );
        write_profile(
            &layout,
            "b.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\n",
        );
        let cfg_path = config_path(&layout);
        let mut cfg = IntegrationConfig::default();
        cfg.profiles.insert(
            "b.toml".into(),
            ProfileSettings {
                access: AccessControl {
                    wan_to_et: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        cfg.save(&cfg_path).unwrap();
        let running: BTreeSet<String> =
            ["a.toml", "b.toml"].into_iter().map(String::from).collect();
        let backend = FakeBackend::with_zones(&["lan"]);
        let outcome = reconcile_with_backend(&layout, &running, &backend);
        assert_eq!(outcome.error, None);
        assert!(outcome.warnings.iter().any(|w| w.contains("no_tun")));
        assert!(outcome.warnings.iter().any(|w| w.contains("wan")));
        let calls = backend.calls();
        assert!(!calls.iter().any(|c| c.contains("dest_port=11010")));
        assert!(!calls.iter().any(|c| c.contains("wan2et")));
        let saved = IntegrationConfig::load(&cfg_path).unwrap();
        assert!(!saved.managed.profiles.contains_key("a.toml"));
        assert!(saved.managed.profiles.contains_key("b.toml"));
        cleanup_dir(&layout);
    }

    #[test]
    fn reconcile_failure_records_error_and_keeps_manifest_clean() {
        let layout = temp_layout("fail");
        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\n",
        );
        let running: BTreeSet<String> = ["a.toml".to_string()].into_iter().collect();
        let backend = FakeBackend::with_zones(&["lan", "wan"]);
        backend.set_fail("dest_port=11010");
        let outcome = reconcile_with_backend(&layout, &running, &backend);
        assert!(outcome.error.is_some());
        let saved = IntegrationConfig::load(&config_path(&layout)).unwrap();
        assert!(saved.last_error.is_some());
        assert!(saved.managed.profiles.is_empty());
        assert!(backend.calls().iter().any(|c| c.contains("delete")));
        cleanup_dir(&layout);
    }

    #[test]
    fn cleanup_removes_all_managed_sections() {
        let layout = temp_layout("cleanup");
        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\n",
        );
        let on: BTreeSet<String> = ["a.toml".to_string()].into_iter().collect();
        let backend = FakeBackend::with_zones(&["lan", "wan"]);
        if let Some(e) = reconcile_with_backend(&layout, &on, &backend).error {
            panic!("{e}");
        }
        let backend2 = FakeBackend::with_zones(&["lan", "wan"]);
        cleanup_with_backend(&layout, &backend2).unwrap();
        let calls = backend2.calls();
        assert!(calls.iter().any(|c| c == "uci commit network"));
        assert!(calls.iter().any(|c| c == "uci commit firewall"));
        assert!(calls.iter().any(|c| c == "reload network"));
        assert!(calls.iter().any(|c| c == "reload firewall"));
        let saved = IntegrationConfig::load(&config_path(&layout)).unwrap();
        assert!(saved.managed.profiles.is_empty());
        assert!(saved.last_error.is_none());
        cleanup_dir(&layout);
    }

    #[test]
    fn delete_missing_sections_is_idempotent_and_other_errors_are_reported() {
        #[derive(Default)]
        struct DeleteBackend {
            message: String,
        }
        impl OpenWrtBackend for DeleteBackend {
            fn uci(&self, args: &[&str]) -> Result<String, String> {
                if args.first() == Some(&"delete") {
                    Err(self.message.clone())
                } else {
                    Ok(String::new())
                }
            }
            fn reload_network(&self) -> Result<(), String> {
                Ok(())
            }
            fn reload_firewall(&self) -> Result<(), String> {
                Ok(())
            }
        }
        let missing = DeleteBackend {
            message: "uci: Entry not found".into(),
        };
        assert!(uci_delete(&missing, "firewall", "eui_missing").is_ok());
        let failed = DeleteBackend {
            message: "uci: I/O error".into(),
        };
        assert!(uci_delete(&failed, "firewall", "eui_missing").is_err());
    }

    #[test]
    fn reconcile_recreates_rules_and_forwards_when_device_changes() {
        let layout = temp_layout("device-change");
        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\ndev_name = \"tun0\"\n",
        );
        let cfg_path = config_path(&layout);
        let mut cfg = IntegrationConfig::default();
        cfg.profiles.insert(
            "a.toml".into(),
            ProfileSettings {
                access: AccessControl {
                    lan_to_et: true,
                    ..Default::default()
                },
                ..Default::default()
            },
        );
        cfg.save(&cfg_path).unwrap();
        let running: BTreeSet<String> = ["a.toml".to_string()].into_iter().collect();
        let backend = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &running, &backend).error,
            None
        );
        let saved = IntegrationConfig::load(&cfg_path).unwrap();
        let id = saved.managed.profiles["a.toml"].id.clone();
        let zone_name = saved.managed.profiles["a.toml"].zone_name.clone();
        let rule = saved.managed.profiles["a.toml"].rules[0].clone();
        let forward = saved.managed.profiles["a.toml"].forwards[0].clone();

        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\ndev_name = \"tun1\"\n",
        );
        let backend2 = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &running, &backend2).error,
            None
        );
        let calls = backend2.calls();
        assert!(calls
            .iter()
            .any(|c| c.contains(&format!("delete network.{id}"))));
        assert!(calls
            .iter()
            .any(|c| c.contains(&format!("delete firewall.{id}"))));
        assert!(calls
            .iter()
            .any(|c| c.contains(&format!("uci set network.{id}.device=tun1"))));
        assert!(calls
            .iter()
            .any(|c| c.contains(&format!("uci set firewall.{id}.name={zone_name}"))));
        assert!(calls
            .iter()
            .any(|c| c.contains(&format!("uci set firewall.{rule}.dest_port=11010"))));
        assert!(calls
            .iter()
            .any(|c| c.contains(&format!("uci set firewall.{forward}=forwarding"))));
        let saved2 = IntegrationConfig::load(&cfg_path).unwrap();
        assert_eq!(saved2.managed.profiles["a.toml"].device, "tun1");
        assert_eq!(saved2.managed.profiles["a.toml"].zone_name, zone_name);
        cleanup_dir(&layout);
    }

    #[test]
    fn reconcile_stop_rename_and_stale_manifest_cleanup() {
        let layout = temp_layout("lifecycle");
        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\n",
        );
        write_profile(
            &layout,
            "b.toml",
            "listeners = [\"udp://0.0.0.0:11011\"]\n[flags]\n",
        );
        let both: BTreeSet<String> = ["a.toml", "b.toml"].into_iter().map(String::from).collect();
        let backend = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(reconcile_with_backend(&layout, &both, &backend).error, None);
        let cfg_path = config_path(&layout);
        let saved = IntegrationConfig::load(&cfg_path).unwrap();
        let b_id = saved.managed.profiles["b.toml"].id.clone();
        let a_id = saved.managed.profiles["a.toml"].id.clone();
        assert!(!backend
            .calls()
            .iter()
            .any(|c| c.contains("ping") || c.contains("connectivity") || c.contains("restart")));

        // 停止 b：清理 b 的接口/zone/规则
        let only_a: BTreeSet<String> = ["a.toml".to_string()].into_iter().collect();
        let backend2 = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &only_a, &backend2).error,
            None
        );
        let calls2 = backend2.calls();
        assert!(calls2
            .iter()
            .any(|c| c.contains(&format!("delete network.{b_id}"))));
        assert!(calls2
            .iter()
            .any(|c| c.contains(&format!("delete firewall.{b_id}"))));
        let saved2 = IntegrationConfig::load(&cfg_path).unwrap();
        assert!(saved2.managed.profiles.contains_key("a.toml"));
        assert!(!saved2.managed.profiles.contains_key("b.toml"));

        // 重命名 a -> c：清理旧 a 的 section 并创建 c
        let content = std::fs::read_to_string(layout.et_config_file("a.toml")).unwrap();
        std::fs::remove_file(layout.et_config_file("a.toml")).unwrap();
        write_profile(&layout, "c.toml", &content);
        let only_c: BTreeSet<String> = ["c.toml".to_string()].into_iter().collect();
        let backend3 = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &only_c, &backend3).error,
            None
        );
        let calls3 = backend3.calls();
        assert!(calls3
            .iter()
            .any(|c| c.contains(&format!("delete network.{a_id}"))));
        assert!(calls3
            .iter()
            .any(|c| c.starts_with("uci set network.eui_") && c.ends_with("=interface")));
        let saved3 = IntegrationConfig::load(&cfg_path).unwrap();
        assert!(!saved3.managed.profiles.contains_key("a.toml"));
        assert!(saved3.managed.profiles.contains_key("c.toml"));

        // 陈旧 manifest 项（如崩溃残留）也会被清理
        let mut stale = saved3;
        stale.managed.profiles.insert(
            "ghost.toml".into(),
            ManagedProfile {
                id: "eui_deadbeef".into(),
                device: "eudeadbeef".into(),
                network_section: "eui_deadbeef".into(),
                zone_section: "eui_deadbeef".into(),
                zone_name: "euideadbeef".into(),
                rules: vec!["eui_deadbeef_tcp_11010".into()],
                forwards: vec!["eui_deadbeef_lan2et".into()],
                unknown: BTreeMap::new(),
            },
        );
        stale.save(&cfg_path).unwrap();
        let backend4 = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &only_c, &backend4).error,
            None
        );
        let calls4 = backend4.calls();
        assert!(calls4
            .iter()
            .any(|c| c.contains("delete network.eui_deadbeef")));
        assert!(calls4
            .iter()
            .any(|c| c.contains("delete firewall.eui_deadbeef")));
        assert!(calls4
            .iter()
            .any(|c| c.contains("delete firewall.eui_deadbeef_tcp_11010")));
        let saved4 = IntegrationConfig::load(&cfg_path).unwrap();
        assert!(!saved4.managed.profiles.contains_key("ghost.toml"));
        assert!(saved4.managed.profiles.contains_key("c.toml"));
        cleanup_dir(&layout);
    }

    #[test]
    fn set_profile_failure_rolls_back_access_and_records_error() {
        let layout = temp_layout("rollback-profile");
        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\n",
        );
        let running: BTreeSet<String> = ["a.toml".to_string()].into_iter().collect();
        let backend = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &running, &backend).error,
            None
        );

        let failing = FakeBackend::with_zones(&["lan", "wan"]);
        failing.set_fail("=forwarding");
        let access = AccessControl {
            lan_to_et: true,
            ..Default::default()
        };
        let result = set_profile_inner(&layout, "a.toml", access, &running, &failing);
        assert!(result.is_err());

        let saved = IntegrationConfig::load(&config_path(&layout)).unwrap();
        assert!(!saved.access_for("a.toml").lan_to_et);
        assert!(saved.last_error.is_some());
        assert!(saved.managed.profiles.contains_key("a.toml"));
        assert!(failing.calls().iter().any(|c| c.contains("delete")));

        let recovered = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &running, &recovered).error,
            None
        );
        let saved2 = IntegrationConfig::load(&config_path(&layout)).unwrap();
        assert!(saved2.last_error.is_none());
        assert!(!saved2.access_for("a.toml").lan_to_et);
        cleanup_dir(&layout);
    }

    #[test]
    fn set_enabled_reload_failure_restores_switch_and_reconcile_self_heals() {
        let layout = temp_layout("rollback-enabled");
        write_profile(
            &layout,
            "a.toml",
            "listeners = [\"tcp://0.0.0.0:11010\"]\n[flags]\n",
        );
        let running: BTreeSet<String> = ["a.toml".to_string()].into_iter().collect();
        let backend = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &running, &backend).error,
            None
        );

        let failing = FakeBackend::with_zones(&["lan", "wan"]);
        failing.set_fail("reload firewall");
        let result = set_enabled_inner(&layout, false, &running, &failing);
        assert!(result.is_err());
        let saved = IntegrationConfig::load(&config_path(&layout)).unwrap();
        assert!(saved.enabled);
        assert!(saved.last_error.is_some());
        assert!(saved.managed.profiles.contains_key("a.toml"));

        let recovered = FakeBackend::with_zones(&["lan", "wan"]);
        assert_eq!(
            reconcile_with_backend(&layout, &running, &recovered).error,
            None
        );
        let calls = recovered.calls();
        assert!(calls
            .iter()
            .any(|c| c.starts_with("uci set network.eui_") && c.ends_with("=interface")));
        assert!(calls.iter().any(|c| c.contains("dest_port=11010")));
        let saved2 = IntegrationConfig::load(&config_path(&layout)).unwrap();
        assert!(saved2.last_error.is_none());
        assert!(saved2.managed.profiles.contains_key("a.toml"));
        cleanup_dir(&layout);
    }

    #[test]
    fn status_shape_and_non_openwrt_fallback() {
        let layout = temp_layout("status");
        let running = BTreeSet::new();
        let value = get_status(&layout, &running);
        if is_supported() {
            assert_eq!(value["supported"], true);
            assert_eq!(value["enabled"], true);
            assert!(value["managed_profiles"].is_array());
            assert!(value["warnings"].is_array());
            assert!(value["profiles"].is_object());
        } else {
            assert_eq!(value["supported"], false);
            assert_eq!(value["enabled"], false);
        }
        cleanup_dir(&layout);
    }
}
