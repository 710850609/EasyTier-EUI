//! Android FFI 适配器包装：在基础 `FfiAdapter` 之上补齐
//! - 运行实例配置元数据（MTU/魔法 DNS/手动路由）
//! - 多实例共享虚拟网卡聚合与重建（`startVpn`/`stopVpn`）
//! - 周期监控线程（路由/地址变化同步 VPN + 周期通知）
//! - JNI 通知桥（由 `JniAndroidBridge` 实现，单测用内存记录器）

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::{EtAdapter, TunFdInjection};
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use eui_et::CoreBackend;
use eui_et_ffi::FfiAdapter;
use serde_json::Value;

use crate::vpn::{
    aggregate_vpn_info, android_toml_overrides, build_aggregate_notification,
    build_single_notification, needs_device_name, route_info_for, vpn_payload_json, InstanceMeta,
    RouteInfo,
};

/// Kotlin 侧 VPN/通知回调桥。实现需线程安全，可在监控线程中调用。
pub trait VpnBridge: Send + Sync {
    fn start_vpn(&self, payload_json: &str);
    fn stop_vpn(&self, stop_network: bool);
    /// 仅关闭 VPN 虚拟网卡，保留普通前台通知服务（例如仍有 no_tun 实例运行）。
    fn stop_vpn_interface(&self);
    fn show_notification(&self, instance_name: &str, title: &str, text: &str);
    /// Kotlin `EasyTierManager.getDeviceName()`（配置 hostname 为空时覆盖）。
    fn get_device_name(&self) -> Option<String> {
        None
    }
    fn is_chinese(&self) -> bool {
        false
    }
}

struct MonitorHandle {
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl Drop for MonitorHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(join) = self.join.take() {
            let _ = join.join();
        }
    }
}

#[derive(PartialEq, Eq)]
struct MonitorSnapshot {
    virtual_ipv4: String,
    virtual_ipv6: String,
    routes: Vec<String>,
    dns_servers: Vec<String>,
}

struct AndroidState {
    inner: Arc<FfiAdapter>,
    instances: Mutex<BTreeSet<String>>,
    metas: Mutex<BTreeMap<String, InstanceMeta>>,
    start_times: Mutex<BTreeMap<String, Instant>>,
    monitors: Mutex<BTreeMap<String, MonitorHandle>>,
    last_signature: Mutex<Option<String>>,
    vpn_sync_lock: Mutex<()>,
    bridge: Arc<dyn VpnBridge>,
    monitor_missing_wait: Duration,
    monitor_interval: Duration,
    notification_interval: Duration,
}

impl AndroidState {
    fn active_instances(&self) -> Vec<String> {
        self.instances
            .lock()
            .map(|set| set.iter().cloned().collect())
            .unwrap_or_default()
    }

    fn is_active(&self, name: &str) -> bool {
        self.instances
            .lock()
            .map(|set| set.contains(name))
            .unwrap_or(false)
    }

    fn meta(&self, name: &str) -> InstanceMeta {
        self.metas
            .lock()
            .map(|m| m.get(name).cloned().unwrap_or_default())
            .unwrap_or_default()
    }

    fn min_uptime_seconds(&self, instances: &[String]) -> Option<u64> {
        let times = self.start_times.lock().ok()?;
        let min = instances
            .iter()
            .filter_map(|name| times.get(name).copied())
            .min()?;
        Some(min.elapsed().as_secs())
    }

    /// 过滤出需要 Android 共享虚拟网卡的实例（排除 `flags.no_tun = true`）。
    fn tun_instances(&self, instances: &[String]) -> Vec<String> {
        let metas = self.metas.lock().map(|m| m.clone()).unwrap_or_default();
        instances
            .iter()
            .filter(|name| {
                !metas
                    .get(name.as_str())
                    .map(|meta| meta.no_tun)
                    .unwrap_or(false)
            })
            .cloned()
            .collect()
    }

    /// 聚合全部运行实例并重建 Android 共享虚拟网卡（对齐 `_kotlin_sync_vpn`）。
    fn sync_vpn(&self) {
        let Ok(_guard) = self.vpn_sync_lock.lock() else {
            return;
        };
        let instances = self.active_instances();
        if instances.is_empty() {
            if let Ok(mut sig) = self.last_signature.lock() {
                *sig = None;
            }
            self.bridge.stop_vpn(false);
            return;
        }
        let tun_instances = self.tun_instances(&instances);
        if tun_instances.is_empty() {
            tracing::debug!("vpn sync skipped: no_tun enabled for all instances {instances:?}");
            let had_vpn = self
                .last_signature
                .lock()
                .map(|mut sig| sig.take().is_some())
                .unwrap_or(false);
            if had_vpn {
                self.bridge.stop_vpn_interface();
                // 保留并刷新 no_tun 实例的前台通知。
                let raw = self.inner.collect_network_infos_raw().unwrap_or_default();
                let first = instances.first().cloned().unwrap_or_default();
                self.notify(&first, &raw);
            }
            return;
        }
        let metas = self.metas.lock().map(|m| m.clone()).unwrap_or_default();
        let raw = self.inner.collect_network_infos_raw().unwrap_or_default();
        let agg = aggregate_vpn_info(&tun_instances, &metas, &raw);
        if agg.ipv4_list.is_empty() {
            tracing::debug!("vpn sync skipped: no ipv4 ready for {tun_instances:?}");
            return;
        }
        let signature = serde_json::json!({
            "ipv4": agg.ipv4_list,
            "ipv6": agg.ipv6_list,
            "routes": agg.routes,
            "dns": agg.dns_servers,
            "mtu": agg.mtu,
            "instances": tun_instances,
        })
        .to_string();
        {
            let Ok(mut last) = self.last_signature.lock() else {
                return;
            };
            if last.as_deref() == Some(signature.as_str()) {
                return;
            }
            *last = Some(signature);
        }
        let is_chinese = self.bridge.is_chinese();
        let uptime = self.min_uptime_seconds(&tun_instances);
        let (title, mut text) =
            build_aggregate_notification(&tun_instances, &agg, uptime, is_chinese);
        if !agg.conflicts.is_empty() {
            tracing::warn!("vpn sync with subnet conflicts: {:?}", agg.conflicts);
            let list = agg
                .conflicts
                .iter()
                .map(|(a, b)| format!("{a}~{b}"))
                .collect::<Vec<_>>()
                .join(", ");
            let conflict_text = format!("网段冲突: {list}");
            text = if text.is_empty() {
                conflict_text
            } else {
                format!("{text} | {conflict_text}")
            };
        }
        let payload = vpn_payload_json(&agg, &title, &text, &tun_instances);
        self.bridge.start_vpn(&payload);
        tracing::info!(
            "synced Android VPN for {} instances: ipv4={:?}",
            tun_instances.len(),
            agg.ipv4_list
        );
    }

    /// 周期通知（对齐 `_kotlin_notification`）。
    fn notify(&self, name: &str, raw: &BTreeMap<String, Value>) {
        let instances = self.active_instances();
        let is_chinese = self.bridge.is_chinese();
        let (title, text) = if instances.len() > 1 {
            let metas = self.metas.lock().map(|m| m.clone()).unwrap_or_default();
            let agg = aggregate_vpn_info(&instances, &metas, raw);
            let uptime = self.min_uptime_seconds(&instances);
            build_aggregate_notification(&instances, &agg, uptime, is_chinese)
        } else {
            let meta = self.meta(name);
            let info = route_info_for(&meta, raw.get(name).unwrap_or(&Value::Null));
            let uptime = self
                .start_times
                .lock()
                .ok()
                .and_then(|t| t.get(name).map(|at| at.elapsed().as_secs()));
            build_single_notification(name, &info, uptime, is_chinese)
        };
        self.bridge.show_notification(name, &title, &text);
    }
}

/// FFI 适配器的 Android 包装（`EtFacade` 直接持有本类型）。
pub struct AndroidFfiAdapter {
    state: Arc<AndroidState>,
    tun: AndroidTunInjector,
}

/// 仅向非 `no_tun` 实例注入/解绑共享 TUN fd，避免污染 no_tun 实例。
struct AndroidTunInjector {
    state: Arc<AndroidState>,
}

impl TunFdInjection for AndroidTunInjector {
    fn set_tun_fd_all(&self, fd: std::os::raw::c_int) -> Result<(), CoreError> {
        let instances = self.state.tun_instances(&self.state.active_instances());
        let mut errors: Vec<String> = Vec::new();
        for name in instances {
            if let Err(e) = self.state.inner.set_tun_fd(&name, fd) {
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
        let instances = self.state.tun_instances(&self.state.active_instances());
        for name in instances {
            if let Err(e) = self.state.inner.set_tun_fd(&name, 0) {
                tracing::warn!("detach_tun_fd_all failed for {name}: {e}");
            }
        }
        Ok(())
    }
}

fn interruptible_sleep(total: Duration, stop: &AtomicBool) {
    let step = Duration::from_millis(25);
    let mut remaining = total;
    while !remaining.is_zero() && !stop.load(Ordering::SeqCst) {
        let chunk = remaining.min(step);
        std::thread::sleep(chunk);
        remaining = remaining.saturating_sub(chunk);
    }
}

fn monitor_loop(state: Arc<AndroidState>, name: String, stop: Arc<AtomicBool>) {
    tracing::info!("Monitor loop started for {name}");
    let mut cached: Option<MonitorSnapshot> = None;
    let mut last_notify: Option<Instant> = None;
    while !stop.load(Ordering::SeqCst) && state.is_active(&name) {
        let meta = state.meta(&name);
        let raw = state.inner.collect_network_infos_raw().unwrap_or_default();
        let info = raw.get(&name).cloned().unwrap_or(Value::Null);
        let route = route_info_for(&meta, &info);
        if route.virtual_ipv4.is_empty() {
            interruptible_sleep(state.monitor_missing_wait, &stop);
            continue;
        }
        let snapshot = MonitorSnapshot {
            virtual_ipv4: route.virtual_ipv4.clone(),
            virtual_ipv6: route.virtual_ipv6.clone(),
            routes: route.routes.clone(),
            dns_servers: route.dns_servers.clone(),
        };
        if cached.as_ref() != Some(&snapshot) {
            cached = Some(snapshot);
            if let Ok(mut times) = state.start_times.lock() {
                times.insert(name.clone(), Instant::now());
            }
            state.sync_vpn();
            last_notify = None;
        }
        let should_notify = last_notify
            .map(|t| t.elapsed() >= state.notification_interval)
            .unwrap_or(true);
        if should_notify {
            last_notify = Some(Instant::now());
            state.notify(&name, &raw);
        }
        interruptible_sleep(state.monitor_interval, &stop);
    }
    tracing::info!("Monitor loop ended for {name}");
}

impl AndroidFfiAdapter {
    pub fn new(inner: FfiAdapter, bridge: Arc<dyn VpnBridge>) -> Self {
        Self::new_with_timing(
            inner,
            bridge,
            Duration::from_millis(2500),
            Duration::from_secs(5),
            Duration::from_secs(60),
        )
    }

    pub fn new_with_timing(
        inner: FfiAdapter,
        bridge: Arc<dyn VpnBridge>,
        monitor_missing_wait: Duration,
        monitor_interval: Duration,
        notification_interval: Duration,
    ) -> Self {
        let state = Arc::new(AndroidState {
            inner: Arc::new(inner),
            instances: Mutex::new(BTreeSet::new()),
            metas: Mutex::new(BTreeMap::new()),
            start_times: Mutex::new(BTreeMap::new()),
            monitors: Mutex::new(BTreeMap::new()),
            last_signature: Mutex::new(None),
            vpn_sync_lock: Mutex::new(()),
            bridge,
            monitor_missing_wait,
            monitor_interval,
            notification_interval,
        });
        Self {
            tun: AndroidTunInjector {
                state: Arc::clone(&state),
            },
            state,
        }
    }

    fn start_monitor(&self, name: &str) {
        if self
            .state
            .monitors
            .lock()
            .map(|m| m.contains_key(name))
            .unwrap_or(false)
        {
            tracing::warn!("Monitor already running for {name}");
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let state = Arc::clone(&self.state);
        let thread_name = name.to_string();
        let thread_stop = Arc::clone(&stop);
        let join = std::thread::Builder::new()
            .name(format!("et-monitor-{name}"))
            .spawn(move || monitor_loop(state, thread_name, thread_stop))
            .ok();
        if let Some(join) = join {
            let old = self
                .state
                .monitors
                .lock()
                .map(|mut m| {
                    m.insert(
                        name.to_string(),
                        MonitorHandle {
                            stop,
                            join: Some(join),
                        },
                    )
                })
                .unwrap_or(None);
            drop(old);
            tracing::info!("Monitor started for {name}");
        }
    }

    fn stop_monitor(&self, name: &str) {
        let old = self
            .state
            .monitors
            .lock()
            .map(|mut m| m.remove(name))
            .unwrap_or(None);
        if old.is_some() {
            tracing::info!("Stopping monitor for {name}");
        }
        drop(old);
    }

    /// 供测试检查清理状态。
    #[cfg(test)]
    pub(crate) fn monitor_count(&self) -> usize {
        self.state.monitors.lock().map(|m| m.len()).unwrap_or(0)
    }

    #[cfg(test)]
    pub(crate) fn tracked_instance_count(&self) -> usize {
        self.state.instances.lock().map(|s| s.len()).unwrap_or(0)
    }
}

impl EtAdapter for AndroidFfiAdapter {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Ffi
    }

    fn supports_multi_instance(&self) -> bool {
        true
    }

    fn tun(&self) -> Option<&dyn TunFdInjection> {
        Some(&self.tun)
    }

    fn get_version(&self) -> Result<String, CoreError> {
        self.state.inner.get_version()
    }

    fn start_network(&self, toml_path: &Path, instance: &InstanceId) -> Result<(), CoreError> {
        let raw_toml = std::fs::read_to_string(toml_path)?;
        let meta = InstanceMeta::from_toml(&raw_toml);
        // 对齐 Python FFI：Android 下 hostname 为空时从 Kotlin 取设备名写入运行配置。
        let device_name = if needs_device_name(&raw_toml) {
            self.state.bridge.get_device_name()
        } else {
            None
        };
        let prepared = android_toml_overrides(&raw_toml, device_name.as_deref());
        self.state
            .inner
            .start_network_content(&prepared, instance)?;
        let name = instance.profile().to_string();
        // 对齐 Python：启动后检查 FFI error_msg，失败则回收实例并返回错误。
        let probe = self
            .state
            .inner
            .collect_network_infos_raw()
            .unwrap_or_default();
        if let Some(err) = probe
            .get(&name)
            .and_then(|info| info.get("error_msg"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
        {
            let _ = self.state.inner.stop_network(instance);
            // 对齐 Python 启动失败清理：最后一个实例失败时停 VPN，否则按剩余实例重聚合。
            if self.state.active_instances().is_empty() {
                self.state.bridge.stop_vpn(false);
            } else {
                self.state.sync_vpn();
            }
            return Err(CoreError::FfiCallFailed(format!("ffi start failed: {err}")));
        }
        if let Ok(mut set) = self.state.instances.lock() {
            set.insert(name.clone());
        }
        if let Ok(mut metas) = self.state.metas.lock() {
            metas.insert(name.clone(), meta.clone());
        }
        let instances = self.state.active_instances();
        let is_chinese = self.state.bridge.is_chinese();
        let (title, text) = if instances.len() > 1 {
            let metas = self
                .state
                .metas
                .lock()
                .map(|m| m.clone())
                .unwrap_or_default();
            let raw = self
                .state
                .inner
                .collect_network_infos_raw()
                .unwrap_or_default();
            let agg = aggregate_vpn_info(&instances, &metas, &raw);
            let uptime = self.state.min_uptime_seconds(&instances);
            build_aggregate_notification(&instances, &agg, uptime, is_chinese)
        } else {
            let empty = RouteInfo {
                virtual_ipv4: String::new(),
                virtual_ipv6: crate::vpn::DEFAULT_VIRTUAL_IPV6.to_string(),
                dns_servers: Vec::new(),
                routes: Vec::new(),
                total_upload_bytes: 0.0,
                total_download_bytes: 0.0,
                total_upload: String::new(),
                total_download: String::new(),
                mtu: meta.mtu,
            };
            build_single_notification(&name, &empty, None, is_chinese)
        };
        self.state.bridge.show_notification(&name, &title, &text);
        self.start_monitor(&name);
        Ok(())
    }

    fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
        let name = instance.profile().to_string();
        self.stop_monitor(&name);
        let result = self.state.inner.stop_network(instance);
        if let Ok(mut set) = self.state.instances.lock() {
            set.remove(&name);
        }
        if let Ok(mut metas) = self.state.metas.lock() {
            metas.remove(&name);
        }
        if let Ok(mut times) = self.state.start_times.lock() {
            times.remove(&name);
        }
        if result.is_ok() {
            if self.state.active_instances().is_empty() {
                if let Ok(mut sig) = self.state.last_signature.lock() {
                    *sig = None;
                }
                self.state.bridge.stop_vpn(false);
            } else {
                self.state.sync_vpn();
            }
        }
        result
    }

    fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
        self.state.inner.status(instance)
    }

    fn get_peers(
        &self,
        instance: &InstanceId,
        opts: PeerQuery,
    ) -> Result<Vec<PeerView>, CoreError> {
        self.state.inner.get_peers(instance, opts)
    }

    fn check_peers(
        &self,
        uris: Vec<String>,
        max_wait: Duration,
    ) -> Result<PeerCheckResult, CoreError> {
        self.state.inner.check_peers(uris, max_wait)
    }

    fn change_log_level(&self, level: LogLevel) -> Result<(), CoreError> {
        self.state.inner.change_log_level(level)
    }

    fn get_logs(&self, query: LogQuery) -> Result<LogPage, CoreError> {
        self.state.inner.get_logs(query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[derive(Default)]
    struct RecordingBridge {
        chinese: AtomicBool,
        device_name: Option<String>,
        device_name_queries: AtomicUsize,
        start_vpns: Mutex<Vec<Value>>,
        stops: Mutex<Vec<bool>>,
        vpn_interface_stops: AtomicUsize,
        notifications: Mutex<Vec<(String, String, String)>>,
    }

    impl VpnBridge for RecordingBridge {
        fn start_vpn(&self, payload_json: &str) {
            let value: Value = serde_json::from_str(payload_json).unwrap();
            if let Ok(mut list) = self.start_vpns.lock() {
                list.push(value);
            }
        }
        fn stop_vpn(&self, stop_network: bool) {
            if let Ok(mut list) = self.stops.lock() {
                list.push(stop_network);
            }
        }
        fn stop_vpn_interface(&self) {
            self.vpn_interface_stops.fetch_add(1, Ordering::SeqCst);
        }
        fn show_notification(&self, instance_name: &str, title: &str, text: &str) {
            if let Ok(mut list) = self.notifications.lock() {
                list.push((
                    instance_name.to_string(),
                    title.to_string(),
                    text.to_string(),
                ));
            }
        }
        fn get_device_name(&self) -> Option<String> {
            self.device_name_queries.fetch_add(1, Ordering::SeqCst);
            self.device_name.clone()
        }
        fn is_chinese(&self) -> bool {
            self.chinese.load(Ordering::SeqCst)
        }
    }

    fn host_lib_name() -> &'static str {
        if cfg!(windows) {
            "mock_easytier_ffi.dll"
        } else if cfg!(target_os = "macos") {
            "libmock_easytier_ffi.dylib"
        } else {
            "libmock_easytier_ffi.so"
        }
    }

    fn ensure_mock_built() -> std::path::PathBuf {
        let target_dir = std::env::var("CARGO_TARGET_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|_| {
                std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target")
            });
        let path = target_dir.join("debug").join(host_lib_name());
        if path.exists() {
            return path;
        }
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let manifest =
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
        let status = std::process::Command::new(cargo)
            .args(["build", "--manifest-path"])
            .arg(&manifest)
            .args(["-p", "mock-easytier-ffi", "--offline"])
            .status()
            .expect("run cargo build mock-easytier-ffi");
        assert!(status.success(), "build mock-easytier-ffi failed");
        assert!(path.exists(), "mock lib not found at {path:?}");
        path
    }

    fn wait_until<F: Fn() -> bool>(timeout: Duration, f: F) -> bool {
        let start = Instant::now();
        while start.elapsed() < timeout {
            if f() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        f()
    }

    fn temp_root() -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "eui-android-adapter-test-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &Path) {
        let parent_ok = dir.parent() == Some(std::env::temp_dir().as_path());
        let name_ok = dir
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with("eui-android-adapter-test-"))
            .unwrap_or(false);
        if parent_ok && name_ok {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn multi_instance_aggregates_vpn_notifications_and_stops_cleanly() {
        let lib_path = ensure_mock_built();
        let ffi = FfiAdapter::load(&lib_path).expect("load mock ffi");
        let bridge = Arc::new(RecordingBridge {
            device_name: Some("Pixel-Test".into()),
            ..Default::default()
        });
        bridge.chinese.store(true, Ordering::SeqCst);
        let adapter = AndroidFfiAdapter::new_with_timing(
            ffi,
            bridge.clone(),
            Duration::from_millis(20),
            Duration::from_millis(20),
            Duration::from_secs(60),
        );
        assert!(adapter.supports_multi_instance());

        let dir = temp_root();
        let toml_a = dir.join("a.toml");
        let toml_b = dir.join("b.toml");
        std::fs::write(
            &toml_a,
            "instance_name = \"a.toml\"\n[flags]\naccept_dns = true\n",
        )
        .unwrap();
        std::fs::write(&toml_b, "instance_name = \"b.toml\"\n").unwrap();
        let id_a = InstanceId::from_profile("a.toml").unwrap();
        let id_b = InstanceId::from_profile("b.toml").unwrap();

        adapter.start_network(&toml_a, &id_a).unwrap();
        assert!(adapter.status(&id_a).unwrap());
        // hostname 为空时应查询 Kotlin 设备名（Python FFI start_network 对齐项）。
        assert!(bridge.device_name_queries.load(Ordering::SeqCst) >= 1);
        assert!(wait_until(Duration::from_secs(2), || {
            bridge
                .start_vpns
                .lock()
                .map(|l| !l.is_empty())
                .unwrap_or(false)
        }));
        {
            let starts = bridge.start_vpns.lock().unwrap();
            let first = starts.first().unwrap();
            assert_eq!(first["mtu"], 1300);
            assert_eq!(first["instanceNames"], serde_json::json!(["a.toml"]));
            assert_eq!(first["ipv4s"][0], "10.99.0.1/24");
            assert_eq!(first["ipv6s"][0], "fd00::1/128");
            assert_eq!(first["dnsServers"][0], "100.100.100.101");
            assert_eq!(first["notificationTitle"], "易组网 - a 运行中");
        }
        {
            let notes = bridge.notifications.lock().unwrap();
            let connecting = notes
                .iter()
                .find(|(n, _, text)| n == "a.toml" && text == "连接中...")
                .expect("connecting notification recorded");
            assert_eq!(connecting.1, "易组网 - a 运行中");
        }

        adapter.start_network(&toml_b, &id_b).unwrap();
        assert!(wait_until(Duration::from_secs(2), || {
            bridge
                .start_vpns
                .lock()
                .map(|l| {
                    l.iter()
                        .any(|v| v["instanceNames"].as_array().map(|a| a.len()) == Some(2))
                })
                .unwrap_or(false)
        }));
        {
            let starts = bridge.start_vpns.lock().unwrap();
            let multi = starts
                .iter()
                .find(|v| v["instanceNames"].as_array().map(|a| a.len()) == Some(2))
                .unwrap();
            assert_eq!(multi["notificationTitle"], "易组网 - 2 个网络运行中");
        }
        assert_eq!(adapter.monitor_count(), 2);
        assert!(adapter.status(&id_b).unwrap());

        // 停止 A：仍有 B 运行，不关闭 VPN，仅重新聚合为单实例 B。
        adapter.stop_network(&id_a).unwrap();
        assert!(bridge.stops.lock().unwrap().is_empty());
        assert!(wait_until(Duration::from_secs(2), || {
            bridge
                .start_vpns
                .lock()
                .map(|l| {
                    l.last()
                        .map(|v| v["instanceNames"] == serde_json::json!(["b.toml"]))
                        .unwrap_or(false)
                })
                .unwrap_or(false)
        }));
        assert!(!adapter.status(&id_a).unwrap());
        assert_eq!(adapter.monitor_count(), 1);

        // 停止最后一个实例：通知 Kotlin stopVpn(false)，监控清理完成。
        adapter.stop_network(&id_b).unwrap();
        assert_eq!(*bridge.stops.lock().unwrap(), vec![false]);
        assert!(!adapter.status(&id_b).unwrap());
        assert_eq!(adapter.monitor_count(), 0);
        assert_eq!(adapter.tracked_instance_count(), 0);
        cleanup(&dir);
    }

    #[test]
    fn monitor_thread_stops_quickly_even_with_long_interval() {
        let lib_path = ensure_mock_built();
        let ffi = FfiAdapter::load(&lib_path).expect("load mock ffi");
        let bridge = Arc::new(RecordingBridge::default());
        let adapter = AndroidFfiAdapter::new_with_timing(
            ffi,
            bridge,
            Duration::from_secs(30),
            Duration::from_secs(30),
            Duration::from_secs(60),
        );
        let dir = temp_root();
        let toml_a = dir.join("timer.toml");
        std::fs::write(&toml_a, "instance_name = \"timer.toml\"\n").unwrap();
        let id_a = InstanceId::from_profile("timer.toml").unwrap();
        adapter.start_network(&toml_a, &id_a).unwrap();
        std::thread::sleep(Duration::from_millis(80));
        let start = Instant::now();
        adapter.stop_network(&id_a).unwrap();
        assert!(start.elapsed() < Duration::from_secs(1));
        assert_eq!(adapter.monitor_count(), 0);
        cleanup(&dir);
    }

    #[test]
    fn no_tun_only_instances_do_not_start_vpn_but_keep_notifications() {
        let lib_path = ensure_mock_built();
        let ffi = FfiAdapter::load(&lib_path).expect("load mock ffi");
        let bridge = Arc::new(RecordingBridge::default());
        bridge.chinese.store(true, Ordering::SeqCst);
        let adapter = AndroidFfiAdapter::new_with_timing(
            ffi,
            bridge.clone(),
            Duration::from_millis(20),
            Duration::from_millis(20),
            Duration::from_secs(60),
        );
        let dir = temp_root();
        let toml = dir.join("no_tun.toml");
        std::fs::write(
            &toml,
            "instance_name = \"no_tun.toml\"\n[flags]\nno_tun = true\n",
        )
        .unwrap();
        let id = InstanceId::from_profile("no_tun.toml").unwrap();

        adapter.start_network(&toml, &id).unwrap();
        assert!(wait_until(Duration::from_secs(2), || {
            bridge
                .notifications
                .lock()
                .map(|list| list.iter().any(|(_, _, text)| text.contains("运行中")))
                .unwrap_or(false)
        }));
        std::thread::sleep(Duration::from_millis(120));
        assert!(bridge.start_vpns.lock().unwrap().is_empty());
        assert_eq!(bridge.vpn_interface_stops.load(Ordering::SeqCst), 0);

        adapter.stop_network(&id).unwrap();
        assert_eq!(*bridge.stops.lock().unwrap(), vec![false]);
        cleanup(&dir);
    }

    #[test]
    fn mixed_no_tun_instances_are_excluded_and_interface_stops_when_no_tun_remains() {
        let lib_path = ensure_mock_built();
        let ffi = FfiAdapter::load(&lib_path).expect("load mock ffi");
        let bridge = Arc::new(RecordingBridge::default());
        let adapter = AndroidFfiAdapter::new_with_timing(
            ffi,
            bridge.clone(),
            Duration::from_millis(20),
            Duration::from_millis(20),
            Duration::from_secs(60),
        );
        let dir = temp_root();
        let tun_toml = dir.join("tun.toml");
        let no_tun_toml = dir.join("no_tun.toml");
        std::fs::write(&tun_toml, "instance_name = \"tun.toml\"\n").unwrap();
        std::fs::write(
            &no_tun_toml,
            "instance_name = \"no_tun.toml\"\n[flags]\nno_tun = true\n",
        )
        .unwrap();
        let tun_id = InstanceId::from_profile("tun.toml").unwrap();
        let no_tun_id = InstanceId::from_profile("no_tun.toml").unwrap();

        adapter.start_network(&tun_toml, &tun_id).unwrap();
        assert!(wait_until(Duration::from_secs(2), || {
            bridge
                .start_vpns
                .lock()
                .map(|list| !list.is_empty())
                .unwrap_or(false)
        }));
        adapter.start_network(&no_tun_toml, &no_tun_id).unwrap();
        std::thread::sleep(Duration::from_millis(120));
        {
            let starts = bridge.start_vpns.lock().unwrap();
            for payload in starts.iter() {
                assert_eq!(payload["instanceNames"], serde_json::json!(["tun.toml"]));
            }
        }

        adapter.stop_network(&tun_id).unwrap();
        assert!(wait_until(Duration::from_secs(2), || {
            bridge.vpn_interface_stops.load(Ordering::SeqCst) == 1
        }));
        assert!(bridge.stops.lock().unwrap().is_empty());
        std::thread::sleep(Duration::from_millis(120));
        assert!(bridge
            .start_vpns
            .lock()
            .unwrap()
            .iter()
            .all(|payload| payload["instanceNames"] == serde_json::json!(["tun.toml"])));

        adapter.stop_network(&no_tun_id).unwrap();
        assert_eq!(*bridge.stops.lock().unwrap(), vec![false]);
        cleanup(&dir);
    }
}
