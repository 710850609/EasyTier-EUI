//! M5 `eui-core-host` 集成测试：
//! - `RpcFfiClient` ↔ 本地 IPC ↔ `CoreHost` ↔ 真实 `FfiAdapter`（加载 mock cdylib）端到端；
//! - 信封/长度前缀帧、错误码映射、未知 op / 坏参数不断连、大帧多字节管道传输；
//! - `shutdown` 干净退出 + 子进程承载 FFI（宿主崩溃隔离，客户端收到 CoreError 而主进程存活）。

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::Arc;
use std::time::{Duration, Instant};

use eui_core_host::host::CoreHost;
use eui_core_host::ipc::{
    connect, read_json_frame, write_json_frame, Endpoint, HostOp, IpcRequest, IpcResponse,
};
use eui_core_host::RpcFfiClient;
use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::EtAdapter;
use eui_et_ffi::FfiAdapter;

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
        let st = Command::new(cargo)
            .args(["build", "--manifest-path"])
            .arg(manifest)
            .args(["-p", "mock-easytier-ffi", "--offline"])
            .status()
            .expect("build mock cdylib");
        assert!(st.success());
        assert!(path.exists(), "mock lib missing: {path:?}");
        path
    })
    .clone()
}

struct TestTempDir(PathBuf);

impl TestTempDir {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let p = std::env::temp_dir().join(format!("eui-ch-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        Self(p)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestTempDir {
    fn drop(&mut self) {
        let safe = self.0.parent() == Some(std::env::temp_dir().as_path())
            && self
                .0
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-ch-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
}

fn spawn_inproc_server(endpoint: &Endpoint) -> (Arc<CoreHost>, std::thread::JoinHandle<()>) {
    let ffi = FfiAdapter::load(&ensure_mock_built()).expect("load ffi adapter");
    let host = Arc::new(CoreHost::new(Arc::new(ffi)));
    let server = Arc::clone(&host);
    let ep = endpoint.clone();
    let handle = std::thread::spawn(move || {
        server.serve(ep).expect("core-host serve");
    });
    let deadline = Instant::now() + Duration::from_secs(5);
    while !eui_core_host::endpoint_available(endpoint) {
        if Instant::now() > deadline {
            panic!("in-process core-host endpoint not ready within 5s");
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    (host, handle)
}

#[test]
fn rpc_client_full_adapter_roundtrip_and_protocol_errors() {
    let ep = Endpoint::test_endpoint("rt");
    let (host, server_handle) = spawn_inproc_server(&ep);
    let client = RpcFfiClient::new(ep.clone());

    // 并发多客户端同时调用（每请求独立连接）。
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                let c = RpcFfiClient::new(ep.clone());
                for _ in 0..10 {
                    assert_eq!(c.backend(), eui_et::CoreBackend::Ffi);
                    assert!(!c
                        .status(&InstanceId::from_profile("nobody").unwrap())
                        .unwrap());
                }
            });
        }
    });

    // 启动实例并读取快照（含中文主机名/URI 参数，验证 UTF-8 JSON 分帧）。
    let tmp = TestTempDir::new("toml");
    let toml_path = tmp.path().join("ipc_node.toml");
    std::fs::write(
        &toml_path,
        "instance_name = \"ipc_node\"\nnetwork_name = \"测试网络\"\n[[peer]]\nuri = \"tcp://10.88.0.12:11010\"\n",
    )
    .unwrap();
    let id = InstanceId::from_profile("ipc_node").unwrap();

    assert!(!client.status(&id).unwrap());
    client.start_network(&toml_path, &id).unwrap();
    assert!(client.status(&id).unwrap());

    let peers = client
        .get_peers(
            &id,
            eui_et::models::PeerQuery {
                relay_path: false,
                proxy_info: false,
            },
        )
        .unwrap();
    assert!(
        peers.iter().any(|p| p.ipv4.starts_with("10.99.0.")),
        "应映射出 mock peer 路由: {peers:?}"
    );

    // check_peers 通过 IPC 往返（max_wait_ms 缩短测试耗时）。
    let check = client
        .check_peers(
            vec![
                "tcp://10.88.0.21:11010".into(),
                "tcp://unreach.ipc:11010".into(),
            ],
            Duration::from_millis(400),
        )
        .unwrap();
    assert_eq!(check.success.len(), 1);
    assert_eq!(check.fail, vec!["tcp://unreach.ipc:11010".to_string()]);

    // 错误码映射：非法 profile 名（路径穿越）经服务端 CoreError → 客户端还原为对应变体。
    let bad_req = IpcRequest {
        id: "bad-profile".into(),
        op: HostOp::Status,
        params: serde_json::json!({"profile": "../escape"}),
    };
    let mut raw = connect(&ep).unwrap();
    write_json_frame(&mut raw, &bad_req).unwrap();
    let bad_resp: IpcResponse = read_json_frame(&mut raw).unwrap().unwrap();
    assert!(!bad_resp.ok);
    assert_eq!(bad_resp.id, "bad-profile");
    assert!(bad_resp.error.is_some());

    // 同一持久连接上：未知 op / 非法 JSON / 缺失参数 → ok:false；随后正常请求仍成功（连接未崩）。
    for raw_payload in [
        serde_json::json!({"id":"u1","op":"no_such_op","params":{}}),
        serde_json::json!({"id":"u2","op":"start","params":{}}),
    ] {
        write_json_frame(&mut raw, &raw_payload).unwrap();
        let r: IpcResponse = read_json_frame(&mut raw).unwrap().unwrap();
        assert!(!r.ok, "非法请求应失败: {r:?}");
    }
    // 手工写入非 JSON 字节帧。
    let garbage = b"{not valid json";
    let mut frame = (garbage.len() as u32).to_be_bytes().to_vec();
    frame.extend_from_slice(garbage);
    raw.write_all(&frame).unwrap();
    raw.flush().unwrap();
    let r: IpcResponse = read_json_frame(&mut raw).unwrap().unwrap();
    assert!(!r.ok && r.error.as_ref().unwrap().code == "InvalidRequest");

    let ok_req = IpcRequest {
        id: "after-errors".into(),
        op: HostOp::Status,
        params: serde_json::json!({"profile": "ipc_node.toml"}),
    };
    write_json_frame(&mut raw, &ok_req).unwrap();
    let ok_resp: IpcResponse = read_json_frame(&mut raw).unwrap().unwrap();
    assert!(ok_resp.ok && ok_resp.result.unwrap()["running"] == true);
    drop(raw);

    // 大 payload（>1MB，触发命名管道分块读写）。
    let big_uris: Vec<String> = (0..40_000)
        .map(|i| format!("tcp://unreach-{i}.example:11010"))
        .collect();
    let big = client.rpc_call(
        HostOp::CheckPeers,
        serde_json::json!({"uris": big_uris, "max_wait_ms": 1}),
    );
    assert!(big.is_ok(), "大帧 IPC 往返应成功");

    client.stop_network(&id).unwrap();
    assert!(!client.status(&id).unwrap());

    // shutdown 后服务线程正常退出。
    client.shutdown().unwrap();
    assert!(host.is_shutdown());
    server_handle.join().expect("server thread join");
}

// ── 子进程级宿主隔离测试 ─────────────────────────────────────────────────────

const CHILD_ENV_MODE: &str = "EUI_CORE_HOST_TEST_CHILD_ENDPOINT";

/// 子进程入口（由父测试进程通过 `--exact child_host_process_entry` 单独拉起）。
#[test]
fn child_host_process_entry() {
    let Ok(ep_str) = std::env::var(CHILD_ENV_MODE) else {
        // 正常测试套件运行时直接跳过子进程专用入口。
        return;
    };
    let endpoint = Endpoint::for_name_from_test(&ep_str);
    let ffi = FfiAdapter::load(&ensure_mock_built()).expect("child load ffi");
    let host = Arc::new(CoreHost::new(Arc::new(ffi)));
    host.serve(endpoint).expect("child serve");
}

trait EndpointTestExt {
    fn for_name_from_test(s: &str) -> Self;
}

impl EndpointTestExt for Endpoint {
    fn for_name_from_test(s: &str) -> Self {
        #[cfg(windows)]
        {
            Endpoint::NamedPipe(s.to_string())
        }
        #[cfg(unix)]
        {
            Endpoint::UnixSocket(PathBuf::from(s))
        }
    }
}

fn endpoint_test_name(ep: &Endpoint) -> String {
    #[cfg(windows)]
    match ep {
        Endpoint::NamedPipe(s) => s.clone(),
    }
    #[cfg(unix)]
    match ep {
        Endpoint::UnixSocket(p) => p.to_string_lossy().into_owned(),
    }
}

struct ChildGuard(Child);

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

#[test]
fn core_host_in_child_process_isolates_crash_and_allows_restart() {
    let ep = Endpoint::test_endpoint("child");
    let ep_str = endpoint_test_name(&ep);

    let mut cmd = Command::new(std::env::current_exe().unwrap());
    cmd.args(["--exact", "child_host_process_entry"])
        .env(CHILD_ENV_MODE, &ep_str)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    let mut child = ChildGuard(cmd.spawn().expect("spawn child core-host"));

    // 等待子进程端点就绪（最多 10s）。
    let deadline = Instant::now() + Duration::from_secs(10);
    let client = RpcFfiClient::new(ep.clone());
    loop {
        if let Ok(ready) =
            client.rpc_call(HostOp::Status, serde_json::json!({"profile": "probe.toml"}))
        {
            assert_eq!(ready["running"], false);
            break;
        }
        if Instant::now() > deadline {
            panic!("child core-host did not become ready within 10s");
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let tmp = TestTempDir::new("child-toml");
    let ok_toml = tmp.path().join("child_ok.toml");
    std::fs::write(&ok_toml, "instance_name = \"child_ok\"\n").unwrap();
    let ok_id = InstanceId::from_profile("child_ok").unwrap();
    client.start_network(&ok_toml, &ok_id).unwrap();
    assert!(client.status(&ok_id).unwrap());

    // 通过 FFI panic 触发子进程崩溃（跨 DLL panic 在 MSVC 下为 foreign exception abort，
    // 即便底层库直接触发访问违例/abort，宿主崩溃同样只局限在子进程内）。
    let crash_toml = tmp.path().join("crash.toml");
    std::fs::write(&crash_toml, "instance_name = \"crash\"\n# mock_panic\n").unwrap();
    let crash_id = InstanceId::from_profile("crash").unwrap();
    let crash_res = client.start_network(&crash_toml, &crash_id);

    // 子进程应退出（非正常成功退出码），父进程存活并拿到 Err。
    assert!(crash_res.is_err(), "宿主崩溃后 start_network 必须返回 Err");
    let mut exit_code = None;
    for _ in 0..100 {
        if let Some(st) = child.0.try_wait().unwrap() {
            exit_code = Some(st);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let st = exit_code.expect("child process should exit after FFI crash");
    assert!(!st.success(), "崩溃子进程退出码非 0，实际为 {st}");

    // 子进程退出后客户端连接快速失败并映射为 CoreError，主进程不受波及。
    let after = client.status(&ok_id);
    assert!(after.is_err());
    assert!(matches!(
        after.unwrap_err(),
        CoreError::RpcNotReady(_) | CoreError::FfiCallFailed(_)
    ));
}
