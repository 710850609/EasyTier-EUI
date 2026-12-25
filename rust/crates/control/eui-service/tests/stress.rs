//! 本地压测/并发回归：轮询并发、日志 tail、下载流式，无锁竞争或数据损坏。
use std::collections::{BTreeMap, HashMap};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::EtAdapter;
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use eui_et::{CoreBackend, EtFacade};
use eui_http::dispatcher::Dispatcher;
use eui_http::request::{Method, Request};
use eui_http::response::{Body, Response};
use eui_service::ActionRouter;
use serde_json::Value;

#[derive(Clone, Default)]
struct MockAdapter {
    running: Arc<Mutex<HashMap<String, bool>>>,
}

impl EtAdapter for MockAdapter {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Process
    }
    fn get_version(&self) -> Result<String, CoreError> {
        Ok("2.7.1".into())
    }
    fn start_network(&self, _: &Path, instance: &InstanceId) -> Result<(), CoreError> {
        self.running
            .lock()
            .unwrap()
            .insert(instance.profile().to_string(), true);
        Ok(())
    }
    fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
        self.running
            .lock()
            .unwrap()
            .insert(instance.profile().to_string(), false);
        Ok(())
    }
    fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
        Ok(*self
            .running
            .lock()
            .unwrap()
            .get(instance.profile())
            .unwrap_or(&false))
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
            lines: "line1\n".into(),
            offset: 0,
            appending: false,
        })
    }
}

fn temp_layout(tag: &str) -> Layout {
    let dir = std::env::temp_dir().join(format!(
        "eui-stress-{}-{tag}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    Layout::new(dir)
}

fn make_dispatcher(layout: &Layout) -> Arc<Dispatcher> {
    let adapter = MockAdapter::default();
    let facade = EtFacade::new(Box::new(adapter));
    let router = ActionRouter::new(layout.clone(), facade);
    Arc::new(Dispatcher::new(
        layout.frontend_dir(),
        "/",
        Arc::new(router),
    ))
}

fn api_get(dispatcher: &Dispatcher, path: &str) -> Response {
    let req = Request {
        method: Method::Get,
        path: path.split('?').next().unwrap_or(path).to_string(),
        query: path
            .split_once('?')
            .map(|(_, q)| q.to_string())
            .unwrap_or_default(),
        headers: HashMap::new(),
        body: vec![],
        peer_addr: Some("127.0.0.1".parse().unwrap()),
        base_uri: "/".into(),
    };
    dispatcher.handle_request(&req)
}

fn response_json(resp: &Response) -> Value {
    match &resp.body {
        Body::Json(v) => v.clone(),
        other => panic!("expected JSON body, got {other:?}"),
    }
}

#[test]
fn concurrent_polling_and_log_tail_no_race() {
    let layout = temp_layout("poll");
    std::fs::write(
        layout.et_config_file("a.toml"),
        "instance_name = \"a.toml\"\nnetwork_identity = { network_name = \"n\", network_secret = \"s\" }\n",
    )
    .unwrap();
    let dispatcher = make_dispatcher(&layout);

    let log_path = layout.log_dir().join("app.log");
    let mut content = String::new();
    for i in 0..2000 {
        content.push_str(&format!("log line {i}\n"));
    }
    std::fs::write(&log_path, &content).unwrap();

    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let writer_path = log_path.clone();
    let writer_stop = Arc::clone(&stop);
    let writer = std::thread::spawn(move || {
        let mut n = 2000;
        while !writer_stop.load(Ordering::Relaxed) {
            use std::io::Write as _;
            if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&writer_path) {
                let _ = writeln!(f, "log line {n}");
            }
            n += 1;
            std::thread::sleep(Duration::from_millis(1));
        }
    });

    let mut handles = Vec::new();
    for _ in 0..8 {
        let d = Arc::clone(&dispatcher);
        let log_path = log_path.clone();
        handles.push(std::thread::spawn(move || {
            let mut last_offset = 0u64;
            for _ in 0..80 {
                for path in [
                    "/api/configs/list_config_files",
                    "/api/settings/sys_info?keys=build_version,platform",
                    "/api/monitor/get_logs?lines=20&offset=0",
                    "/api/monitor/list?profile=a.toml",
                ] {
                    let resp = api_get(&d, path);
                    assert_eq!(resp.status, 200, "path={path}");
                    let body = response_json(&resp);
                    assert_eq!(body["code"], 0, "path={path} body={body}");
                }
                // 并发读取日志 tail/增量，不应 panic/越界
                let page = eui_service::logs::read_log(&log_path, 50, 64 * 1024, 0);
                assert!(page.lines.starts_with("log line "));
                assert!(page.offset >= last_offset);
                last_offset = page.offset;
                let inc = eui_service::logs::read_log(&log_path, 50, 64 * 1024, page.offset);
                assert!(inc.offset >= page.offset);
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap();
    let _ = std::fs::remove_dir_all(layout.base());
}

#[test]
fn download_streaming_multiple_connections() {
    let payload_len = 1024 * 1024 + 123;
    let payload: Vec<u8> = (0..payload_len).map(|i| (i % 251) as u8).collect();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let connections = 4usize;

    let server_payload = payload.clone();
    let server = std::thread::spawn(move || {
        for _ in 0..connections {
            let (mut sock, _) = listener.accept().unwrap();
            let data = server_payload.clone();
            std::thread::spawn(move || {
                let mut req_buf = [0u8; 4096];
                let _ = sock.read(&mut req_buf);
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    data.len()
                );
                sock.write_all(header.as_bytes()).unwrap();
                sock.write_all(&data).unwrap();
                sock.flush().unwrap();
            });
        }
    });

    let mut handles = Vec::new();
    for idx in 0..connections {
        let url = format!("http://{addr}/artifact-{idx}.bin");
        let expected = payload.clone();
        handles.push(std::thread::spawn(move || {
            let layout = temp_layout(&format!("download-{idx}"));
            let cache = layout.data_dir().join("github_proxy.json");
            std::fs::create_dir_all(layout.data_dir()).unwrap();
            std::fs::write(&cache, r#"{"sources":[{"url":""}]}"#).unwrap();
            let dest = layout.download_dir().join(format!("artifact-{idx}.bin"));
            let progress_calls = Arc::new(AtomicUsize::new(0));
            let calls = Arc::clone(&progress_calls);
            eui_service::download::download_release_file_with_layout(
                &layout,
                &url,
                &dest,
                "stress",
                move |_percent, _desc| {
                    calls.fetch_add(1, Ordering::Relaxed);
                },
            )
            .expect("streaming download");
            assert_eq!(std::fs::read(&dest).unwrap(), expected);
            assert!(progress_calls.load(Ordering::Relaxed) > 0);
            let _ = std::fs::remove_dir_all(layout.base());
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    server.join().unwrap();
}
