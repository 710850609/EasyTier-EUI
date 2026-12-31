//! `api.js` 全量接口响应字段契约测试（离线网络模式，不发起真实出站请求）。
//!
//! 表驱动读取 `fixtures/api_response_contracts.json`，覆盖
//! `fixtures/api_endpoints.json` 中全部 76 个 `api.js` 端点，断言：
//! - HTTP 状态码与统一 `{code, data}` 外壳；
//! - `data` 类型、必需字段与基础类型、固定值、数组元素字段；
//! - 文件下载响应的 `Body::File` 与文件名契约；
//! - 契约 fixture 与 `api_endpoints.json` 的完整一致性。

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex, Once};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eui_config::settings::AppSettings;
use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::EtAdapter;
use eui_et::models::{
    LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerReach, PeerView,
};
use eui_et::{CoreBackend, EtFacade};
use eui_http::auth::Env;
use eui_http::dispatcher::Dispatcher;
use eui_http::response::{Body, Response};
use eui_service::{ActionRouter, AuthService};
use serde_json::{json, Value};

#[derive(Clone, Default)]
struct MockAdapter {
    running: Arc<Mutex<BTreeMap<String, bool>>>,
}

impl EtAdapter for MockAdapter {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Process
    }
    fn get_version(&self) -> Result<String, CoreError> {
        Ok("v2.7.0-deadbeef".into())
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
    fn check_peers(&self, uris: Vec<String>, _: Duration) -> Result<PeerCheckResult, CoreError> {
        let mut success = BTreeMap::new();
        for uri in uris {
            success.insert(
                uri.clone(),
                PeerReach {
                    relay: false,
                    hostname: "mock-peer".into(),
                    uri,
                    latency: 12,
                    dynamic: false,
                },
            );
        }
        Ok(PeerCheckResult {
            success,
            fail: vec![],
        })
    }
    fn change_log_level(&self, _: LogLevel) -> Result<(), CoreError> {
        Ok(())
    }
    fn get_logs(&self, _: LogQuery) -> Result<LogPage, CoreError> {
        Ok(LogPage {
            lines: "line1\n".to_string(),
            offset: 0,
            appending: false,
        })
    }
}

fn ensure_offline_network() {
    static INIT: Once = Once::new();
    INIT.call_once(|| {
        std::env::set_var("EUI_OFFLINE_NETWORK", "1");
    });
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn temp_layout(tag: &str) -> Layout {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("eui-contract-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    std::fs::create_dir_all(dir.join("frontend")).unwrap();
    Layout::new(dir)
}

fn cleanup(layout: &Layout) {
    let dir = layout.base();
    let safe = dir.parent() == Some(std::env::temp_dir().as_path())
        && dir
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with("eui-contract-"))
            .unwrap_or(false);
    if safe {
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn make_dispatcher(layout: &Layout) -> (Dispatcher, MockAdapter) {
    let adapter = MockAdapter::default();
    let facade = EtFacade::new(Box::new(adapter.clone()));
    let router = ActionRouter::new(layout.clone(), facade);
    let dispatcher = Dispatcher::new(layout.frontend_dir(), "/", Arc::new(router));
    (dispatcher, adapter)
}

fn seed_layout(layout: &Layout) {
    let now = now_ms();
    std::fs::write(
        layout.et_config_file("a.toml"),
        "instance_name = \"a.toml\"\n[network_identity]\nnetwork_name = \"n\"\nnetwork_secret = \"s\"\n",
    )
    .unwrap();
    std::fs::write(
        layout.et_release_file(),
        serde_json::to_vec(&json!({
            "update_time": now,
            "total_download": 100,
            "versions": [
                {
                    "version": "v2.7.0",
                    "prerelease": false,
                    "changelog": "stable changelog",
                    "download_count": 100,
                    "assets": {
                        "windows-x86_64": {
                            "download_url": "https://example.invalid/et-2.7.0.zip",
                            "download_count": 100
                        }
                    }
                },
                {
                    "version": "v2.8.0-rc1",
                    "prerelease": true,
                    "changelog": "pre changelog",
                    "download_count": 0,
                    "assets": {}
                }
            ]
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(
        layout.eui_release_file(),
        serde_json::to_vec(&json!({
            "update_time": now,
            "stars": 4321,
            "total_download": 55,
            "latest_release": {
                "version": "v1.2.3",
                "download_count": 54,
                "assets": {
                    "windows-x86_64": {
                        "download_url": "https://example.invalid/eui-1.2.3.zip",
                        "download_count": 54,
                        "file_name": "EasyTier-EUI-windows-x86_64-1.2.3.zip"
                    }
                },
                "changelog": "eui stable changelog"
            },
            "latest_prerelease": {
                "version": "v1.2.4-rc1",
                "download_count": 1,
                "assets": {},
                "changelog": "eui prerelease changelog"
            }
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(
        layout.peer_meta_file(),
        serde_json::to_vec(&json!({
            "downloadTime": now,
            "peers": {
                "tcp://1.2.3.4:11010": {
                    "uri": "tcp://1.2.3.4:11010",
                    "status": 1,
                    "owner": "tester"
                }
            }
        }))
        .unwrap(),
    )
    .unwrap();
    std::fs::write(
        layout.data_dir().join("github_proxy.json"),
        serde_json::to_vec(&json!({
            "create_time": now,
            "sources": [
                {"url": "https://ghfast.top", "delay": 0.1, "status": "ok"}
            ]
        }))
        .unwrap(),
    )
    .unwrap();

    let downloaded_file = layout.download_dir().join("result.apk");
    std::fs::create_dir_all(layout.download_dir()).unwrap();
    std::fs::write(&downloaded_file, b"result-bytes").unwrap();
    let download_tasks = layout.tasks_dir("download");
    std::fs::create_dir_all(&download_tasks).unwrap();
    std::fs::write(
        download_tasks.join("seed-done.json"),
        serde_json::to_vec(&json!({
            "task_id": "seed-done",
            "total_progress": 100,
            "current_progress": 100,
            "description": "done",
            "status": 1,
            "download_id": "seed-done",
            "file_path": downloaded_file.to_string_lossy(),
            "file_name": "result.apk"
        }))
        .unwrap(),
    )
    .unwrap();
    let update_tasks = layout.tasks_dir("update");
    std::fs::create_dir_all(&update_tasks).unwrap();
    std::fs::write(
        update_tasks.join("seed-update.json"),
        serde_json::to_vec(&json!({
            "task_id": "seed-update",
            "total_progress": 100,
            "current_progress": 100,
            "description": "done",
            "status": 1,
            "update_id": "seed-update",
            "update_version": "v1.2.4",
            "file_path": null
        }))
        .unwrap(),
    )
    .unwrap();
    let install_tasks = layout.tasks_dir("install_core");
    std::fs::create_dir_all(&install_tasks).unwrap();
    std::fs::write(
        install_tasks.join("seed-install.json"),
        serde_json::to_vec(&json!({
            "task_id": "seed-install",
            "total_progress": 100,
            "current_progress": 100,
            "description": "done",
            "status": 1,
            "install_id": "seed-install"
        }))
        .unwrap(),
    )
    .unwrap();

    std::fs::write(layout.log_dir().join("app.log"), b"hello log\n").unwrap();

    // 预置自定义 peer_source，避免离线刷新时访问 `_eui` 远端列表；
    // 预置访问密码为 `secret1`，保证 auth.login/get_download_token 成功链路可测。
    let settings = AppSettings {
        peer_source: Some(vec!["tcp://seed-peer:11010".to_string()]),
        ..Default::default()
    };
    settings.save(&layout.setting_file()).unwrap();
    AuthService::new(layout.clone())
        .set_password("secret1")
        .unwrap();
}

fn dispatch_case(dispatcher: &Dispatcher, case: &Value) -> Response {
    let method = case["method"].as_str().unwrap();
    let path = case["path"].as_str().unwrap();
    let api_path = if path.starts_with("/api/") {
        path.to_string()
    } else {
        format!("/api{path}")
    };
    let query = case.get("query").and_then(Value::as_str);
    let uri = match query {
        Some(q) => format!("{api_path}?{q}"),
        None => api_path,
    };
    let mut env = Env::new();
    env.insert("REQUEST_METHOD".into(), method.into());
    env.insert("REQUEST_URI".into(), uri);
    env.insert("REMOTE_ADDR".into(), "127.0.0.1".into());
    env.insert("HTTP_HOST".into(), "127.0.0.1:5666".into());
    if let Some(q) = query {
        env.insert("QUERY_STRING".into(), q.into());
    }
    let body = if method == "POST" {
        env.insert("CONTENT_TYPE".into(), "application/json".into());
        serde_json::to_vec(case.get("body").unwrap_or(&json!({}))).unwrap()
    } else {
        Vec::new()
    };
    dispatcher.handle(&env, &body)
}

fn get_path<'a>(value: &'a Value, path: &str) -> Option<&'a Value> {
    let mut current = value;
    for part in path.split('.') {
        current = current.get(part)?;
    }
    Some(current)
}

fn assert_type(value: &Value, expected: &str, ctx: &str) {
    match expected {
        "null" => assert!(value.is_null(), "{ctx}: expected null, got {value}"),
        "bool" => assert!(value.is_boolean(), "{ctx}: expected bool, got {value}"),
        "number" => assert!(value.is_number(), "{ctx}: expected number, got {value}"),
        "string" => assert!(value.is_string(), "{ctx}: expected string, got {value}"),
        "array" => assert!(value.is_array(), "{ctx}: expected array, got {value}"),
        "object" => assert!(value.is_object(), "{ctx}: expected object, got {value}"),
        "any" => {}
        other => panic!("{ctx}: unsupported expected type {other}"),
    }
}

fn assert_non_empty(value: &Value, ctx: &str) {
    match value {
        Value::Null => panic!("{ctx}: expected non-empty value, got null"),
        Value::Bool(b) => assert!(*b, "{ctx}: expected true"),
        Value::Number(n) => assert!(
            n.as_f64().map(|f| f != 0.0).unwrap_or(false),
            "{ctx}: expected non-zero number"
        ),
        Value::String(s) => assert!(!s.is_empty(), "{ctx}: expected non-empty string"),
        Value::Array(a) => assert!(!a.is_empty(), "{ctx}: expected non-empty array"),
        Value::Object(o) => assert!(!o.is_empty(), "{ctx}: expected non-empty object"),
    }
}

fn validate_fields(data: &Value, fields: &serde_json::Map<String, Value>, ctx: &str) {
    for (field, expected_type) in fields {
        let expected_type = expected_type
            .as_str()
            .unwrap_or_else(|| panic!("{ctx}: field {field} type must be string"));
        let value = get_path(data, field)
            .unwrap_or_else(|| panic!("{ctx}: missing required field `{field}` in {data}"));
        assert_type(value, expected_type, &format!("{ctx}: field `{field}`"));
    }
}

fn validate_contract(resp: &Response, expect: &Value, ctx: &str) {
    let expected_status = expect["status"].as_u64().unwrap_or(200) as u16;
    assert_eq!(
        resp.status, expected_status,
        "{ctx}: unexpected HTTP status, body={:?}",
        resp.body
    );
    let kind = expect["kind"].as_str().unwrap_or("json");
    match kind {
        "file" => {
            let Body::File(file) = &resp.body else {
                panic!("{ctx}: expected Body::File, got {:?}", resp.body);
            };
            assert!(
                file.path.exists(),
                "{ctx}: file response path does not exist: {:?}",
                file.path
            );
            if let Some(name) = expect.get("download_name").and_then(Value::as_str) {
                assert_eq!(
                    file.download_name.as_deref(),
                    Some(name),
                    "{ctx}: download_name"
                );
            }
            if let Some(prefix) = expect.get("download_name_prefix").and_then(Value::as_str) {
                let actual = file.download_name.as_deref().unwrap_or("");
                assert!(
                    actual.starts_with(prefix),
                    "{ctx}: download_name `{actual}` must start with `{prefix}`"
                );
            }
            if let Some(suffix) = expect.get("download_name_suffix").and_then(Value::as_str) {
                let actual = file.download_name.as_deref().unwrap_or("");
                assert!(
                    actual.ends_with(suffix),
                    "{ctx}: download_name `{actual}` must end with `{suffix}`"
                );
            }
        }
        "json" => {
            let Body::Json(body) = &resp.body else {
                panic!("{ctx}: expected Body::Json, got {:?}", resp.body);
            };
            let obj = body
                .as_object()
                .unwrap_or_else(|| panic!("{ctx}: response is not a JSON object: {body}"));
            assert!(obj.contains_key("code"), "{ctx}: missing `code` in {body}");
            assert!(obj.contains_key("data"), "{ctx}: missing `data` in {body}");
            if let Some(code) = expect.get("code").and_then(Value::as_i64) {
                assert_eq!(
                    body["code"].as_i64(),
                    Some(code),
                    "{ctx}: unexpected code in {body}"
                );
            }
            let data = &body["data"];
            if let Some(data_type) = expect.get("data_type").and_then(Value::as_str) {
                assert_type(data, data_type, &format!("{ctx}: data"));
            }
            if expect.get("data_non_empty").and_then(Value::as_bool) == Some(true) {
                assert_non_empty(data, &format!("{ctx}: data"));
            }
            if let Some(expected) = expect.get("data_equals") {
                assert_eq!(data, expected, "{ctx}: unexpected data");
            }
            if let Some(fields) = expect.get("required_fields").and_then(Value::as_object) {
                let object = data.as_object().unwrap_or_else(|| {
                    panic!("{ctx}: data must be object for required_fields, got {data}")
                });
                validate_fields(&Value::Object(object.clone()), fields, ctx);
            }
            if let Some(fields) = expect.get("array_item_fields").and_then(Value::as_object) {
                let arr = data.as_array().unwrap_or_else(|| {
                    panic!("{ctx}: data must be array for array_item_fields, got {data}")
                });
                for (index, item) in arr.iter().enumerate() {
                    validate_fields(item, fields, &format!("{ctx}: item[{index}]"));
                }
            }
            if let Some(values) = expect.get("field_values").and_then(Value::as_object) {
                for (field, expected) in values {
                    let actual = get_path(data, field)
                        .unwrap_or_else(|| panic!("{ctx}: missing field `{field}` in {data}"));
                    assert_eq!(actual, expected, "{ctx}: field `{field}`");
                }
            }
            if let Some(fields) = expect.get("non_empty_fields").and_then(Value::as_array) {
                for field in fields {
                    let field = field
                        .as_str()
                        .unwrap_or_else(|| panic!("{ctx}: non-empty field must be string"));
                    let actual = get_path(data, field).unwrap_or_else(|| {
                        panic!("{ctx}: missing non-empty field `{field}` in {data}")
                    });
                    assert_non_empty(actual, &format!("{ctx}: field `{field}`"));
                }
            }
            if let Some(headers) = expect.get("required_headers").and_then(Value::as_array) {
                for header in headers {
                    let header = header
                        .as_str()
                        .unwrap_or_else(|| panic!("{ctx}: header name must be string"));
                    let value = resp
                        .headers
                        .get(header)
                        .unwrap_or_else(|| panic!("{ctx}: missing response header `{header}`"));
                    assert!(
                        !value.is_empty(),
                        "{ctx}: response header `{header}` is empty"
                    );
                }
            }
        }
        other => panic!("{ctx}: unsupported expectation kind {other}"),
    }
}

fn fixture(name: &str) -> Value {
    let raw = match name {
        "api_endpoints.json" => include_str!("fixtures/api_endpoints.json"),
        "api_response_contracts.json" => include_str!("fixtures/api_response_contracts.json"),
        other => panic!("unknown fixture {other}"),
    };
    serde_json::from_str(raw).unwrap_or_else(|e| panic!("invalid fixture {name}: {e}"))
}

#[test]
fn response_contracts_cover_api_manifest_exactly() {
    let manifest = fixture("api_endpoints.json");
    let contracts = fixture("api_response_contracts.json");
    assert_eq!(contracts["offline_network"], json!(true));

    let endpoints = manifest["endpoints"].as_array().unwrap();
    let cases = contracts["cases"].as_array().unwrap();
    assert_eq!(manifest["count"].as_u64(), Some(76));
    assert_eq!(contracts["count"].as_u64(), Some(cases.len() as u64));
    assert_eq!(cases.len(), 76);

    let endpoint_set: BTreeSet<(String, String)> = endpoints
        .iter()
        .map(|e| {
            (
                e["method"].as_str().unwrap().to_string(),
                e["path"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let case_set: BTreeSet<(String, String)> = cases
        .iter()
        .map(|c| {
            (
                c["method"].as_str().unwrap().to_string(),
                c["path"].as_str().unwrap().to_string(),
            )
        })
        .collect();

    assert_eq!(
        endpoint_set.len(),
        endpoints.len(),
        "api_endpoints.json contains duplicate method/path entries"
    );
    assert_eq!(
        case_set.len(),
        cases.len(),
        "api_response_contracts.json contains duplicate method/path entries"
    );
    assert_eq!(
        case_set, endpoint_set,
        "api_response_contracts.json must cover every api_endpoints.json endpoint exactly"
    );

    for case in cases {
        let ctx = format!(
            "{} {}",
            case["method"].as_str().unwrap_or("?"),
            case["path"].as_str().unwrap_or("?")
        );
        let expect = case
            .get("expect")
            .and_then(Value::as_object)
            .unwrap_or_else(|| panic!("{ctx}: missing expect object"));
        let kind = expect.get("kind").and_then(Value::as_str).unwrap_or("json");
        assert!(
            kind == "json" || kind == "file",
            "{ctx}: unsupported expectation kind {kind}"
        );
        if kind == "json" {
            assert!(
                expect.contains_key("code"),
                "{ctx}: json expectation missing code"
            );
            assert!(
                expect.contains_key("data_type"),
                "{ctx}: json expectation missing data_type"
            );
        }
    }
}

#[test]
fn response_contracts_hold_for_all_api_endpoints() {
    ensure_offline_network();
    let contracts = fixture("api_response_contracts.json");
    let layout = temp_layout("all");
    seed_layout(&layout);
    let (dispatcher, _adapter) = make_dispatcher(&layout);

    let mut background_download_ids = Vec::new();
    for case in contracts["cases"].as_array().unwrap() {
        let method = case["method"].as_str().unwrap();
        let path = case["path"].as_str().unwrap();
        let ctx = format!("{method} {path}");
        let resp = dispatch_case(&dispatcher, case);
        validate_contract(&resp, &case["expect"], &ctx);

        if path == "/windows/download_mgr_pro" {
            if let Body::Json(body) = &resp.body {
                if let Some(id) = body["data"]["download_id"].as_str() {
                    background_download_ids.push(id.to_string());
                }
            }
        }
    }

    assert_eq!(background_download_ids.len(), 2);
    let deadline = Instant::now() + Duration::from_secs(10);
    for id in background_download_ids {
        loop {
            match eui_service::download::download_state(&layout, &id) {
                Ok(Some(state)) if state.base.status != 0 => break,
                Ok(_) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(_) => panic!("windows background download task `{id}` did not finish"),
                Err(err) => panic!("failed to read background task `{id}`: {err}"),
            }
        }
    }

    cleanup(&layout);
}
