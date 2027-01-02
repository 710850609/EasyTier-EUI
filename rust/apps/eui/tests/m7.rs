//! M7 组合根二进制集成测试：`serve` 单实例锁 + TCP + 配置读取、`core-host` 子命令端到端、`cgi` 输出。

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn temp_root() -> PathBuf {
    // macOS 的 TMPDIR（/var/folders/...）较长，Unix socket 路径会超过 sun_path 104 字节上限。
    #[cfg(unix)]
    {
        PathBuf::from("/tmp")
    }
    #[cfg(not(unix))]
    {
        std::env::temp_dir()
    }
}

fn temp_base(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = temp_root().join(format!("eui-m7-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    dir
}

fn cleanup(dir: &Path) {
    let root = temp_root();
    let safe = dir.parent() == Some(root.as_path())
        && dir
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with("eui-m7-"))
            .unwrap_or(false);
    if safe {
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn eui_bin() -> &'static str {
    env!("CARGO_BIN_EXE_eui")
}

struct ChildGuard(Child);

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self(child)
    }

    fn kill(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }

    #[cfg(unix)]
    fn pid(&self) -> u32 {
        self.0.id()
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        if self.0.try_wait().ok().flatten().is_none() {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
}

fn wait_exit_with_timeout(
    child: &mut Child,
    timeout: Duration,
) -> Option<std::process::ExitStatus> {
    let deadline = Instant::now() + timeout;
    loop {
        if let Ok(Some(st)) = child.try_wait() {
            return Some(st);
        }
        if Instant::now() >= deadline {
            return None;
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

#[cfg(feature = "serve")]
#[test]
fn serve_single_instance_tcp_and_graceful_exit() {
    let base = temp_base("serve");
    std::fs::create_dir_all(base.join("data/frontend")).unwrap();
    std::fs::write(base.join("data/frontend/index.html"), "<html>m7</html>").unwrap();
    // eui.toml 配置 + 环境变量覆盖（EUI_PORT=0 随机端口）。
    std::fs::write(
        base.join("eui.toml"),
        "[server]\nhost = \"0.0.0.0\"\nport = 1\nbase_uri = \"/\"\nunknown = 1\n",
    )
    .unwrap();

    let mut cmd = Command::new(eui_bin());
    cmd.arg("serve")
        .env("EUI_HOME", &base)
        .env("EUI_HOST", "127.0.0.1")
        .env("EUI_PORT", "0")
        .env("EUI_BASE_URI", "/")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = ChildGuard::new(cmd.spawn().expect("spawn eui serve"));
    let stdout = child.0.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    let read_result = reader.read_line(&mut line);
    assert!(read_result.is_ok(), "read serve stdout: {read_result:?}");
    let line = line.trim().to_string();
    let addr_str = line
        .strip_prefix("eui serve listening on ")
        .unwrap_or_else(|| panic!("unexpected serve output: {line:?}"));
    let addr: std::net::SocketAddr = addr_str.parse().expect("parse listen addr");

    // 真实 TCP 请求（HTTP/1.1）走组合根 → Dispatcher → ActionRouter。
    let request = "GET /api/settings/sys_info?keys=build_version HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n";
    let mut last_err = None;
    let mut response = String::new();
    for _ in 0..50 {
        match TcpStream::connect(addr) {
            Ok(mut stream) => {
                stream.write_all(request.as_bytes()).unwrap();
                stream.read_to_string(&mut response).unwrap();
                last_err = None;
                break;
            }
            Err(e) => {
                last_err = Some(e);
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
    if let Some(e) = last_err {
        panic!("connect to eui serve failed: {e}");
    }
    assert!(response.starts_with("HTTP/1.1 200 OK"), "{response}");
    assert!(response.contains("\"build_version\""), "{response}");

    // 第二个实例应被全局单实例锁拒绝并快速失败。
    let second = Command::new(eui_bin())
        .arg("serve")
        .env("EUI_HOME", &base)
        .env("EUI_HOST", "127.0.0.1")
        .env("EUI_PORT", "0")
        .output()
        .expect("spawn second serve");
    assert!(
        !second.status.success(),
        "second instance must fail: {second:?}"
    );
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&second.stdout),
        String::from_utf8_lossy(&second.stderr)
    );
    assert!(
        combined.contains("already running"),
        "expected already running message, got: {combined}"
    );

    // 优雅退出：Unix 发送 SIGTERM，断言成功退出；Windows 直接 kill 验证锁释放。
    #[cfg(unix)]
    {
        unsafe {
            libc::kill(child.pid() as i32, libc::SIGTERM);
        }
        let status = wait_exit_with_timeout(&mut child.0, Duration::from_secs(5))
            .expect("serve should exit after SIGTERM");
        assert!(status.success(), "serve graceful exit status: {status}");
    }
    #[cfg(not(unix))]
    {
        child.kill();
    }

    // 锁文件由内核建议锁释放，新实例可再次启动。
    let mut third = ChildGuard::new(
        Command::new(eui_bin())
            .arg("serve")
            .env("EUI_HOME", &base)
            .env("EUI_HOST", "127.0.0.1")
            .env("EUI_PORT", "0")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("spawn third serve"),
    );
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Ok(Some(st)) = third.0.try_wait() {
            panic!("third serve exited prematurely (lock not released): {st}");
        }
        if Instant::now() >= deadline {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    third.kill();

    cleanup(&base);
}

#[cfg(feature = "serve")]
#[test]
fn stop_subcommand_stops_serve_and_is_idempotent() {
    let base = temp_base("stop");
    std::fs::create_dir_all(base.join("data/frontend")).unwrap();
    std::fs::write(base.join("data/frontend/index.html"), "<html>m7</html>").unwrap();

    let mut cmd = Command::new(eui_bin());
    cmd.arg("serve")
        .env("EUI_HOME", &base)
        .env("EUI_HOST", "127.0.0.1")
        .env("EUI_PORT", "0")
        .env("EUI_BASE_URI", "/")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = ChildGuard::new(cmd.spawn().expect("spawn eui serve"));
    let stdout = child.0.stdout.take().unwrap();
    let mut reader = BufReader::new(stdout);
    let mut line = String::new();
    reader.read_line(&mut line).expect("read serve stdout");
    assert!(
        line.trim().starts_with("eui serve listening on "),
        "unexpected serve output: {line:?}"
    );

    // 运行中：eui stop 应停止进程并成功退出。
    let stop = Command::new(eui_bin())
        .arg("stop")
        .env("EUI_HOME", &base)
        .output()
        .expect("run eui stop");
    assert!(
        stop.status.success(),
        "eui stop failed: status={} stdout={} stderr={}",
        stop.status,
        String::from_utf8_lossy(&stop.stdout),
        String::from_utf8_lossy(&stop.stderr)
    );
    let status = wait_exit_with_timeout(&mut child.0, Duration::from_secs(5))
        .expect("serve should exit after eui stop");
    assert!(status.success(), "serve exit status: {status}");
    assert!(
        !base.join("data/server.pid.meta.json").exists(),
        "server pid metadata should be cleaned up"
    );

    // 未运行：幂等返回成功。
    let stop_again = Command::new(eui_bin())
        .arg("stop")
        .env("EUI_HOME", &base)
        .output()
        .expect("run eui stop again");
    assert!(
        stop_again.status.success(),
        "idempotent eui stop failed: {}",
        String::from_utf8_lossy(&stop_again.stderr)
    );
    let text = String::from_utf8_lossy(&stop_again.stdout);
    assert!(text.contains("未运行"), "unexpected stdout: {text}");

    cleanup(&base);
}

#[cfg(feature = "cgi")]
#[test]
fn cgi_subcommand_writes_cgi_response() {
    let base = temp_base("cgi");
    let output = Command::new(eui_bin())
        .arg("cgi")
        .env("EUI_HOME", &base)
        .env("REQUEST_METHOD", "GET")
        .env(
            "REQUEST_URI",
            "/cgi/ThirdParty/EasyTier-EUI/index.cgi/api/settings/sys_info",
        )
        .env("QUERY_STRING", "keys=build_version")
        .env("REMOTE_ADDR", "127.0.0.1")
        .env("HTTP_HOST", "localhost")
        .env("CONTENT_LENGTH", "0")
        .output()
        .expect("run eui cgi");
    assert!(
        output.status.success(),
        "cgi failed: status={} stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.starts_with("Status: 200 OK\r\n"), "{text}");
    assert!(text.contains("Content-Type: application/json; charset=utf-8"));
    assert!(text.contains("\"build_version\""), "{text}");
    cleanup(&base);
}

#[cfg(feature = "core-host")]
fn target_dir() -> PathBuf {
    std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target"))
}

#[cfg(feature = "core-host")]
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

#[cfg(feature = "core-host")]
fn ensure_mock_built() -> PathBuf {
    static ONCE: OnceLock<PathBuf> = OnceLock::new();
    ONCE.get_or_init(|| {
        let path = mock_lib_path();
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../Cargo.toml");
        let st = Command::new(cargo)
            .args(["build", "--manifest-path"])
            .arg(manifest)
            .args(["-p", "mock-easytier-ffi", "--offline"])
            .status()
            .expect("build mock cdylib");
        assert!(st.success(), "mock cdylib build failed");
        assert!(path.exists(), "mock lib missing: {path:?}");
        path
    })
    .clone()
}

#[cfg(feature = "core-host")]
#[test]
fn core_host_subcommand_serves_ipc_and_shuts_down() {
    use eui_core_host::ipc::HostOp;
    use eui_core_host::{endpoint_available, Endpoint, RpcFfiClient};

    let mock = ensure_mock_built();
    let base = temp_base("corehost");
    #[cfg(windows)]
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    #[cfg(windows)]
    let endpoint = Endpoint::named_pipe(format!(
        r"\\.\pipe\eui-m7-corehost-{}-{nanos}",
        std::process::id()
    ));
    #[cfg(unix)]
    let endpoint = Endpoint::unix_socket(base.join("data/runtime/core-host.sock"));
    #[cfg(windows)]
    let endpoint_arg = match &endpoint {
        Endpoint::NamedPipe(s) => s.clone(),
    };
    #[cfg(unix)]
    let endpoint_arg = match &endpoint {
        Endpoint::UnixSocket(p) => p.to_string_lossy().into_owned(),
    };

    let child = Command::new(eui_bin())
        .arg("core-host")
        .env("EUI_HOME", &base)
        .env("EUI_FFI_LIB", &mock)
        .env("EUI_CORE_HOST_ENDPOINT", &endpoint_arg)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn eui core-host");
    let mut child = ChildGuard::new(child);

    let deadline = Instant::now() + Duration::from_secs(10);
    while !endpoint_available(&endpoint) {
        if Instant::now() > deadline {
            let mut stderr = String::new();
            if let Some(mut e) = child.0.stderr.take() {
                let _ = e.read_to_string(&mut stderr);
            }
            panic!("eui core-host endpoint not ready within 10s; stderr={stderr}");
        }
        if let Ok(Some(st)) = child.0.try_wait() {
            panic!("eui core-host exited early: {st}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }

    let client = RpcFfiClient::new(endpoint.clone());
    // 经真实独立进程 + IPC 调用 mock FFI：status(starts false) → shutdown。
    let status = client
        .rpc_call(HostOp::Status, serde_json::json!({"profile": "demo"}))
        .expect("rpc status via core-host process");
    assert_eq!(status["running"], serde_json::json!(false));
    client.shutdown().expect("shutdown core-host");

    let st = wait_exit_with_timeout(&mut child.0, Duration::from_secs(5))
        .expect("core-host should exit after shutdown op");
    assert!(st.success(), "core-host exit status: {st}");
    // 退出后端点不可用。
    for _ in 0..50 {
        if !endpoint_available(&endpoint) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!endpoint_available(&endpoint));

    cleanup(&base);
}
