//! mock cdylib：提供 EasyTier FFI 必需/可选符号及可控行为，供 `eui-et-ffi` 与 `eui-core-host` 测试。
//!
//! 行为约定（便于测试隔离，无需全局环境变量）：
//! - 默认始终维护 `default` 实例（`tun0` / `node-a`）；`run_network_instance` 加入实例，`retain_network_instance` 收敛实例集合。
//! - `instance_name` 含 `fail_start` 时 `run_network_instance` 返回 1；TOML 含 `parse_fail` / `run_fail` / `mock_panic` 触发对应错误/panic。
//! - `check_peers` 临时实例根据 `[[peer]] uri` 合成 `peer_route_pairs`（URI 含 `unreach` 的不产生路由，模拟不可达）。
//! - 导出 `mock_alloc_count` / `mock_free_count` / `mock_collect_count` / `mock_retain_count` 供测试校验 `free_string` 所有权与缓存命中。

#![allow(clippy::missing_safety_doc)]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::sync::{Mutex, OnceLock};

#[repr(C)]
pub struct KeyValuePair {
    pub key: *mut c_void,
    pub value: *mut c_void,
}

struct MockState {
    active_names: BTreeSet<String>,
    instance_uris: BTreeMap<String, Vec<String>>,
    error_msg: String,
    alloc_count: usize,
    free_count: usize,
    collect_count: usize,
    retain_count: usize,
    tun_fd_count: usize,
}

fn state() -> &'static Mutex<MockState> {
    static S: OnceLock<Mutex<MockState>> = OnceLock::new();
    S.get_or_init(|| {
        let mut active = BTreeSet::new();
        active.insert("default".to_string());
        Mutex::new(MockState {
            active_names: active,
            instance_uris: BTreeMap::new(),
            error_msg: "mock error".to_string(),
            alloc_count: 0,
            free_count: 0,
            collect_count: 0,
            retain_count: 0,
            tun_fd_count: 0,
        })
    })
}

fn default_json() -> String {
    serde_json::json!({
        "dev_name": "tun0",
        "running": true,
        "routes": [],
        "peers": [],
        "peer_route_pairs": [],
        "events": [],
        "my_node_info": {"hostname": "node-a", "version": "2.7.0"}
    })
    .to_string()
}

fn instance_json(name: &str, uris: &[String]) -> String {
    if name == "default" {
        return default_json();
    }
    let pairs: Vec<serde_json::Value> = uris
        .iter()
        .filter(|u| !u.contains("unreach"))
        .enumerate()
        .map(|(i, u)| {
            let pid = 9000 + i as i64;
            let ip_int: i64 = (10 << 24) | (99 << 16) | ((i as i64 % 250) + 1);
            serde_json::json!({
                "route": {
                    "peer_id": pid,
                    "next_hop_peer_id": pid,
                    "cost": 1,
                    "ipv4_addr": { "address": { "addr": ip_int }, "network_length": 24 },
                    "hostname": format!("ffi-peer-{i}"),
                    "version": "2.7.0",
                    "proxy_cidrs": [],
                    "stun_info": { "udp_nat_type": 1 }
                },
                "peer": {
                    "peer_id": pid,
                    "conns": [{
                        "conn_id": format!("mc{i}"),
                        "tunnel": { "tunnel_type": "tcp", "remote_addr": { "url": u } },
                        "stats": { "latency_us": 15500, "rx_bytes": 1024, "tx_bytes": 2048 },
                        "loss_rate": 0.0
                    }]
                }
            })
        })
        .collect();
    serde_json::json!({
        "dev_name": "tun-mock",
        "running": true,
        "routes": [],
        "peers": [],
        "peer_route_pairs": pairs,
        "events": [],
        "my_node_info": {
            "hostname": name,
            "version": "2.7.0",
            "peer_id": 1001,
            "virtual_ipv4": { "address": { "addr": (10 << 24) | (99 << 16) | 1 }, "network_length": 24 }
        }
    })
    .to_string()
}

fn read_cstr(p: *const c_char) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned()
}

fn extract_quoted_field(toml: &str, key: &str) -> Option<String> {
    for line in toml.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix(key) {
            let rest = rest.trim_start();
            if let Some(val) = rest.strip_prefix('=') {
                let v = val.trim().trim_matches('"');
                return Some(v.to_string());
            }
        }
    }
    None
}

#[no_mangle]
pub unsafe extern "C-unwind" fn parse_config(config: *const c_char) -> c_int {
    let s = read_cstr(config);
    if s.contains("mock_panic") || s.contains("parse_panic") {
        panic!("mock parse_config intentional panic");
    }
    if s.contains("parse_fail") {
        let mut st = state().lock().unwrap();
        st.error_msg = "mock parse_config rejected".to_string();
        return 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C-unwind" fn run_network_instance(config: *const c_char) -> c_int {
    let s = read_cstr(config);
    if s.contains("run_panic") {
        panic!("mock run_network_instance intentional panic");
    }
    if s.contains("run_fail") || s.contains("fail_start") {
        let mut st = state().lock().unwrap();
        st.error_msg = "mock run_network_instance failed".to_string();
        return 1;
    }
    let name = extract_quoted_field(&s, "instance_name").unwrap_or_else(|| "default".to_string());
    let mut uris = Vec::new();
    for line in s.lines() {
        if let Some(rest) = line.trim().strip_prefix("uri") {
            if let Some(val) = rest.trim_start().strip_prefix('=') {
                uris.push(val.trim().trim_matches('"').to_string());
            }
        }
    }
    let mut st = state().lock().unwrap();
    st.active_names.insert(name.clone());
    st.instance_uris.insert(name, uris);
    0
}

#[no_mangle]
pub unsafe extern "C-unwind" fn retain_network_instance(
    names: *const *const c_char,
    len: usize,
) -> c_int {
    let mut keep = BTreeSet::new();
    for i in 0..len {
        if names.is_null() {
            break;
        }
        let p = *names.add(i);
        keep.insert(read_cstr(p));
    }
    let mut st = state().lock().unwrap();
    st.active_names.retain(|n| keep.contains(n));
    st.retain_count += 1;
    0
}

#[no_mangle]
pub unsafe extern "C-unwind" fn collect_network_infos(arr: *mut KeyValuePair, len: usize) -> c_int {
    if arr.is_null() || len == 0 {
        return 1;
    }
    let mut st = state().lock().unwrap();
    st.collect_count += 1;
    let snapshot: Vec<(String, Vec<String>)> = st
        .active_names
        .iter()
        .map(|n| {
            let uris = st.instance_uris.get(n).cloned().unwrap_or_default();
            (n.clone(), uris)
        })
        .collect();
    drop(st);

    let take_count = snapshot.len().min(len);
    for (i, (name, uris)) in snapshot.into_iter().take(take_count).enumerate() {
        let value = CString::new(instance_json(&name, &uris))
            .unwrap()
            .into_raw() as *mut c_void;
        let key = CString::new(name).unwrap().into_raw() as *mut c_void;
        let mut st = state().lock().unwrap();
        st.alloc_count += 2;
        drop(st);
        unsafe {
            (*arr.add(i)).key = key;
            (*arr.add(i)).value = value;
        }
    }
    take_count as c_int
}

#[no_mangle]
pub unsafe extern "C-unwind" fn set_tun_fd(instance: *const c_char, fd: c_int) -> c_int {
    let name = read_cstr(instance);
    let mut st = state().lock().unwrap();
    st.tun_fd_count += 1;
    if fd == -999 {
        st.error_msg = format!("mock set_tun_fd rejected for {name}");
        return 1;
    }
    0
}

#[no_mangle]
pub unsafe extern "C-unwind" fn get_error_msg(out: *mut *mut c_char) {
    if out.is_null() {
        return;
    }
    let mut st = state().lock().unwrap();
    let msg = CString::new(st.error_msg.clone()).unwrap().into_raw();
    st.alloc_count += 1;
    unsafe {
        *out = msg;
    }
}

#[no_mangle]
pub unsafe extern "C-unwind" fn free_string(ptr: *mut c_void) {
    if ptr.is_null() {
        return;
    }
    unsafe {
        let _ = CString::from_raw(ptr as *mut c_char);
    }
    if let Ok(mut st) = state().lock() {
        st.free_count += 1;
    }
}

#[no_mangle]
pub unsafe extern "C-unwind" fn call_json_rpc(
    _service: *const c_char,
    method: *const c_char,
    _domain: *const c_char,
    _payload: *const c_char,
    out: *mut *mut c_char,
) -> c_int {
    let m = read_cstr(method);
    if m == "panic_rpc" {
        panic!("mock call_json_rpc intentional panic");
    }
    if m == "fail_rpc" {
        let mut st = state().lock().unwrap();
        st.error_msg = "mock call_json_rpc failed".to_string();
        return 1;
    }
    if !out.is_null() {
        let resp = CString::new("{\"ok\":true}").unwrap().into_raw();
        if let Ok(mut st) = state().lock() {
            st.alloc_count += 1;
        }
        unsafe {
            *out = resp;
        }
    }
    0
}

// ── 测试观测计数器（非 ET 契约符号，测试用 libloading 读取） ──

#[no_mangle]
pub extern "C" fn mock_alloc_count() -> usize {
    state().lock().map(|s| s.alloc_count).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn mock_free_count() -> usize {
    state().lock().map(|s| s.free_count).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn mock_collect_count() -> usize {
    state().lock().map(|s| s.collect_count).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn mock_retain_count() -> usize {
    state().lock().map(|s| s.retain_count).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn mock_tun_fd_count() -> usize {
    state().lock().map(|s| s.tun_fd_count).unwrap_or(0)
}

#[no_mangle]
pub unsafe extern "C" fn mock_has_instance(name: *const c_char) -> c_int {
    let key = read_cstr(name);
    match state().lock() {
        Ok(st) if st.active_names.contains(&key) => 1,
        _ => 0,
    }
}

#[no_mangle]
pub extern "C" fn mock_active_count() -> usize {
    state().lock().map(|s| s.active_names.len()).unwrap_or(0)
}

#[no_mangle]
pub extern "C" fn mock_reset_state() {
    if let Ok(mut st) = state().lock() {
        st.active_names.clear();
        st.active_names.insert("default".to_string());
        st.instance_uris.clear();
        st.error_msg = "mock error".to_string();
        st.alloc_count = 0;
        st.free_count = 0;
        st.collect_count = 0;
        st.retain_count = 0;
        st.tun_fd_count = 0;
    }
}
