//! M5 FFI 深度集成测试：能力位、1s 缓存与失效、free_string 配对、panic 捕获、TUN 聚合、check_peers FFI 路径。
//!
//! mock cdylib 的全局状态在同一测试二进制内共享，故所有用例通过 `TEST_LOCK` 串行执行并在结束时复位。

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::{EtAdapter, TunFdInjection};
use eui_et::CoreBackend;
use eui_et_ffi::{FfiAdapter, FFI_CACHE_TTL};
use libloading::Symbol;

static TEST_LOCK: Mutex<()> = Mutex::new(());

struct MockGuard {
    _test_lock: MutexGuard<'static, ()>,
    _lib: libloading::Library,
    adapter: FfiAdapter,
}

impl MockGuard {
    fn new() -> Self {
        let test_lock = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let path = ensure_mock_built();
        let lib = unsafe { libloading::Library::new(&path) }.expect("hold mock library handle");
        let adapter = FfiAdapter::load(&path).expect("load mock ffi adapter");
        unsafe {
            let reset: Symbol<unsafe extern "C" fn()> = lib.get(b"mock_reset_state").unwrap();
            reset();
        }
        Self {
            _test_lock: test_lock,
            _lib: lib,
            adapter,
        }
    }

    fn counts(&self) -> (usize, usize, usize, usize) {
        unsafe {
            let alloc: Symbol<unsafe extern "C" fn() -> usize> =
                self._lib.get(b"mock_alloc_count").unwrap();
            let free: Symbol<unsafe extern "C" fn() -> usize> =
                self._lib.get(b"mock_free_count").unwrap();
            let collect: Symbol<unsafe extern "C" fn() -> usize> =
                self._lib.get(b"mock_collect_count").unwrap();
            let retain: Symbol<unsafe extern "C" fn() -> usize> =
                self._lib.get(b"mock_retain_count").unwrap();
            (alloc(), free(), collect(), retain())
        }
    }

    fn active_count(&self) -> usize {
        unsafe {
            let f: Symbol<unsafe extern "C" fn() -> usize> =
                self._lib.get(b"mock_active_count").unwrap();
            f()
        }
    }

    fn assert_alloc_free_balanced(&self) {
        let (alloc, free, _, _) = self.counts();
        assert_eq!(alloc, free, "alloc/free 必须严格配对");
    }

    fn reset(&self) {
        unsafe {
            let f: Symbol<unsafe extern "C" fn()> = self._lib.get(b"mock_reset_state").unwrap();
            f();
        }
        self.adapter.invalidate_cache();
    }

    fn temp_dir(&self) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let d = std::env::temp_dir().join(format!("eui-ffi-m5-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
}

impl Drop for MockGuard {
    fn drop(&mut self) {
        // 将运行实例收敛回 default，避免跨测试残留；随后复位计数器。
        let _ = self
            .adapter
            .retain_network_instance(&["default".to_string()]);
        self.reset();
    }
}

fn target_dir() -> PathBuf {
    std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target"))
}

fn mock_lib_path() -> PathBuf {
    let name = if cfg!(windows) {
        "mock_easytier_ffi.dll"
    } else if cfg!(target_os = "macos") {
        "libmock_easytier_ffi.dylib"
    } else {
        "libmock_easytier_ffi.so"
    };
    target_dir().join("debug").join(name)
}

fn ensure_mock_built() -> PathBuf {
    static ONCE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let path = mock_lib_path();
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../Cargo.toml");
        let st = std::process::Command::new(cargo)
            .args(["build", "--manifest-path"])
            .arg(manifest)
            .args(["-p", "mock-easytier-ffi", "--offline"])
            .status()
            .expect("run cargo build");
        assert!(st.success(), "build mock-easytier-ffi failed");
        assert!(path.exists(), "mock lib not found at {path:?}");
        path
    })
    .clone()
}

#[test]
fn capabilities_and_cache_ttl_invalidation() {
    let g = MockGuard::new();
    assert_eq!(g.adapter.backend(), CoreBackend::Ffi);
    assert!(g.adapter.capabilities().call_json_rpc);
    assert!(!g.adapter.capabilities().config_server_client);

    // TTL 常量固定 1s（契约 §4）。
    assert_eq!(FFI_CACHE_TTL, Duration::from_secs(1));

    // 首次 collect 落缓存，第二次命中缓存不再调用底层 collect。
    let first = g.adapter.collect_network_infos().unwrap();
    assert!(first.contains_key("default"));
    let (_, _, c0, _) = g.counts();
    let second = g.adapter.collect_network_infos().unwrap();
    assert_eq!(second, first);
    assert_eq!(g.counts().2, c0, "1s 内第二次 collect 应命中缓存");

    // collect_network_infos_raw 不走缓存。
    let raw = g.adapter.collect_network_infos_raw().unwrap();
    assert!(raw.contains_key("default"));
    assert_eq!(g.counts().2, c0 + 1, "raw collect 应绕过缓存");
    g.adapter.invalidate_cache();
    g.adapter.collect_network_infos().unwrap();
    assert_eq!(g.counts().2, c0 + 2, "invalidate_cache 后重新落底层");

    // run_network_instance 成功后失效缓存。
    g.adapter
        .run_network_instance("instance_name = \"cache_probe\"\n")
        .unwrap();
    g.adapter.collect_network_infos().unwrap();
    assert_eq!(g.counts().2, c0 + 3, "run 后缓存失效重新 collect");

    // retain_network_instance 失效缓存并收敛集合。
    g.adapter
        .retain_network_instance(&["default".to_string()])
        .unwrap();
    assert_eq!(g.active_count(), 1);
    g.adapter.collect_network_infos().unwrap();
    assert_eq!(g.counts().2, c0 + 4, "retain 后缓存失效重新 collect");
    g.assert_alloc_free_balanced();
}

#[test]
fn free_string_pairing_on_success_and_error_paths() {
    let g = MockGuard::new();
    // 正常 RPC 输出复制后立即 free。
    let out = g
        .adapter
        .call_json_rpc("svc", "get_info", "dom", "{}")
        .unwrap();
    assert_eq!(out, "{\"ok\":true}");

    // RPC 返回非零：get_error_msg 读取错误并 free_string，计数依然配平。
    let err = g
        .adapter
        .call_json_rpc("svc", "fail_rpc", "dom", "{}")
        .unwrap_err();
    assert!(
        matches!(err, CoreError::FfiCallFailed(ref m) if m.contains("mock call_json_rpc failed"))
    );

    // collect 多实例 + 错误路径 parse_config 失败。
    assert!(g.adapter.parse_config("parse_fail").is_err());
    g.assert_alloc_free_balanced();
}

#[test]
fn ffi_error_codes_return_core_error_and_recover() {
    let g = MockGuard::new();
    let e1 = g.adapter.parse_config("parse_fail").unwrap_err();
    assert!(
        matches!(e1, CoreError::FfiCallFailed(ref m) if m.contains("mock parse_config rejected"))
    );

    let e2 = g
        .adapter
        .run_network_instance("instance_name = \"x\"\nrun_fail = true")
        .unwrap_err();
    assert!(
        matches!(e2, CoreError::FfiCallFailed(ref m) if m.contains("mock run_network_instance failed"))
    );

    // 错误返回后适配器仍可继续正常工作，缓存未被错误调用污染。
    g.adapter
        .parse_config("instance_name = \"after_error\"")
        .unwrap();
    assert!(g
        .adapter
        .collect_network_infos()
        .unwrap()
        .contains_key("default"));
    g.assert_alloc_free_balanced();
}

#[test]
fn ffi_actor_serializes_calls_and_shuts_down_cleanly() {
    let g = MockGuard::new();
    let path = g.adapter_path_for_actor();
    let actor =
        eui_et_ffi::actor::FfiActor::spawn(FfiAdapter::load(&path).expect("actor ffi adapter"));
    // 验证所有闭包都在同一个专属线程串行执行。
    let (tx, rx) = std::sync::mpsc::channel();
    let actor_ref = &actor;
    std::thread::scope(|s| {
        for i in 0..8u32 {
            let tx = tx.clone();
            s.spawn(move || {
                let tid = actor_ref
                    .call(move |a| {
                        let t = std::thread::current().id();
                        a.collect_network_infos().unwrap();
                        t
                    })
                    .unwrap();
                tx.send((i, tid)).unwrap();
            });
        }
    });
    drop(tx);
    let mut tids = std::collections::HashSet::new();
    for _ in 0..8 {
        let (_, tid) = rx.recv().unwrap();
        tids.insert(tid);
    }
    assert_eq!(tids.len(), 1, "actor 应在单一线程串行执行 FFI 调用");

    assert!(actor
        .call(|a| a.collect_network_infos().map(|m| m.len()))
        .is_ok());
    actor.shutdown();
    assert!(actor.call(|_| ()).is_err(), "shutdown 后 actor 拒绝新任务");
}

impl MockGuard {
    fn adapter_path_for_actor(&self) -> PathBuf {
        mock_lib_path()
    }
}

#[test]
fn check_peers_ffi_partial_success_and_finally_retain() {
    let g = MockGuard::new();
    let uris = vec![
        "tcp://10.99.0.11:11010".to_string(),
        "tcp://unreach.invalid:11010".to_string(),
    ];
    let res = g
        .adapter
        .check_peers_with_timing(
            uris.clone(),
            Duration::from_secs(1),
            Duration::from_millis(50),
        )
        .unwrap();
    assert_eq!(res.success.len(), 1, "可达 URI 进入 success: {res:?}");
    assert!(res.success.contains_key(&uris[0]));
    assert_eq!(res.fail, vec![uris[1].clone()]);
    let reach = &res.success[&uris[0]];
    assert_eq!(reach.uri, uris[0]);
    assert_eq!(reach.hostname, "ffi-peer-0");
    assert_eq!(reach.latency, 15);
    assert!(!reach.relay);

    // finally retain 必须清掉临时 `_peer_check_*` 实例，仅保留 default。
    assert_eq!(g.active_count(), 1, "临时实例应已被 retain 清理");
    assert_eq!(
        g.adapter
            .collect_network_infos_raw()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        vec!["default".to_string()]
    );

    // run_network_instance 失败分支同样走 finally retain（注意传入 run_fail 触发 mock 拒绝）。
    let before_retain = g.counts().3;
    let bad_uris = vec!["tcp://run_fail.invalid:11010".to_string()];
    let res_fail = g
        .adapter
        .check_peers_with_timing(
            bad_uris.clone(),
            Duration::from_millis(500),
            Duration::from_millis(50),
        )
        .unwrap();
    assert!(res_fail.success.is_empty());
    assert_eq!(res_fail.fail, bad_uris);
    assert_eq!(
        g.counts().3,
        before_retain + 1,
        "run 失败也须执行 finally retain"
    );
    assert_eq!(g.active_count(), 1);
    g.assert_alloc_free_balanced();
}

#[test]
fn adapter_lifecycle_and_tun_error_aggregation() {
    let g = MockGuard::new();
    let dir = g.temp_dir();
    let toml_a = dir.join("ffi_a.toml");
    std::fs::write(
        &toml_a,
        "instance_name = \"ignored\"\nnetwork_name = \"n\"\n",
    )
    .unwrap();
    let id_a = InstanceId::from_profile("ffi_a").unwrap();
    let id_missing = InstanceId::from_profile("ffi_missing").unwrap();

    g.adapter.start_network(&toml_a, &id_a).unwrap();
    assert!(g.adapter.status(&id_a).unwrap());
    assert!(!g.adapter.status(&id_missing).unwrap());

    // FfiAdapter 内部实例 key 为 profile()（带 .toml 后缀），mock 按 instance_name 存同名。
    let views = g.adapter.get_peers(&id_a, Default::default()).unwrap();
    assert!(views.iter().any(|v| v.cost == "Local"));

    // TUN 绑定失败聚合所有实例错误，detach 恒 Ok。
    let tun: &dyn TunFdInjection = g.adapter.tun().unwrap();
    tun.set_tun_fd_all(5).unwrap();
    let err = tun.set_tun_fd_all(-999).unwrap_err();
    assert!(matches!(err, CoreError::FfiCallFailed(ref m) if m.contains("ffi_a.toml")));
    tun.detach_tun_fd_all().unwrap();

    g.adapter.stop_network(&id_a).unwrap();
    assert!(!g.adapter.status(&id_a).unwrap());
    g.assert_alloc_free_balanced();

    // 清理仅含本次测试文件的临时目录（严格校验父目录与前缀）。
    let safe = dir.parent() == Some(std::env::temp_dir().as_path())
        && dir
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with("eui-ffi-m5-"))
            .unwrap_or(false);
    if safe {
        let _ = std::fs::remove_file(dir.join("ffi_a.toml"));
        let _ = std::fs::remove_dir(&dir);
    }
}
