//! 三 transport 一致性：CGI / TCP HTTP / Unix Socket（+ 跨平台 http_wire 内存流）同一请求集响应一致。

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::EtAdapter;
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use eui_et::{CoreBackend, EtFacade};
use eui_http::auth::Env;
use eui_http::cgi::write_cgi;
use eui_http::dispatcher::Dispatcher;
use eui_http::http_wire::serve_http_stream;
use eui_http::HttpServer;
use eui_service::ActionRouter;
use serde_json::Value;

#[derive(Clone, Default)]
struct MockAdapter;

impl EtAdapter for MockAdapter {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Process
    }
    fn get_version(&self) -> Result<String, CoreError> {
        Ok("v2.7.0-test".into())
    }
    fn start_network(&self, _: &Path, _: &InstanceId) -> Result<(), CoreError> {
        Ok(())
    }
    fn stop_network(&self, _: &InstanceId) -> Result<(), CoreError> {
        Ok(())
    }
    fn status(&self, _: &InstanceId) -> Result<bool, CoreError> {
        Ok(false)
    }
    fn get_peers(&self, _: &InstanceId, _: PeerQuery) -> Result<Vec<PeerView>, CoreError> {
        Ok(vec![])
    }
    fn check_peers(&self, _: Vec<String>, _: Duration) -> Result<PeerCheckResult, CoreError> {
        Ok(PeerCheckResult {
            success: BTreeMap::new(),
            fail: vec![],
        })
    }
    fn change_log_level(&self, _: LogLevel) -> Result<(), CoreError> {
        Ok(())
    }
    fn get_logs(&self, _: LogQuery) -> Result<LogPage, CoreError> {
        Ok(LogPage {
            lines: String::new(),
            offset: 0,
            appending: false,
        })
    }
}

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

fn temp_layout(tag: &str) -> Layout {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = temp_root().join(format!(
        "eui-transport-{tag}-{}-{nanos}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    std::fs::create_dir_all(dir.join("data/frontend")).unwrap();
    std::fs::write(
        dir.join("data/frontend/index.html"),
        "<html>eui-transport</html>",
    )
    .unwrap();
    Layout::new(dir)
}

fn cleanup(layout: &Layout) {
    let dir = layout.base();
    let root = temp_root();
    let safe = dir.parent() == Some(root.as_path())
        && dir
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with("eui-transport-"))
            .unwrap_or(false);
    if safe {
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn make_dispatcher(layout: &Layout) -> Dispatcher {
    let facade = EtFacade::new(Box::new(MockAdapter));
    let router = ActionRouter::new(layout.clone(), facade);
    Dispatcher::new(layout.frontend_dir(), "/", Arc::new(router))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct ParsedResponse {
    status: u16,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

/// 解析 HTTP 响应文本（头 + 体字节）。
fn parse_http_response(raw: &[u8]) -> ParsedResponse {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("response header terminator");
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let body = raw[split + 4..].to_vec();
    let mut lines = head.lines();
    let status_line = lines.next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let mut headers = BTreeMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }
    ParsedResponse {
        status,
        headers,
        body,
    }
}

fn parse_cgi_response(raw: &[u8]) -> ParsedResponse {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .expect("cgi header terminator");
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let body = raw[split + 4..].to_vec();
    let mut status = 200u16;
    let mut headers = BTreeMap::new();
    for line in head.lines() {
        if let Some((k, v)) = line.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let val = v.trim().to_string();
            if key == "status" {
                status = val
                    .split_whitespace()
                    .next()
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
            } else {
                headers.insert(key, val);
            }
        }
    }
    ParsedResponse {
        status,
        headers,
        body,
    }
}

#[derive(Clone)]
struct TestCase {
    method: &'static str,
    uri: &'static str,
    body: &'static [u8],
}

const CASES: &[TestCase] = &[
    TestCase {
        method: "GET",
        uri: "/index.html",
        body: b"",
    },
    TestCase {
        method: "GET",
        uri: "/api/settings/sys_info?keys=build_version,platform",
        body: b"",
    },
    TestCase {
        method: "POST",
        uri: "/api/configs/parse_toml",
        body: b"{\"toml\":\"   \"}",
    },
    TestCase {
        method: "GET",
        uri: "/api/configs/list_config_files",
        body: b"",
    },
    TestCase {
        method: "GET",
        uri: "/api/nope/nope",
        body: b"",
    },
];

fn raw_http_request(case: &TestCase) -> Vec<u8> {
    let mut req = format!(
        "{} {} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n",
        case.method, case.uri
    );
    if !case.body.is_empty() {
        req.push_str("Content-Type: application/json\r\n");
        req.push_str(&format!("Content-Length: {}\r\n", case.body.len()));
    }
    req.push_str("\r\n");
    let mut bytes = req.into_bytes();
    bytes.extend_from_slice(case.body);
    bytes
}

fn cgi_transport(dispatcher: &Dispatcher, case: &TestCase) -> ParsedResponse {
    let mut env = Env::new();
    env.insert("REQUEST_METHOD".into(), case.method.into());
    env.insert("REQUEST_URI".into(), case.uri.into());
    env.insert("REMOTE_ADDR".into(), "127.0.0.1".into());
    env.insert("HTTP_HOST".into(), "localhost".into());
    if let Some((_, q)) = case.uri.split_once('?') {
        env.insert("QUERY_STRING".into(), q.into());
    }
    if !case.body.is_empty() {
        env.insert("CONTENT_TYPE".into(), "application/json".into());
        env.insert("CONTENT_LENGTH".into(), case.body.len().to_string());
    }
    let resp = dispatcher.handle(&env, case.body);
    let mut out = Vec::new();
    write_cgi(&resp, &mut out).unwrap();
    parse_cgi_response(&out)
}

fn tcp_transport(addr: std::net::SocketAddr, case: &TestCase) -> ParsedResponse {
    let mut stream = TcpStream::connect(addr).unwrap();
    stream.write_all(&raw_http_request(case)).unwrap();
    stream.flush().unwrap();
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).unwrap();
    parse_http_response(&buf)
}

/// 内存流（与 Unix Socket / TCP 共用 `serve_http_stream`），Windows 也可运行。
struct MemStream {
    input: Vec<u8>,
    pos: usize,
    output: Vec<u8>,
}

impl Read for MemStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let remain = &self.input[self.pos..];
        let n = remain.len().min(buf.len());
        buf[..n].copy_from_slice(&remain[..n]);
        self.pos += n;
        Ok(n)
    }
}

impl Write for MemStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.output.extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn wire_transport(dispatcher: &Dispatcher, case: &TestCase) -> ParsedResponse {
    let mut stream = MemStream {
        input: raw_http_request(case),
        pos: 0,
        output: Vec::new(),
    };
    serve_http_stream(
        dispatcher,
        &mut stream,
        Some("127.0.0.1".parse().unwrap()),
        false,
        false,
    );
    parse_http_response(&stream.output)
}

#[cfg(unix)]
fn unix_transport(sock: &Path, case: &TestCase) -> ParsedResponse {
    use std::os::unix::net::UnixStream;
    let mut stream = UnixStream::connect(sock).unwrap();
    stream.write_all(&raw_http_request(case)).unwrap();
    stream.flush().unwrap();
    let mut buf = Vec::new();
    stream.read_to_end(&mut buf).unwrap();
    parse_http_response(&buf)
}

fn normalize(mut resp: ParsedResponse) -> ParsedResponse {
    // 传输层自身头（长度/连接）不参与跨 transport 比较；语义头与正文必须一致。
    resp.headers.remove("content-length");
    resp.headers.remove("connection");
    resp.headers.remove("transfer-encoding");
    resp
}

#[test]
fn three_transports_return_identical_responses() {
    let layout = temp_layout("consistency");
    let dispatcher = make_dispatcher(&layout);
    let addr = HttpServer::new(make_dispatcher(&layout))
        .start("127.0.0.1", 0)
        .unwrap();

    #[cfg(unix)]
    let (sock_path, shutdown, uds_handle) = {
        use std::sync::atomic::AtomicBool;
        let sock = layout.data_dir().join("app.sock");
        let sd = Arc::new(AtomicBool::new(false));
        let sd2 = Arc::clone(&sd);
        let sock2 = sock.clone();
        let server = eui_http::UnixHttpServer::new(make_dispatcher(&layout));
        let h = std::thread::spawn(move || server.serve(&sock2, sd2).unwrap());
        for _ in 0..200 {
            if sock.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        (sock, sd, h)
    };

    for case in CASES {
        let cgi = normalize(cgi_transport(&dispatcher, case));
        let tcp = normalize(tcp_transport(addr, case));
        let wire = normalize(wire_transport(&dispatcher, case));
        assert_eq!(cgi, tcp, "CGI vs TCP mismatch for {}", case.uri);
        assert_eq!(cgi, wire, "CGI vs wire mismatch for {}", case.uri);
        #[cfg(unix)]
        {
            let uds = normalize(unix_transport(&sock_path, case));
            assert_eq!(cgi, uds, "CGI vs Unix socket mismatch for {}", case.uri);
        }
    }

    // 抽查一条 API 响应体确实为预期 JSON。
    let resp = wire_transport(&dispatcher, &CASES[1]);
    let json: Value = serde_json::from_slice(&resp.body).unwrap();
    assert_eq!(json["code"], 0);
    assert!(json["data"]["build_version"].is_string());

    #[cfg(unix)]
    {
        shutdown.store(true, std::sync::atomic::Ordering::SeqCst);
        uds_handle.join().unwrap();
        assert!(!sock_path.exists());
    }
    cleanup(&layout);
}
