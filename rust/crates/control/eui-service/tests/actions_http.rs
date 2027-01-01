//! 控制面端到端测试：HTTP/CGI 一致性、鉴权全链路、前端字段契约。

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eui_config::settings::AppSettings;
use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::EtAdapter;
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use eui_et::{CoreBackend, EtFacade};
use eui_http::auth::{issue_token, Env};
use eui_http::dispatcher::Dispatcher;
use eui_http::request::{Method, Request};
use eui_http::response::{Body, Response};
use eui_service::i18n::message;
use eui_service::ActionRouter;
use serde_json::{json, Value};

#[derive(Clone, Default)]
struct MockAdapter {
    running: Arc<Mutex<HashMap<String, bool>>>,
    log_level: Arc<Mutex<Option<LogLevel>>>,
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
    fn check_peers(&self, _: Vec<String>, _: Duration) -> Result<PeerCheckResult, CoreError> {
        Ok(PeerCheckResult {
            success: BTreeMap::new(),
            fail: vec![],
        })
    }
    fn change_log_level(&self, level: LogLevel) -> Result<(), CoreError> {
        *self.log_level.lock().unwrap() = Some(level);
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

fn temp_layout(tag: &str) -> Layout {
    let dir = std::env::temp_dir().join(format!("eui-actions-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("config")).unwrap();
    std::fs::create_dir_all(dir.join("data")).unwrap();
    std::fs::create_dir_all(dir.join("logs")).unwrap();
    Layout::new(dir)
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
    let (path, query) = uri.split_once('?').unwrap_or((uri, ""));
    let _ = path;
    if !query.is_empty() {
        env.insert("QUERY_STRING".into(), query.into());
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

fn cookie_token(resp: &Response) -> String {
    let cookie = resp.headers.get("Set-Cookie").expect("Set-Cookie header");
    cookie
        .split(';')
        .next()
        .unwrap()
        .strip_prefix("eui_token=")
        .unwrap()
        .to_string()
}

#[test]
fn http_and_cgi_share_same_response() {
    let layout = temp_layout("consistency");
    std::fs::create_dir_all(layout.frontend_dir()).unwrap();
    std::fs::write(layout.frontend_dir().join("index.html"), "<html>ok</html>").unwrap();
    let (dispatcher, _adapter) = make_dispatcher(&layout);

    // API：CGI 环境 vs HTTP Request。
    let mut cgi_env = base_env(
        "GET",
        "/api/settings/sys_info?keys=build_version,platform",
        "127.0.0.1",
    );
    cgi_env.insert("HTTP_ACCEPT_LANGUAGE".into(), "en-US".into());
    let cgi_resp = dispatcher.handle(&cgi_env, &[]);
    let mut headers = HashMap::new();
    headers.insert("Host".into(), "127.0.0.1:5666".into());
    headers.insert("Accept-Language".into(), "en-US".into());
    let req = Request {
        method: Method::Get,
        path: "/api/settings/sys_info".into(),
        query: "keys=build_version,platform".into(),
        headers,
        body: vec![],
        peer_addr: Some("127.0.0.1".parse().unwrap()),
        base_uri: "/".into(),
    };
    let http_resp = dispatcher.handle_request(&req);
    assert_eq!(cgi_resp.status, 200);
    assert_eq!(cgi_resp.status, http_resp.status);
    assert_eq!(body_json(&cgi_resp), body_json(&http_resp));
    assert_eq!(cgi_resp.headers, http_resp.headers);

    // 静态文件。
    let cgi_static = get(&dispatcher, "/index.html", "127.0.0.1");
    let req = Request {
        method: Method::Get,
        path: "/index.html".into(),
        query: String::new(),
        headers: HashMap::new(),
        body: vec![],
        peer_addr: Some("127.0.0.1".parse().unwrap()),
        base_uri: "/".into(),
    };
    let http_static = dispatcher.handle_request(&req);
    assert_eq!(cgi_static.status, 200);
    assert_eq!(cgi_static.status, http_static.status);
    match (&cgi_static.body, &http_static.body) {
        (Body::File(a), Body::File(b)) => assert_eq!(a.path, b.path),
        other => panic!("expected file bodies, got {other:?}"),
    }

    // 越界重定向（base_uri 非根时）。
    let redirect_facade = EtFacade::new(Box::new(MockAdapter::default()));
    let redirect_router = ActionRouter::new(layout.clone(), redirect_facade);
    let redirect_dispatcher =
        Dispatcher::new(layout.frontend_dir(), "/base/", Arc::new(redirect_router));
    let cgi_redirect = get(&redirect_dispatcher, "/other", "127.0.0.1");
    let req = Request {
        method: Method::Get,
        path: "/other".into(),
        query: String::new(),
        headers: HashMap::new(),
        body: vec![],
        peer_addr: Some("127.0.0.1".parse().unwrap()),
        base_uri: "/base/".into(),
    };
    let http_redirect = redirect_dispatcher.handle_request(&req);
    assert_eq!(cgi_redirect.status, 302);
    assert_eq!(http_redirect.status, 302);
    assert_eq!(
        cgi_redirect.headers.get("Location"),
        http_redirect.headers.get("Location")
    );
    assert_eq!(
        cgi_redirect.headers.get("Location").map(String::as_str),
        Some("/base/")
    );

    let _ = std::fs::remove_dir_all(layout.base());
}

#[test]
fn auth_flow_enforcement_csrf_and_download_token() {
    let layout = temp_layout("auth");
    std::fs::write(
        layout.et_config_file("a.toml"),
        "[network_identity]\nnetwork_name = \"n\"\nnetwork_secret = \"s\"\n",
    )
    .unwrap();
    let (dispatcher, _adapter) = make_dispatcher(&layout);

    // 未启用密码：放行且 status 报告 enabled=false。
    let resp = get(&dispatcher, "/api/auth/status", "198.51.100.10");
    assert_eq!(resp.status, 200);
    assert_eq!(
        body_json(&resp)["data"],
        json!({"enabled": false, "is_local": false})
    );

    // 本机设置密码。
    let resp = post_json(
        &dispatcher,
        "/api/auth/set_password",
        "127.0.0.1",
        &json!({"password": "secret1"}),
    );
    assert_eq!(resp.status, 200);
    assert_eq!(body_json(&resp)["data"]["enabled"], json!(true));
    assert!(resp
        .headers
        .get("Set-Cookie")
        .unwrap()
        .contains("eui_token="));

    // 远程无令牌 → 401 + X-Auth-Required + 清 Cookie。
    let resp = get(&dispatcher, "/api/settings/sys_info", "203.0.113.5");
    assert_eq!(resp.status, 401);
    assert_eq!(
        resp.headers.get("X-Auth-Required").map(String::as_str),
        Some("1")
    );
    let clear_cookie = resp.headers.get("Set-Cookie").unwrap();
    assert!(clear_cookie.contains("Max-Age=0"));
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(
            eui_http::Lang::ZhCn,
            "error.access_token_required",
            &[]
        ))
    );

    // 本机无令牌放行（未开启 local_access_auth）。
    let resp = get(&dispatcher, "/api/settings/sys_info", "127.0.0.1");
    assert_eq!(resp.status, 200);

    // 本机跨站写请求 → 403。
    let mut env = base_env("POST", "/api/settings/set_log_level", "127.0.0.1");
    env.insert("CONTENT_TYPE".into(), "application/json".into());
    env.insert("HTTP_SEC_FETCH_SITE".into(), "cross-site".into());
    let resp = dispatcher.handle(&env, br#"{"log_level":"debug"}"#);
    assert_eq!(resp.status, 403);
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(
            eui_http::Lang::ZhCn,
            "error.access_csrf_blocked",
            &[]
        ))
    );

    // 登录失败退避：前 6 次 401 + Retry-After，第 7 次锁定 429 + Retry-After。
    let attacker = "198.51.100.7";
    for attempt in 1..=7 {
        let resp = post_json(
            &dispatcher,
            "/api/auth/login",
            attacker,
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
    // 锁定后即使密码正确也被拒绝。
    let resp = post_json(
        &dispatcher,
        "/api/auth/login",
        attacker,
        &json!({"password": "secret1"}),
    );
    assert_eq!(resp.status, 429);

    // 正常登录（不同 IP）签发令牌。
    let client = "198.51.100.8";
    let resp = post_json(
        &dispatcher,
        "/api/auth/login",
        client,
        &json!({"password": "secret1"}),
    );
    assert_eq!(resp.status, 200);
    let data = body_json(&resp);
    assert_eq!(data["data"]["expires_in"], json!(1800));
    let token = cookie_token(&resp);
    assert!(!token.is_empty());

    // 带令牌访问受保护接口。
    let mut env = base_env("GET", "/api/configs/list_config_files", client);
    env.insert("HTTP_COOKIE".into(), format!("eui_token={token}"));
    let resp = dispatcher.handle(&env, &[]);
    assert_eq!(resp.status, 200);
    assert_eq!(body_json(&resp)["data"][0]["profile"], json!("a.toml"));

    // 下载令牌：先获取，再免 Cookie 一次性下载，二次使用失败。
    let mut env = base_env("GET", "/api/auth/get_download_token", client);
    env.insert("HTTP_COOKIE".into(), format!("eui_token={token}"));
    let resp = dispatcher.handle(&env, &[]);
    assert_eq!(resp.status, 200);
    let download_token = body_json(&resp)["data"]["token"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!download_token.is_empty());

    let url = format!("/api/configs/download_share_config?profile=a.toml&token={download_token}");
    let resp = get(&dispatcher, &url, "203.0.113.6");
    assert_eq!(resp.status, 200);
    match &resp.body {
        Body::File(file) => {
            assert_eq!(file.download_name.as_deref(), Some("config.toml"));
            assert!(file.path.exists());
        }
        other => panic!("expected file body, got {other:?}"),
    }
    let resp = get(&dispatcher, &url, "203.0.113.6");
    assert_eq!(resp.status, 401);

    // 令牌临近过期 → 滑动续期 Set-Cookie。
    let settings = AppSettings::load(&layout.setting_file()).unwrap();
    let short = issue_token(
        settings.access_password_salt.as_deref().unwrap(),
        settings.access_password_hash.as_deref().unwrap(),
        10,
    );
    let mut env = base_env("GET", "/api/auth/status", client);
    env.insert("HTTP_COOKIE".into(), format!("eui_token={short}"));
    let resp = dispatcher.handle(&env, &[]);
    assert_eq!(resp.status, 200);
    let renewed = resp.headers.get("Set-Cookie").unwrap();
    assert!(renewed.contains("eui_token="));
    assert!(!renewed.contains("Max-Age=0"));

    // 开启 local_access_auth 后本机也需令牌。
    let resp = post_json(
        &dispatcher,
        "/api/auth/set_local_access_auth",
        "127.0.0.1",
        &json!({"enabled": true}),
    );
    assert_eq!(resp.status, 200);
    assert_eq!(body_json(&resp)["data"]["enabled"], json!(true));
    let resp = get(&dispatcher, "/api/settings/sys_info", "127.0.0.1");
    assert_eq!(resp.status, 401);

    // HTTPS 启用后 Cookie 带 Secure。
    let mut settings = AppSettings::load(&layout.setting_file()).unwrap();
    settings.https_enabled = Some(true);
    settings.save(&layout.setting_file()).unwrap();
    let resp = post_json(
        &dispatcher,
        "/api/auth/login",
        "198.51.100.9",
        &json!({"password": "secret1"}),
    );
    assert_eq!(resp.status, 200);
    assert!(resp.headers.get("Set-Cookie").unwrap().contains("; Secure"));
    let resp = get(&dispatcher, "/api/settings/sys_info", "203.0.113.7");
    assert_eq!(resp.status, 401);
    assert!(resp.headers.get("Set-Cookie").unwrap().contains("; Secure"));

    let _ = std::fs::remove_dir_all(layout.base());
}

#[test]
fn frontend_field_contracts() {
    let layout = temp_layout("contracts");
    let raw = r#"
instance_name = "a.toml"

[network_identity]
network_name = "n"
network_secret = "s"

[flags]
enable_encryption = true
encryption_algorithm = "aes-gcm"

[[peer]]
uri = "tcp://1.2.3.4:11010"
"#;
    std::fs::write(layout.et_config_file("a.toml"), raw).unwrap();
    let (dispatcher, adapter) = make_dispatcher(&layout);
    let local = "127.0.0.1";

    // settings.sys_info 全字段 + keys 过滤。
    let resp = get(&dispatcher, "/api/settings/sys_info", local);
    assert_eq!(resp.status, 200);
    let info = body_json(&resp)["data"].clone();
    assert_eq!(
        info["build_version"],
        json!(eui_service::settings_service::build_version())
    );
    assert_eq!(info["et_version"], json!("v2.7.0"));
    assert_eq!(info["et_log_level"], json!("error"));
    assert_eq!(info["log_level"], json!("warn"));
    assert_eq!(info["peer_source_list"], json!(["_eui"]));
    assert_eq!(info["webview_debug"], json!(false));
    assert_eq!(info["system_tray_enabled"], json!(true));
    assert_eq!(info["update_notify_app_level"], json!("prerelease"));
    assert_eq!(info["access_password_enabled"], json!(false));
    assert_eq!(info["access_token_ttl"], json!(1800));
    assert_eq!(info["is_local"], json!(true));
    assert!(info["platform"].is_string());
    assert!(info["install_path"].is_string());
    assert!(info["https_available"].is_boolean());
    assert_eq!(
        info["is_desktop"],
        json!(eui_service::boot_autostart::is_desktop_build())
    );

    let resp = get(
        &dispatcher,
        "/api/settings/sys_info?keys=platform,repo_stars,release_info,build_version",
        local,
    );
    let filtered = body_json(&resp)["data"].as_object().unwrap().clone();
    assert_eq!(filtered.len(), 4);
    assert!(filtered["repo_stars"]["stars"].is_number());
    assert!(filtered["repo_stars"]["update_time"].is_number());
    assert!(filtered["release_info"]["latest_release"].is_object());
    assert!(filtered["release_info"]["latest_prerelease"].is_object());

    // configs 列表 / 状态 / get / parse_toml / share。
    let resp = get(&dispatcher, "/api/configs/list_config_files", local);
    assert_eq!(
        body_json(&resp)["data"],
        json!([{"name": "a", "profile": "a.toml", "autostart": false}])
    );
    let resp = get(&dispatcher, "/api/configs/list_config_status", local);
    assert_eq!(body_json(&resp)["data"][0]["running"], json!(false));
    let resp = get(&dispatcher, "/api/configs/get?profile=a.toml", local);
    assert_eq!(
        body_json(&resp)["data"]["network_identity"]["network_name"],
        json!("n")
    );

    let resp = post_json(
        &dispatcher,
        "/api/configs/parse_toml",
        local,
        &json!({"toml": "   "}),
    );
    assert_eq!(body_json(&resp)["code"], json!(1));
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(eui_http::Lang::ZhCn, "config.toml_empty", &[]))
    );
    let resp = post_json(
        &dispatcher,
        "/api/configs/parse_toml",
        local,
        &json!({"toml": "[network_identity]\nnetwork_name = \"x\"\n"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    assert_eq!(
        body_json(&resp)["data"]["network_identity"]["network_name"],
        json!("x")
    );

    let resp = get(
        &dispatcher,
        "/api/configs/get_share_config_str?profile=a.toml",
        local,
    );
    let share = body_json(&resp)["data"].as_str().unwrap().to_string();
    assert!(share.contains("dhcp = true"));
    assert!(share.contains("network_name = \"n\""));

    // configs.save 自动重名后缀 + 更新已有配置。
    let resp = post_json(
        &dispatcher,
        "/api/configs/save",
        local,
        &json!({
            "_profile": "a",
            "_new_config": true,
            "network_identity": {"network_name": "n2", "network_secret": "s2"},
        }),
    );
    assert_eq!(resp.status, 200);
    assert_eq!(body_json(&resp)["data"], json!({"profile": "a-1.toml"}));
    assert!(layout.et_config_file("a-1.toml").exists());
    let saved = std::fs::read_to_string(layout.et_config_file("a-1.toml")).unwrap();
    assert!(saved.contains("instance_name = \"a-1.toml\""));

    let resp = post_json(
        &dispatcher,
        "/api/configs/save",
        local,
        &json!({
            "_profile": "a.toml",
            "_new_config": false,
            "network_identity": {"network_name": "updated"},
        }),
    );
    assert_eq!(body_json(&resp)["data"], json!({"profile": "a.toml"}));
    let updated = std::fs::read_to_string(layout.et_config_file("a.toml")).unwrap();
    assert!(updated.contains("network_name = \"updated\""));
    assert!(updated.contains("network_secret = \"s\""));

    // rename / delete。
    let resp = post_json(
        &dispatcher,
        "/api/configs/rename",
        local,
        &json!({"oldProfile": "a-1.toml", "newProfile": "b"}),
    );
    assert_eq!(
        body_json(&resp)["data"],
        json!({"name": "b", "profile": "b.toml"})
    );
    assert!(!layout.et_config_file("a-1.toml").exists());
    assert!(layout.et_config_file("b.toml").exists());
    let resp = post_json(
        &dispatcher,
        "/api/configs/delete",
        local,
        &json!({"profile": "b.toml"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    assert!(!layout.et_config_file("b.toml").exists());

    // services 启停 / 重启 / 自启 / 监控。
    let resp = get(&dispatcher, "/api/services/status?profile=a.toml", local);
    assert_eq!(body_json(&resp)["data"], json!(false));
    let resp = post_json(
        &dispatcher,
        "/api/services/start",
        local,
        &json!({"profile": "a.toml"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = get(&dispatcher, "/api/services/status?profile=a.toml", local);
    assert_eq!(body_json(&resp)["data"], json!(true));
    let resp = post_json(
        &dispatcher,
        "/api/services/restart",
        local,
        &json!({"profile": "a.toml"}),
    );
    assert_eq!(
        body_json(&resp)["data"],
        json!({"success": true, "rollback": false, "error": ""})
    );
    let resp = get(&dispatcher, "/api/configs/list_config_status", local);
    assert_eq!(body_json(&resp)["data"][0]["running"], json!(true));

    let resp = post_json(
        &dispatcher,
        "/api/services/auto_start",
        local,
        &json!({"profile": "a.toml", "enabled": true}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = get(&dispatcher, "/api/configs/list_config_files", local);
    assert_eq!(body_json(&resp)["data"][0]["autostart"], json!(true));
    let resp = post_json(
        &dispatcher,
        "/api/services/auto_start",
        local,
        &json!({"profile": "a.toml", "enabled": false}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));

    let resp = get(
        &dispatcher,
        "/api/monitor/list?profile=a.toml&relay_path=false&proxy_info=true",
        local,
    );
    assert_eq!(body_json(&resp)["data"], json!([]));
    let resp = get(&dispatcher, "/api/monitor/get_logs?lines=5&offset=0", local);
    assert_eq!(
        body_json(&resp)["data"],
        json!({"lines": "line1\n", "offset": 0, "appending": false})
    );

    let resp = post_json(
        &dispatcher,
        "/api/services/stop",
        local,
        &json!({"profile": "a.toml"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = get(&dispatcher, "/api/services/status?profile=a.toml", local);
    assert_eq!(body_json(&resp)["data"], json!(false));

    // settings 开关与日志级别。
    let resp = post_json(
        &dispatcher,
        "/api/settings/set_log_level",
        local,
        &json!({"log_level": "DEBUG"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = get(&dispatcher, "/api/settings/get_log_level", local);
    assert_eq!(body_json(&resp)["data"], json!("debug"));
    let resp = post_json(
        &dispatcher,
        "/api/settings/set_webview_debug",
        local,
        &json!({"enabled": true}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = get(&dispatcher, "/api/settings/sys_info", local);
    assert_eq!(body_json(&resp)["data"]["webview_debug"], json!(true));
    let resp = post_json(
        &dispatcher,
        "/api/settings/set_update_notify_app_level",
        local,
        &json!({"level": "bad"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = get(&dispatcher, "/api/settings/sys_info", local);
    assert_eq!(
        body_json(&resp)["data"]["update_notify_app_level"],
        json!("prerelease")
    );
    let resp = post_json(
        &dispatcher,
        "/api/settings/set_update_notify_app_level",
        local,
        &json!({"level": "stable"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = get(&dispatcher, "/api/settings/sys_info", local);
    assert_eq!(
        body_json(&resp)["data"]["update_notify_app_level"],
        json!("stable")
    );

    // github_mirrors / release_eui_config / delete_cache（预置新鲜缓存，保证离线测试确定性）。
    std::fs::write(
        layout.data_dir().join("github_proxy.json"),
        r#"{"create_time": 99999999999999, "sources": [{"url": "https://ghfast.top", "delay": 0.1, "status": "ok"}]}"#,
    )
    .unwrap();
    let resp = get(&dispatcher, "/api/settings/github_mirrors", local);
    let mirrors = body_json(&resp)["data"].as_array().unwrap().clone();
    assert!(!mirrors.is_empty());
    assert!(mirrors[0]["label"].is_string());

    let resp = post_json(
        &dispatcher,
        "/api/settings/release_eui_config",
        local,
        &json!({}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let eui_toml = layout.base().join("eui.toml");
    assert!(eui_toml.exists());
    let text = std::fs::read_to_string(&eui_toml).unwrap();
    assert!(text.contains("host = \"0.0.0.0\""));
    assert!(text.contains("port = 5666"));

    std::fs::create_dir_all(layout.data_dir().join("download")).unwrap();
    std::fs::create_dir_all(layout.data_dir().join("tasks")).unwrap();
    std::fs::write(layout.data_dir().join("download").join("x.zip"), b"1234").unwrap();
    std::fs::write(layout.data_dir().join("tasks").join("y.json"), b"12").unwrap();
    let resp = post_json(&dispatcher, "/api/settings/delete_cache", local, &json!({}));
    assert_eq!(body_json(&resp)["code"], json!(0));
    assert!(!layout.data_dir().join("download").exists());
    assert!(!layout.data_dir().join("tasks").exists());

    // download_log 打包返回文件响应。
    std::fs::create_dir_all(layout.log_dir()).unwrap();
    std::fs::write(layout.log_dir().join("app.log"), b"hello").unwrap();
    let resp = get(&dispatcher, "/api/settings/download_log", local);
    assert_eq!(resp.status, 200);
    match &resp.body {
        Body::File(file) => {
            let name = file.download_name.as_deref().unwrap();
            assert!(name.starts_with("easytier_eui_logs_"));
            assert!(name.ends_with(".zip"));
            assert!(file.path.exists());
            assert!(std::fs::metadata(&file.path).unwrap().len() > 0);
        }
        other => panic!("expected zip file, got {other:?}"),
    }

    // et_core.set_log_level 更新 et_run.json + facade。
    let resp = post_json(
        &dispatcher,
        "/api/et_core/set_log_level",
        local,
        &json!({"level": "debug"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    assert_eq!(*adapter.log_level.lock().unwrap(), Some(LogLevel::Debug));
    let resp = get(&dispatcher, "/api/settings/sys_info", local);
    assert_eq!(body_json(&resp)["data"]["et_log_level"], json!("debug"));
    let resp = get(&dispatcher, "/api/et_core/get_log_level", local);
    assert_eq!(body_json(&resp)["data"], json!("debug"));

    // 未知 API → 404。
    let resp = get(&dispatcher, "/api/nope/nope", local);
    assert_eq!(resp.status, 404);
    assert_eq!(
        body_json(&resp)["data"],
        json!(message(eui_http::Lang::ZhCn, "error.api_not_found", &[]))
    );
    let resp = get(&dispatcher, "/api/services/system_service", local);
    assert_eq!(resp.status, 404);

    let _ = std::fs::remove_dir_all(layout.base());
}

#[test]
fn action_router_hooks_fire_for_settings_and_restart_web() {
    let layout = temp_layout("hooks");
    let adapter = MockAdapter::default();
    let facade = EtFacade::new(Box::new(adapter));
    let recorded: Arc<Mutex<Vec<(String, Value)>>> = Arc::new(Mutex::new(Vec::new()));
    let restart_count = Arc::new(AtomicUsize::new(0));
    let rec_hook = Arc::clone(&recorded);
    let restart_hook = {
        let restart_count = Arc::clone(&restart_count);
        Arc::new(move || {
            restart_count.fetch_add(1, Ordering::SeqCst);
        })
    };
    let router = ActionRouter::new(layout.clone(), facade)
        .with_settings_hook(Arc::new(move |key, params| {
            rec_hook
                .lock()
                .unwrap()
                .push((key.to_string(), params.clone()));
        }))
        .with_restart_hook(restart_hook);
    let dispatcher = Dispatcher::new(layout.frontend_dir(), "/", Arc::new(router));
    let local = "127.0.0.1";

    let resp = post_json(
        &dispatcher,
        "/api/settings/set_webview_debug",
        local,
        &json!({"enabled": true}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = post_json(
        &dispatcher,
        "/api/settings/set_ignore_ssl_errors",
        local,
        &json!({"enabled": true}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    let resp = post_json(
        &dispatcher,
        "/api/settings/set_log_level",
        local,
        &json!({"log_level": "debug"}),
    );
    assert_eq!(body_json(&resp)["code"], json!(0));
    {
        let calls = recorded.lock().unwrap();
        let keys: Vec<&str> = calls.iter().map(|(k, _)| k.as_str()).collect();
        assert!(keys.contains(&"set_webview_debug"));
        assert!(keys.contains(&"set_ignore_ssl_errors"));
        assert!(keys.contains(&"set_log_level"));
        let log_param = calls
            .iter()
            .find(|(k, _)| k == "set_log_level")
            .map(|(_, v)| v["log_level"].clone())
            .unwrap();
        assert_eq!(log_param, json!("debug"));
    }

    let resp = post_json(&dispatcher, "/api/settings/restart_web", local, &json!({}));
    let body = body_json(&resp);
    assert_eq!(body["code"], json!(0));
    assert_eq!(body["data"]["status"], json!("success"));
    let start = std::time::Instant::now();
    while start.elapsed() < std::time::Duration::from_secs(2)
        && restart_count.load(Ordering::SeqCst) == 0
    {
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    assert_eq!(restart_count.load(Ordering::SeqCst), 1);

    let _ = std::fs::remove_dir_all(layout.base());
}
