//! FFI `EtAdapter` + `TunFdInjection` 实现（对齐 `backend/et_adapters/ffi_adapter.py`）。
//!
//! FFI 后端的状态（运行中实例集合）保存在 `FfiAdapter.state`，`Send + Sync` 通过 `Mutex` 保证。

use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::{EtAdapter, TunFdInjection};
use eui_et::mapping;
use eui_et::models::{
    LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerReach, PeerView,
};
use eui_et::CoreBackend;
use serde_json::Value;

use crate::FfiAdapter;

/// 内置随包 FFI 版本号（构建期由 `EUI_FFI_VERSION` 注入，未注入时 `"unknown"`）。
pub fn builtin_version() -> &'static str {
    match option_env!("EUI_FFI_VERSION") {
        Some(value) if !value.trim().is_empty() => value.trim(),
        _ => "unknown",
    }
}

/// 把事件值转字符串（对齐 Python `str(e_value)`，dict 用 pretty JSON）。
fn event_value_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => "null".to_string(),
        Value::Array(_) | Value::Object(_) => serde_json::to_string_pretty(v).unwrap_or_default(),
    }
}

/// 覆盖 `instance_name`（仅不一致时重建，避免无谓重格式化）。
fn ensure_instance_name(toml: &str, name: &str) -> Result<String, CoreError> {
    let mut doc: toml_edit::DocumentMut = toml
        .parse()
        .map_err(|e| CoreError::ProfileInvalid(format!("toml parse: {e}")))?;
    let current = doc
        .get("instance_name")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if current == name {
        return Ok(toml.to_string());
    }
    if !current.is_empty() && current != "default" {
        tracing::warn!("配置中的instance_name参数和实际指定值不一致，已覆盖为指定值【{name}】");
    }
    doc["instance_name"] = toml_edit::value(name);
    Ok(doc.to_string())
}

/// 生成随机临时实例名（对齐 `_peer_check_` 前缀 + 8 位随机）。
fn random_string(len: usize) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    use rand::Rng;
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect()
}

/// FFI `get_peers` 映射：委托 `eui-et` 统一映射（`ffi_adapter.get_peers` 不填充 `proxy_info`）。
fn ffi_peers(instance_info: &Value, opts: &PeerQuery) -> Vec<PeerView> {
    mapping::peers_from_collect_info(instance_info, opts)
}

impl EtAdapter for FfiAdapter {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Ffi
    }

    fn supports_multi_instance(&self) -> bool {
        // 随包 FFI 内核（2.7.1+）支持 Android 共享虚拟网卡多实例。
        true
    }

    fn tun(&self) -> Option<&dyn TunFdInjection> {
        Some(self)
    }

    fn get_version(&self) -> Result<String, CoreError> {
        // 对齐 `_FFI_LIB_VERSION`（打包脚本通过 `EUI_FFI_VERSION` 构建期注入，未注入时为 "unknown"）。
        Ok(builtin_version().to_string())
    }

    fn start_network(&self, toml_path: &Path, instance: &InstanceId) -> Result<(), CoreError> {
        let raw = std::fs::read_to_string(toml_path)?;
        self.start_network_content(&raw, instance)
    }

    fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
        tracing::info!("stop_network {}", instance.profile());
        let all = self.collect_network_infos_raw()?;
        let keep: Vec<String> = all
            .keys()
            .filter(|k| k.as_str() != instance.profile())
            .cloned()
            .collect();
        self.retain_network_instance(&keep)?;
        let mut st = self
            .state
            .lock()
            .map_err(|_| CoreError::FfiCallFailed("state lock poisoned".into()))?;
        st.instances.remove(instance.profile());
        Ok(())
    }

    fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
        let st = self
            .state
            .lock()
            .map_err(|_| CoreError::FfiCallFailed("state lock poisoned".into()))?;
        Ok(st.instances.contains(instance.profile()))
    }

    fn get_peers(
        &self,
        instance: &InstanceId,
        opts: PeerQuery,
    ) -> Result<Vec<PeerView>, CoreError> {
        let raw = self.collect_network_infos()?;
        let info = raw.get(instance.profile()).cloned().unwrap_or(Value::Null);
        Ok(ffi_peers(&info, &opts))
    }

    fn check_peers(
        &self,
        uris: Vec<String>,
        max_wait: Duration,
    ) -> Result<PeerCheckResult, CoreError> {
        check_peers_with_name(
            self,
            &format!("_peer_check_{}", random_string(8)),
            &uris,
            max_wait,
            Duration::from_secs(3),
        )
    }

    fn change_log_level(&self, _level: LogLevel) -> Result<(), CoreError> {
        // FFI 模式不支持改变日志级别（对齐 `ffi_adapter.change_log_level`）。
        tracing::debug!("FFI 模式不支持调整内核日志级别，已忽略请求");
        Ok(())
    }

    fn get_logs(&self, _query: LogQuery) -> Result<LogPage, CoreError> {
        let raw = self.collect_network_infos_raw()?;
        let mut events: Vec<String> = Vec::new();
        for info in raw.values() {
            let inst_events = info["events"]
                .as_array()
                .map(|a| a.as_slice())
                .unwrap_or(&[]);
            for item in inst_events {
                let s = item.as_str().unwrap_or("");
                let ev: Value = serde_json::from_str(s).unwrap_or(Value::Null);
                let time = ev["time"].as_str().unwrap_or("");
                let mut msg: String = time.chars().skip(11).take(11).collect();
                if let Some(event) = ev["event"].as_object() {
                    for (k, v) in event {
                        msg.push_str(&format!(" {k} {}", event_value_str(v)));
                    }
                }
                events.insert(0, msg);
            }
            if let Some(err) = info["error_msg"].as_str() {
                if !err.is_empty() {
                    events.insert(0, format!("Error: {err}"));
                }
            }
        }
        let lines = if events.is_empty() {
            String::new()
        } else {
            format!("{}\n", events.join("\n"))
        };
        Ok(LogPage {
            lines,
            offset: 0,
            appending: false,
        })
    }
}

impl TunFdInjection for FfiAdapter {
    fn set_tun_fd_all(&self, fd: std::os::raw::c_int) -> Result<(), CoreError> {
        let st = self
            .state
            .lock()
            .map_err(|_| CoreError::FfiCallFailed("state lock poisoned".into()))?;
        let instances: Vec<String> = {
            let mut v: Vec<String> = st.instances.iter().cloned().collect();
            v.sort();
            v
        };
        drop(st);
        let mut errors: Vec<String> = Vec::new();
        for name in instances {
            if let Err(e) = self.set_tun_fd(&name, fd) {
                tracing::warn!("set_tun_fd_all failed for {name}: {e}");
                errors.push(format!("{name}: {e}"));
            }
        }
        if errors.is_empty() {
            Ok(())
        } else {
            Err(CoreError::FfiCallFailed(format!(
                "failed to bind shared TUN fd: {}",
                errors.join("; ")
            )))
        }
    }

    fn detach_tun_fd_all(&self) -> Result<(), CoreError> {
        let st = self
            .state
            .lock()
            .map_err(|_| CoreError::FfiCallFailed("state lock poisoned".into()))?;
        let instances: Vec<String> = {
            let mut v: Vec<String> = st.instances.iter().cloned().collect();
            v.sort();
            v
        };
        drop(st);
        for name in instances {
            if let Err(e) = self.set_tun_fd(&name, 0) {
                tracing::warn!("detach_tun_fd_all failed for {name}: {e}");
            }
        }
        Ok(())
    }
}

impl FfiAdapter {
    /// 以调用方预处理后的 TOML 文本启动实例（Android 侧会注入设备名/hostname 等覆盖项）。
    pub fn start_network_content(
        &self,
        raw_toml: &str,
        instance: &InstanceId,
    ) -> Result<(), CoreError> {
        tracing::info!("start_network {}", instance.profile());
        let toml_str = ensure_instance_name(raw_toml, instance.profile())?;
        if let Err(e) = self.parse_config(&toml_str) {
            tracing::error!("start_network failed: {e}");
            return Err(e);
        }
        if let Err(e) = self.run_network_instance(&toml_str) {
            tracing::error!("start_network failed: {e}");
            let cleanup = self.retain_network_instance(&[]);
            if let Err(cleanup_err) = cleanup {
                tracing::warn!("cleanup failed instance failed: {cleanup_err}");
            }
            return Err(e);
        }
        self.invalidate_cache();
        self.state
            .lock()
            .map_err(|_| CoreError::FfiCallFailed("state lock poisoned".into()))?
            .instances
            .insert(instance.profile().to_string());
        tracing::info!("Instance '{}' started via FFI", instance.profile());
        Ok(())
    }

    /// 供测试与可控轮询场景使用（生产默认 `poll_interval=3s` 对齐 Python `time.sleep(3)`）。
    pub fn check_peers_with_timing(
        &self,
        uris: Vec<String>,
        max_wait: Duration,
        poll_interval: Duration,
    ) -> Result<PeerCheckResult, CoreError> {
        let random_name = format!("_peer_check_{}", random_string(8));
        check_peers_with_name(self, &random_name, &uris, max_wait, poll_interval)
    }
}

struct TempRetainGuard<'a> {
    adapter: &'a FfiAdapter,
    temp_name: String,
}

impl Drop for TempRetainGuard<'_> {
    fn drop(&mut self) {
        // Python `finally: all_names = _list_all_instance_names(); keep = [n != random_name]; retain(keep)`
        if let Ok(all) = self.adapter.collect_network_infos_raw() {
            let keep: Vec<String> = all
                .keys()
                .filter(|k| k.as_str() != self.temp_name)
                .cloned()
                .collect();
            let _ = self.adapter.retain_network_instance(&keep);
        }
        self.adapter.invalidate_cache();
    }
}

fn check_peers_with_name(
    adapter: &FfiAdapter,
    random_name: &str,
    uris: &[String],
    max_wait: Duration,
    poll_interval: Duration,
) -> Result<PeerCheckResult, CoreError> {
    let peers_toml: String = uris
        .iter()
        .map(|u| format!("[[peer]]\nuri = \"{u}\""))
        .collect::<Vec<_>>()
        .join("\n");
    let toml_config = format!(
        "instance_name = \"{random_name}\"\nnetwork_name = \"{random_name}\"\nnetwork_secret = \"{random_name}\"\nno_listener = true\nprivate_mode = true\n{peers_toml}\n"
    );

    if adapter.parse_config(&toml_config).is_err() {
        tracing::warn!("check_peers: parse_config failed for temp instance {random_name}");
        return Ok(PeerCheckResult {
            success: BTreeMap::new(),
            fail: uris.to_vec(),
        });
    }

    // Python `try:` 覆盖 `run_network_instance` 与轮询全过程，finally 必定执行 retain。
    let _guard = TempRetainGuard {
        adapter,
        temp_name: random_name.to_string(),
    };

    if adapter.run_network_instance(&toml_config).is_err() {
        tracing::warn!("check_peers: run_network_instance failed for temp instance {random_name}");
        return Ok(PeerCheckResult {
            success: BTreeMap::new(),
            fail: uris.to_vec(),
        });
    }

    let mut success: BTreeMap<String, PeerReach> = BTreeMap::new();
    let mut fail: Vec<String> = uris.to_vec();
    let start = std::time::Instant::now();

    while start.elapsed() < max_wait {
        let sleep_for = poll_interval.min(max_wait.saturating_sub(start.elapsed()));
        if !sleep_for.is_zero() {
            std::thread::sleep(sleep_for);
        }
        let raw = adapter.collect_network_infos_raw()?;
        let info = raw.get(random_name).cloned().unwrap_or(Value::Null);
        let pairs = info["peer_route_pairs"]
            .as_array()
            .map(|a| a.as_slice())
            .unwrap_or(&[]);
        for pair in pairs {
            let route = &pair["route"];
            let peer = &pair["peer"];
            let conns = peer["conns"]
                .as_array()
                .map(|a| a.as_slice())
                .unwrap_or(&[]);
            let Some(c0) = conns.first() else { continue };
            let uri = c0["tunnel"]["remote_addr"]["url"].as_str().unwrap_or("");
            if uri.is_empty() || !fail.iter().any(|u| u == uri) {
                continue;
            }
            let latency_us = c0["stats"]
                .get("latency_us")
                .and_then(mapping::value_as_f64)
                .unwrap_or(0.0);
            let latency = ((latency_us / 1000.0).floor() as u64).max(1);
            let avoid_relay = route["feature_flag"]["avoid_relay_data"]
                .as_bool()
                .unwrap_or(true);
            let relay = !avoid_relay;
            let dynamic = uri.to_lowercase().starts_with("txt");
            fail.retain(|u| u != uri);
            success.insert(
                uri.to_string(),
                PeerReach {
                    relay,
                    hostname: route["hostname"].as_str().unwrap_or("").to_string(),
                    uri: uri.to_string(),
                    latency,
                    dynamic,
                },
            );
        }
        if fail.is_empty() || start.elapsed() >= max_wait {
            break;
        }
    }

    Ok(PeerCheckResult { success, fail })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_instance_name_override() {
        let toml = "instance_name = \"default\"\nnetwork_name = \"x\"\n";
        let out = ensure_instance_name(toml, "a.toml").unwrap();
        assert!(out.contains("instance_name = \"a.toml\""));

        // 一致时不重建。
        let same = ensure_instance_name(toml, "default").unwrap();
        assert_eq!(same, toml);
    }

    #[test]
    fn local_node_mapping() {
        let info = serde_json::json!({
            "my_node_info": {
                "hostname": "node-a",
                "version": "2.7.0",
                "peer_id": 42,
                "virtual_ipv4": { "address": { "addr": 167772161 }, "network_length": 24 },
                "stun_info": { "udp_nat_type": 3 }
            },
            "peer_route_pairs": []
        });
        let views = ffi_peers(&info, &PeerQuery::default());
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].ipv4, "10.0.0.1");
        assert_eq!(views[0].cidr, "10.0.0.1/24");
        assert_eq!(views[0].cost, "Local");
        assert_eq!(views[0].nat_type, "FullCone");
        assert_eq!(views[0].id, "42");
    }

    #[test]
    fn peer_mapping_no_peer_uses_defaults() {
        let info = serde_json::json!({
            "peer_route_pairs": [
                {
                    "route": {
                        "peer_id": 7,
                        "cost": 1,
                        "ipv4_addr": { "address": { "addr": 167772162 }, "network_length": 24 },
                        "hostname": "peer-b",
                        "version": "2.6.4",
                        "stun_info": { "udp_nat_type": 6 }
                    },
                    "peer": null
                }
            ]
        });
        let views = ffi_peers(&info, &PeerQuery::default());
        assert_eq!(views.len(), 1);
        assert_eq!(views[0].cost, "p2p");
        assert_eq!(views[0].loss_rate, "0.0%");
        assert_eq!(views[0].rx_bytes, "0 B");
        assert_eq!(views[0].tunnel_proto, "");
    }

    #[test]
    fn start_network_content_overrides_instance_name_and_records_instance() {
        let lib_path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../target/debug")
            .join(if cfg!(windows) {
                "mock_easytier_ffi.dll"
            } else if cfg!(target_os = "macos") {
                "libmock_easytier_ffi.dylib"
            } else {
                "libmock_easytier_ffi.so"
            });
        if !lib_path.exists() {
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
            let manifest =
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../Cargo.toml");
            let st = std::process::Command::new(cargo)
                .args(["build", "--manifest-path"])
                .arg(manifest)
                .args(["-p", "mock-easytier-ffi", "--offline"])
                .status()
                .unwrap();
            assert!(st.success());
        }
        let adapter = FfiAdapter::load(&lib_path).unwrap();
        let id = InstanceId::from_profile("android-a.toml").unwrap();
        adapter
            .start_network_content("instance_name = \"ignored\"\nhostname = \"Phone\"\n", &id)
            .unwrap();
        assert!(adapter.status(&id).unwrap());
        assert!(adapter
            .collect_network_infos_raw()
            .unwrap()
            .contains_key("android-a.toml"));
        adapter.stop_network(&id).unwrap();
    }
}
