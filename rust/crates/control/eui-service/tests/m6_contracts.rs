//! M6 控制面契约测试：HTTPS 证书开关、日志热重载、AttemptGuard 跨进程持久化、
//! 新迁移 P1 端点（peers / et_core / et_app / et_eui / windows / stun）路由级契约与错误码区分。

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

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
use eui_http::request::{Method, Request};
use eui_http::response::{Body, Response};
use eui_service::i18n::message;
use eui_service::ActionRouter;
use serde_json::{json, Value};

#[derive(Clone, Default)]
struct MockAdapter {
    running: Arc<Mutex<HashMap<String, bool>>>,
    fail_peers: Arc<Mutex<bool>>,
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
        if *self.fail_peers.lock().unwrap() {
            return Err(CoreError::CoreNotRunning("mock monitor failure".into()));
        }
        Ok(vec![])
    }
    fn check_peers(&self, uris: Vec<String>, _: Duration) -> Result<PeerCheckResult, CoreError> {
        let mut success = BTreeMap::new();
        for uri in &uris {
            success.insert(
                uri.clone(),
                PeerReach {
                    relay: false,
                    hostname: "mock-peer".into(),
                    uri: uri.clone(),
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
            lines: String::new(),
            offset: 0,
            appending: false,
        })
    }
}

fn temp_layout(tag: &str) -> Layout {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("eui-m6-{tag}-{}-{nanos}", std::process::id()));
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
            .map(|s| s.starts_with("eui-m6-"))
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

fn base_env(method: &str, uri: &str, remote: &str) -> Env {
    let mut env = Env::new();
    env.insert("REQUEST_METHOD".into(), method.into());
    env.insert("REQUEST_URI".into(), uri.into());
    env.insert("REMOTE_ADDR".into(), remote.into());
    env.insert("HTTP_HOST".into(), "127.0.0.1:5666".into());
    if let Some((_, q)) = uri.split_once('?') {
        env.insert("QUERY_STRING".into(), q.into());
    }
    env
}

fn post_json(dispatcher: &Dispatcher, uri: &str, remote: &str, body: &Value) -> Response {
    let mut env = base_env("POST", uri, remote);
    env.insert("CONTENT_TYPE".into(), "application/json".into());
    let bytes = serde_json::to_vec(body).unwrap();
    dispatcher.handle(&env, &bytes)
}

fn get(dispatcher: &Dispatcher, uri: &str, remote: &str) -> Response {
    dispatcher.handle(&base_env("GET", uri, remote), &[])
}

fn body_json(resp: &Response) -> Value {
    match &resp.body {
        Body::Json(v) => v.clone(),
        other => panic!("expected json body, got {other:?}"),
    }
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

#[test]
fn https_setting_generates_cert_and_persists() {
    let layout = temp_layout("https");
    let (dispatcher, _) = make_dispatcher(&layout);
    let local = "127.0.0.1";

    let resp = post_json(
        &dispatcher,
        "/api/settings/set_https_enabled",
        local,
        &json!({"enabled": true}),
    );
    assert_eq!(resp.status, 200, "{resp:?}");
    assert_eq!(body_json(&resp)["data"], json!({"enabled": true}));
    assert!(layout.https_cert_file().exists());
    assert!(layout.https_key_file().exists());
    let cert = std::fs::read_to_string(layout.https_cert_file()).unwrap();
    let key = std::fs::read_to_string(layout.https_key_file()).unwrap();
    assert!(cert.starts_with("-----BEGIN CERTIFICATE-----"));
    assert!(key.starts_with("-----BEGIN PRIVATE KEY-----"));
    let settings = AppSettings::load(&layout.setting_file()).unwrap();
    assert_eq!(settings.https_enabled, Some(true));

    let resp = get(&dispatcher, "/api/settings/sys_info", local);
    assert_eq!(body_json(&resp)["data"]["https_enabled"], json!(true));

    // 再次启用强制重签（文件内容应变化）。
    let resp = post_json(
        &dispatcher,
        "/api/settings/set_https_enabled",
        local,
        &json!({"enabled": true}),
    );
    assert_eq!(body_json(&resp)["data"], json!({"enabled": true}));
    let cert2 = std::fs::read_to_string(layout.https_cert_file()).unwrap();
    assert_ne!(cert, cert2);

    let resp = post_json(
        &dispatcher,
        "/api/settings/set_https_enabled",
        local,
        &json!({"enabled": false}),
    );
    assert_eq!(body_json(&resp)["data"], json!({"enabled": false}));
    let settings = AppSettings::load(&layout.setting_file()).unwrap();
    assert_eq!(settings.https_enabled, Some(false));
    cleanup(&layout);
}

#[test]
fn log_level_action_hot_reloads_logger() {
    let layout = temp_layout("logreload");
    let (dispatcher, _) = make_dispatcher(&layout);
    let local = "127.0.0.1";
    eui_platform::logging::init_logging(&layout.log_dir(), tracing::Level::WARN);

    tracing::debug!("probe-before-reload-should-not-appear");
    let resp = post_json(
        &dispatcher,
        "/api/settings/set_log_level",
        local,
        &json!({"log_level": "DEBUG"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let settings = AppSettings::load(&layout.setting_file()).unwrap();
    assert_eq!(settings.log_level.as_deref(), Some("debug"));
    tracing::debug!("probe-after-reload-visible");
    // 让日志 writer 落盘。
    std::thread::sleep(Duration::from_millis(50));
    let log_text = std::fs::read_to_string(layout.log_dir().join("app.log")).unwrap_or_default();
    assert!(
        log_text.contains("probe-after-reload-visible"),
        "热调级后 debug 日志应写入 app.log: {log_text}"
    );
    assert!(!log_text.contains("probe-before-reload-should-not-appear"));
    cleanup(&layout);
}

#[test]
fn attempt_guard_persists_lockout_across_cgi_processes() {
    let layout = temp_layout("attempt");
    let dispatcher1 = make_dispatcher(&layout).0;
    let local = "127.0.0.1";
    let remote = "198.51.100.55";
    let resp = post_json(
        &dispatcher1,
        "/api/auth/set_password",
        local,
        &json!({"password": "secret1"}),
    );
    assert_eq!(body_json(&resp)["data"]["enabled"], json!(true));

    for attempt in 1..=7 {
        let resp = post_json(
            &dispatcher1,
            "/api/auth/login",
            remote,
            &json!({"password": "wrong"}),
        );
        if attempt < 7 {
            assert_eq!(resp.status, 401, "attempt {attempt}");
            assert!(resp.headers.contains_key("Retry-After"));
        } else {
            assert_eq!(resp.status, 429, "attempt {attempt}");
            let retry: i64 = resp.headers.get("Retry-After").unwrap().parse().unwrap();
            assert!(retry >= 0);
        }
    }
    assert!(layout.attempt_guard_file().exists());

    // 模拟 CGI 新进程：重建 Dispatcher/AuthService，锁定状态应从文件恢复。
    let dispatcher2 = make_dispatcher(&layout).0;
    let resp = post_json(
        &dispatcher2,
        "/api/auth/login",
        remote,
        &json!({"password": "secret1"}),
    );
    assert_eq!(resp.status, 429, "跨进程仍应锁定");
    assert!(resp.headers.contains_key("Retry-After"));

    // 另一个 IP 不受影响。
    let resp = post_json(
        &dispatcher2,
        "/api/auth/login",
        "198.51.100.56",
        &json!({"password": "secret1"}),
    );
    assert_eq!(resp.status, 200);
    cleanup(&layout);
}

fn seed_caches(layout: &Layout) {
    let now = now_ms();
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
    let eui_info = json!({
        "update_time": now,
        "stars": 4321,
        "total_download": 55,
        "versions": [
            {
                "version": "v1.2.3",
                "prerelease": false,
                "changelog": "eui changelog",
                "assets": {}
            }
        ]
    });
    std::fs::write(
        layout.eui_release_file(),
        serde_json::to_vec(&eui_info).unwrap(),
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
}

#[test]
fn migrated_endpoints_route_contracts_and_error_codes() {
    let layout = temp_layout("contracts");
    seed_caches(&layout);
    std::fs::write(
        layout.et_config_file("a.toml"),
        "[network_identity]\nnetwork_name = \"n\"\nnetwork_secret = \"s\"\n",
    )
    .unwrap();
    let (dispatcher, adapter) = make_dispatcher(&layout);
    let local = "127.0.0.1";

    // ── et_core: version_list / version_changelog / install / progress ────────
    let resp = get(&dispatcher, "/api/et_core/version_list", local);
    assert_eq!(body_json(&resp)["code"], json!(0));
    let versions = body_json(&resp)["data"]["versions"]
        .as_array()
        .unwrap()
        .clone();
    assert_eq!(versions.len(), 2);
    assert!(versions[0].get("assets").is_none());
    assert!(versions[0].get("changelog").is_none());

    let resp = get(&dispatcher, "/api/et_core/version_changelog", local);
    assert_eq!(resp.status, 200);
    assert_eq!(body_json(&resp)["code"], json!(1));
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(
            eui_http::Lang::ZhCn,
            "validate.version_required",
            &[]
        ))
    );
    let resp = get(
        &dispatcher,
        "/api/et_core/version_changelog?version=v2.7.0",
        local,
    );
    assert_eq!(body_json(&resp)["data"], json!("stable changelog"));
    let resp = get(
        &dispatcher,
        "/api/et_core/version_changelog?version=unknown",
        local,
    );
    assert_eq!(body_json(&resp)["data"], json!(""));

    let resp = post_json(&dispatcher, "/api/et_core/install", local, &json!({}));
    assert_eq!(resp.status, 200);
    assert_eq!(body_json(&resp)["code"], json!(1));
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(eui_http::Lang::ZhCn, "download.id_required", &[]))
    );
    let resp = get(&dispatcher, "/api/et_core/get_install_progress", local);
    assert_eq!(body_json(&resp)["code"], json!(1));
    let resp = get(
        &dispatcher,
        "/api/et_core/get_install_progress?install_id=nope",
        local,
    );
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(
            eui_http::Lang::ZhCn,
            "download.task_not_found",
            &[]
        ))
    );

    // ── et_app ────────────────────────────────────────────────────────────────
    let resp = get(&dispatcher, "/api/et_app/get_download_url", local);
    assert_eq!(body_json(&resp)["code"], json!(1));
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(eui_http::Lang::ZhCn, "validate.arch_required", &[]))
    );
    let resp = get(
        &dispatcher,
        "/api/et_app/get_download_url?arch=windows&type=x86_64&prerelease=false",
        local,
    );
    assert_eq!(
        body_json(&resp)["data"],
        json!("https://example.invalid/et-2.7.0.zip")
    );
    let resp = get(
        &dispatcher,
        "/api/et_app/get_download_url?arch=linux&type=x86_64&prerelease=false",
        local,
    );
    assert_eq!(body_json(&resp)["code"], json!(1));
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(
            eui_http::Lang::ZhCn,
            "download.platform_arch_not_found",
            &[("arch", "linux"), ("type", "x86_64")]
        ))
    );

    // ── et_eui: release/stars/error paths + download_result / 500 语义 ───────
    let resp = get(
        &dispatcher,
        "/api/et_eui/get_release_info?no_assets=true",
        local,
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    assert_eq!(
        body_json(&resp)["data"]["versions"][0]["version"],
        json!("v1.2.3")
    );
    let resp = get(&dispatcher, "/api/et_eui/get_repo_stars", local);
    assert_eq!(body_json(&resp)["data"]["stars"], json!(4321));
    assert!(body_json(&resp)["data"]["update_time"].is_number());
    // update 非法 ver_tag 走 Python `raise HttpResponse` → HTTP 500 {code:1}
    let resp = post_json(
        &dispatcher,
        "/api/et_eui/update",
        local,
        &json!({"ver_tag": "bad"}),
    );
    assert_eq!(resp.status, 500);
    assert_eq!(body_json(&resp)["code"], json!(1));
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(
            eui_http::Lang::ZhCn,
            "update.invalid_version_tag",
            &[("ver_tag", "bad")]
        ))
    );
    let resp = get(&dispatcher, "/api/et_eui/get_update_progress", local);
    assert_eq!(resp.status, 500);
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(eui_http::Lang::ZhCn, "download.id_required", &[]))
    );
    let resp = get(&dispatcher, "/api/et_eui/get_download_progress", local);
    assert_eq!(resp.status, 500);
    let resp = get(&dispatcher, "/api/et_eui/download_result", local);
    assert_eq!(resp.status, 500);
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(eui_http::Lang::ZhCn, "download.id_required", &[]))
    );
    let resp = post_json(
        &dispatcher,
        "/api/et_eui/download_easytier_eui",
        local,
        &json!({}),
    );
    assert_eq!(resp.status, 500);

    // ── windows: progress/result 错误路径 ────────────────────────────────────
    let resp = get(
        &dispatcher,
        "/api/windows/get_download_mgr_pro_progress",
        local,
    );
    assert_eq!(resp.status, 500);
    let resp = get(
        &dispatcher,
        "/api/windows/get_download_mgr_pro_progress?download_id=nope",
        local,
    );
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(
            eui_http::Lang::ZhCn,
            "download.task_not_found",
            &[]
        ))
    );
    let resp = get(&dispatcher, "/api/windows/download_mgr_pro_result", local);
    assert_eq!(resp.status, 500);

    // ── 完成/未完成下载任务落盘状态 → 结果下载流式响应 ─────────────────────────
    let downloaded_file = layout.download_dir().join("app-release.zip");
    std::fs::create_dir_all(layout.download_dir()).unwrap();
    std::fs::write(&downloaded_file, b"zip-bytes-123").unwrap();
    let tasks_dir = layout.tasks_dir("download");
    std::fs::create_dir_all(&tasks_dir).unwrap();
    let done_state = json!({
        "task_id": "done1",
        "total_progress": 100,
        "current_progress": 100,
        "description": "done",
        "status": 1,
        "download_id": "done1",
        "file_path": downloaded_file.to_string_lossy(),
        "file_name": "app-release.zip"
    });
    std::fs::write(
        tasks_dir.join("done1.json"),
        serde_json::to_vec(&done_state).unwrap(),
    )
    .unwrap();
    let running_state = json!({
        "task_id": "run1",
        "total_progress": 100,
        "current_progress": 50,
        "description": "downloading",
        "status": 0,
        "worker_pid": std::process::id(),
        "download_id": "run1",
        "file_path": null,
        "file_name": null
    });
    std::fs::write(
        tasks_dir.join("run1.json"),
        serde_json::to_vec(&running_state).unwrap(),
    )
    .unwrap();

    let resp = get(
        &dispatcher,
        "/api/et_eui/get_download_progress?download_id=done1",
        local,
    );
    let progress = body_json(&resp)["data"].clone();
    assert_eq!(progress["current_progress"], json!(100));
    assert_eq!(progress["status"], json!(1));
    assert!(progress.get("file_path").is_none());

    let resp = get(
        &dispatcher,
        "/api/et_eui/download_result?download_id=done1",
        local,
    );
    assert_eq!(resp.status, 200);
    match &resp.body {
        Body::File(f) => {
            assert_eq!(f.download_name.as_deref(), Some("app-release.zip"));
            assert_eq!(f.path, downloaded_file);
        }
        other => panic!("expected file body, got {other:?}"),
    }
    // windows 也复用同一结果下载任务
    let resp = get(
        &dispatcher,
        "/api/windows/download_mgr_pro_result?download_id=done1",
        local,
    );
    assert!(matches!(resp.body, Body::File(_)));
    // 未完成任务 → 500 download.not_completed
    let resp = get(
        &dispatcher,
        "/api/et_eui/download_result?download_id=run1",
        local,
    );
    assert_eq!(resp.status, 500);
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(eui_http::Lang::ZhCn, "download.not_completed", &[]))
    );
    let resp = get(
        &dispatcher,
        "/api/windows/download_mgr_pro_result?download_id=run1",
        local,
    );
    assert_eq!(resp.status, 500);

    // ── peers: source / public_peers / check_peers ───────────────────────────
    let resp = get(&dispatcher, "/api/peers/get_peer_source", local);
    assert_eq!(body_json(&resp)["data"], json!(["_eui"]));
    let resp = get(&dispatcher, "/api/peers/get_eui_peer_source", local);
    assert_eq!(body_json(&resp)["data"], json!({"source": ""}));
    let resp = get(&dispatcher, "/api/peers/public_peers?profile=a.toml", local);
    assert_eq!(body_json(&resp)["code"], json!(0));
    let list = body_json(&resp)["data"].as_array().unwrap().clone();
    assert!(list.iter().any(|p| p["uri"] == "tcp://1.2.3.4:11010"));
    let resp = get(&dispatcher, "/api/peers/check_peers?profile=a.toml", local);
    assert_eq!(body_json(&resp)["code"], json!(0));
    let checked = body_json(&resp)["data"].as_array().unwrap().clone();
    assert!(checked
        .iter()
        .any(|p| p["uri"] == "tcp://1.2.3.4:11010" && p["status"] == 1 && p["latency"] == 12));

    // ── stun: 保存/冲突/版本/错误路径 ────────────────────────────────────────
    let resp = get(&dispatcher, "/api/stun/list_stun", local);
    assert_eq!(body_json(&resp)["data"], json!([]));
    let resp = get(&dispatcher, "/api/stun/natmap_version", local);
    assert_eq!(
        body_json(&resp)["data"],
        json!({"exists_natmap": false, "current_version": null})
    );
    let resp = post_json(&dispatcher, "/api/stun/save_stun", local, &json!({}));
    assert_eq!(body_json(&resp)["code"], json!(1));
    let resp = post_json(
        &dispatcher,
        "/api/stun/save_stun",
        local,
        &json!({"config": {"stunConfig": {"listenProtocol": "ws", "listenPort": 18080}}}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let stun_id = body_json(&resp)["data"]["id"].as_str().unwrap().to_string();
    let resp = get(&dispatcher, "/api/stun/list_stun", local);
    assert_eq!(body_json(&resp)["data"].as_array().unwrap().len(), 1);
    let resp = post_json(&dispatcher, "/api/stun/stop_stun", local, &json!({}));
    assert_eq!(body_json(&resp)["code"], json!(1));
    let resp = post_json(
        &dispatcher,
        "/api/stun/delete_stun",
        local,
        &json!({"id": stun_id}),
    );
    assert_eq!(body_json(&resp)["data"], json!({"success": true}));
    let resp = post_json(
        &dispatcher,
        "/api/stun/delete_stun",
        local,
        &json!({"id": "missing"}),
    );
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(eui_http::Lang::ZhCn, "stun.configNotFound", &[]))
    );

    // ── 业务错误 HTTP 200 vs 服务端内部错误 HTTP 500 ──────────────────────────
    let resp = get(
        &dispatcher,
        "/api/configs/get_toml?profile=missing.toml",
        local,
    );
    assert_eq!(resp.status, 200);
    assert_eq!(body_json(&resp)["code"], json!(1));
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(
            eui_http::Lang::ZhCn,
            "validate.config_not_found",
            &[("profile", "missing.toml")]
        ))
    );
    *adapter.fail_peers.lock().unwrap() = true;
    let resp = get(&dispatcher, "/api/monitor/list?profile=a.toml", local);
    assert_eq!(resp.status, 500);
    assert_eq!(body_json(&resp)["code"], json!(1));
    assert!(body_json(&resp)["data"]
        .as_str()
        .unwrap()
        .contains("mock monitor failure"));

    // 未知 API → 404
    let resp = get(&dispatcher, "/api/nope/nope", local);
    assert_eq!(resp.status, 404);

    // 额外确认 request 构造路径（HTTP Request 等价）
    let req = Request {
        method: Method::Get,
        path: "/api/et_core/get_log_level".into(),
        query: String::new(),
        headers: HashMap::new(),
        body: vec![],
        peer_addr: Some("127.0.0.1".parse().unwrap()),
        base_uri: "/".into(),
    };
    let resp = dispatcher.handle_request(&req);
    assert_eq!(body_json(&resp)["code"], json!(0));

    cleanup(&layout);
}

#[test]
fn download_token_whitelist_streams_result_without_cookie() {
    let layout = temp_layout("dl-token");
    let (dispatcher, _) = make_dispatcher(&layout);
    let local = "127.0.0.1";
    let remote = "198.51.100.20";

    // 先设置密码启用鉴权。
    let resp = post_json(
        &dispatcher,
        "/api/auth/set_password",
        local,
        &json!({"password": "secret1"}),
    );
    assert_eq!(body_json(&resp)["data"]["enabled"], json!(true));
    let token_cookie = resp
        .headers
        .get("Set-Cookie")
        .unwrap()
        .split(';')
        .next()
        .unwrap()
        .to_string();

    // 本机获取一次性下载令牌（本机默认免鉴权）。
    let resp = get(&dispatcher, "/api/auth/get_download_token", local);
    assert_eq!(body_json(&resp)["code"], json!(0));
    let dl_token = body_json(&resp)["data"]["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!dl_token.is_empty());

    // 准备已完成任务与结果文件。
    let file = layout.download_dir().join("result.apk");
    std::fs::create_dir_all(layout.download_dir()).unwrap();
    std::fs::write(&file, b"apk-data").unwrap();
    let tasks_dir = layout.tasks_dir("download");
    std::fs::create_dir_all(&tasks_dir).unwrap();
    let state = json!({
        "task_id": "d1",
        "total_progress": 100,
        "current_progress": 100,
        "description": "done",
        "status": 1,
        "download_id": "d1",
        "file_path": file.to_string_lossy(),
        "file_name": "result.apk"
    });
    std::fs::write(
        tasks_dir.join("d1.json"),
        serde_json::to_vec(&state).unwrap(),
    )
    .unwrap();

    // 远程无 Cookie 但有一次性 token → 放行（白名单端点）。
    let uri = format!("/api/et_eui/download_result?download_id=d1&token={dl_token}");
    let resp = get(&dispatcher, &uri, remote);
    assert_eq!(resp.status, 200, "{resp:?}");
    assert!(matches!(resp.body, Body::File(_)));
    // 二次使用同 token → 401
    let resp = get(&dispatcher, &uri, remote);
    assert_eq!(resp.status, 401);

    // 远程带正常 Cookie 访问受保护端点 → 200
    let mut env = base_env("GET", "/api/configs/list_config_files", remote);
    env.insert("HTTP_COOKIE".into(), token_cookie);
    let resp = dispatcher.handle(&env, &[]);
    assert_eq!(resp.status, 200);

    cleanup(&layout);
}
