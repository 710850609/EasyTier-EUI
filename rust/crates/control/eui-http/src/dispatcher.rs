//! 传输无关的 API 分发器（对齐 `backend/http_dispatcher/dispatcher.py`）。
//!
//! `server`（TCP）与 `cgi` 共用本模块：统一解析路径/参数、鉴权闸门、错误映射、
//! 静态回退与响应头，保证不同 transport 的响应一致。

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{Map, Value};

use crate::auth::{self, Env};
use crate::download::mime_for;
use crate::request::Request;
use crate::response::Response;
use crate::router::{parse_path, RouteTarget};
use crate::static_files::{cache_header, resolve_embedded, resolve_static, FrontendSource};

/// 后端支持的语言（`ja` 等未支持语言回退 `zh_CN`，对齐 `get_message`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    ZhCn,
    ZhTw,
    EnUs,
    DeDe,
    FrFr,
}

impl Lang {
    pub fn parse_accept_language(accept_lang: &str) -> Lang {
        if accept_lang.is_empty() {
            return Lang::ZhCn;
        }
        let mut languages: Vec<(f64, String)> = Vec::new();
        for part in accept_lang.split(',') {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            let (lang, q) = match part.split_once(';') {
                Some((lang, rest)) => {
                    let lang = lang.trim().to_string();
                    let q = if let Some(pos) = rest.find("q=") {
                        rest[pos + 2..]
                            .split(';')
                            .next()
                            .unwrap_or("")
                            .trim()
                            .parse::<f64>()
                            .unwrap_or(1.0)
                    } else {
                        1.0
                    };
                    (lang, q)
                }
                None => (part.to_string(), 1.0),
            };
            languages.push((q, lang));
        }
        // 权重降序；同权重按语言标签字典序（对齐 Python `(-q, lang)` 排序）。
        languages.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        for (_, lang) in languages {
            let l = lang.to_lowercase();
            if matches!(l.as_str(), "zh-tw" | "zh-hk" | "zh-hant" | "zhtw") {
                return Lang::ZhTw;
            }
            if l.starts_with("zh") {
                return Lang::ZhCn;
            }
            if l.starts_with("en") {
                return Lang::EnUs;
            }
            if l.starts_with("de") {
                return Lang::DeDe;
            }
            if l.starts_with("fr") {
                return Lang::FrFr;
            }
            if l.starts_with("ja") {
                // Python 返回 ja_JP，但消息表无 ja_JP，get_message 回退 zh_CN。
                return Lang::ZhCn;
            }
        }
        Lang::ZhCn
    }
}

/// 当前鉴权配置快照（由服务层从 `setting.json` 读取）。
#[derive(Debug, Clone, Default)]
pub struct AuthState {
    pub enabled: bool,
    pub salt: String,
    pub hash: String,
    pub local_auth: bool,
    pub token_ttl: i64,
    pub https_enabled: bool,
}

/// 传给 action 处理器的请求上下文。
#[derive(Debug, Clone)]
pub struct ApiRequest {
    /// 路由模块名（不含 `actions.` 前缀），如 `auth` / `configs`。
    pub module: String,
    pub function: String,
    pub params: Value,
    pub method: String,
    pub env: Env,
    pub client_ip: String,
    pub lang: Lang,
}

impl ApiRequest {
    pub fn params_obj(&self) -> Option<&Map<String, Value>> {
        self.params.as_object()
    }

    /// 读取字符串参数（非字符串返回 None）。
    pub fn str_param(&self, key: &str) -> Option<&str> {
        self.params.get(key).and_then(|v| v.as_str())
    }

    /// 读取字符串参数；数字/布尔转字符串。
    pub fn string_param(&self, key: &str) -> Option<String> {
        match self.params.get(key) {
            Some(Value::String(s)) => Some(s.clone()),
            Some(Value::Number(n)) => Some(n.to_string()),
            Some(Value::Bool(b)) => Some(b.to_string()),
            _ => None,
        }
    }

    pub fn bool_param(&self, key: &str, default: bool) -> bool {
        match self.params.get(key) {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
            Some(Value::Number(n)) => n.as_i64().map(|v| v != 0).unwrap_or(default),
            _ => default,
        }
    }

    pub fn i64_param(&self, key: &str) -> Option<i64> {
        match self.params.get(key) {
            Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
            Some(Value::String(s)) => s.trim().parse().ok(),
            _ => None,
        }
    }

    pub fn u64_param(&self, key: &str, default: u64) -> u64 {
        self.i64_param(key)
            .filter(|v| *v >= 0)
            .map(|v| v as u64)
            .unwrap_or(default)
    }
}

/// 业务错误（对齐 `HttpException`）：默认 HTTP 200 + `code=1`。
#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: u16,
    pub message: String,
    pub headers: Vec<(String, String)>,
}

impl ApiError {
    pub fn new(status: u16, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            headers: Vec::new(),
        }
    }

    /// 默认状态码 200（`HttpException(message)`）。
    pub fn biz(message: impl Into<String>) -> Self {
        Self::new(200, message)
    }

    pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((key.into(), value.into()));
        self
    }
}

/// 服务层实现的 action 处理器。
pub trait ApiHandler: Send + Sync {
    fn handle(&self, req: &ApiRequest) -> Result<Response, ApiError>;

    /// 读取当前鉴权配置（每次请求重新读取以支持运行时改密/改 TTL）。
    fn auth_state(&self) -> AuthState;

    /// 校验 URL 一次性下载令牌。
    fn verify_download_token(&self, token: &str) -> bool;

    /// 本地化消息（`key` 不存在时返回 `key` 本身，对齐 `get_message`）。
    fn message(&self, lang: Lang, key: &str, args: &[(&str, &str)]) -> String;
}

/// 统一分发器：持有前端来源、base_uri 与 action 处理器。
#[derive(Clone)]
pub struct Dispatcher {
    frontend: FrontendSource,
    base_uri: String,
    handler: Arc<dyn ApiHandler>,
}

impl Dispatcher {
    pub fn new(
        frontend_dir: impl Into<PathBuf>,
        base_uri: impl Into<String>,
        handler: Arc<dyn ApiHandler>,
    ) -> Self {
        Self::with_frontend(FrontendSource::Disk(frontend_dir.into()), base_uri, handler)
    }

    pub fn with_frontend(
        frontend: FrontendSource,
        base_uri: impl Into<String>,
        handler: Arc<dyn ApiHandler>,
    ) -> Self {
        Self {
            frontend,
            base_uri: base_uri.into(),
            handler,
        }
    }

    pub fn handler(&self) -> &Arc<dyn ApiHandler> {
        &self.handler
    }

    /// 处理一次请求（CGI 风格 env + 原始 body），返回统一响应。
    pub fn handle(&self, env: &Env, body: &[u8]) -> Response {
        let method = env_get(env, "REQUEST_METHOD");
        let uri = env_get(env, "REQUEST_URI");
        tracing::debug!("请求: {method} {uri}");
        let mut response = match self.dispatch(env, body) {
            Ok(resp) => resp,
            Err(err) => {
                log_http_error(err.status, &format!("{method} {uri}"), &err.message);
                error_response(err)
            }
        };
        apply_cors(&mut response);
        response
    }

    /// 从统一 `Request` 处理（供 TCP server 适配）。
    pub fn handle_request(&self, req: &Request) -> Response {
        let env = env_from_request(req);
        self.handle(&env, &req.body)
    }

    fn dispatch(&self, env: &Env, body: &[u8]) -> Result<Response, ApiError> {
        let method = env_get(env, "REQUEST_METHOD");
        if method == "OPTIONS" {
            tracing::info!("处理 OPTIONS 预检请求");
            return Ok(Response::json(0, Value::String("ok".to_string())));
        }
        // 相对前端资源路径要求页面 URL 以 '/' 结尾；无尾斜杠的基础路径
        // 统一 302 到带尾斜杠的地址，避免 './assets/...' 解析到父目录。
        let raw_uri = env_get(env, "REQUEST_URI");
        let path = raw_uri.split('?').next().unwrap_or("/");
        if self.base_uri != "/" && path == self.base_uri {
            let query = raw_uri
                .split_once('?')
                .map(|(_, q)| format!("?{q}"))
                .unwrap_or_default();
            tracing::info!("重定向到基础请求路径：{}/", self.base_uri);
            let mut resp = Response::empty(302);
            resp.headers.insert(
                "Location".to_string(),
                format!("{}/{}", self.base_uri, query),
            );
            return Ok(resp);
        }
        let accept_language = env_get(env, "HTTP_ACCEPT_LANGUAGE");
        let lang = Lang::parse_accept_language(&accept_language);
        let request_uri = env_get(env, "REQUEST_URI");
        if !request_uri.starts_with(&self.base_uri) {
            tracing::info!("重定向到基础请求路径：{}", self.base_uri);
            let msg =
                self.handler
                    .message(lang, "error.redirect_base", &[("base_uri", &self.base_uri)]);
            let mut resp = Response::json(1, Value::String(msg));
            resp.status = 302;
            resp.headers
                .insert("Location".to_string(), self.base_uri.clone());
            return Ok(resp);
        }
        let path = request_uri.split('?').next().unwrap_or("/");
        match parse_path(path, &self.base_uri) {
            Ok(RouteTarget::Redirect { location }) => {
                tracing::info!("重定向到基础请求路径：{location}");
                let msg = self.handler.message(
                    lang,
                    "error.redirect_base",
                    &[("base_uri", &self.base_uri)],
                );
                let mut resp = Response::json(1, Value::String(msg));
                resp.status = 302;
                resp.headers.insert("Location".to_string(), location);
                Ok(resp)
            }
            Ok(RouteTarget::Api { module, function }) => {
                self.dispatch_api(module, function, env, body, lang)
            }
            Ok(RouteTarget::Static { resource }) => self.static_response(&resource, lang),
            Err(_) => Err(ApiError::new(
                403,
                self.handler.message(lang, "error.access_denied", &[]),
            )),
        }
    }

    fn static_response(&self, resource: &str, lang: Lang) -> Result<Response, ApiError> {
        if resource.contains("..") {
            tracing::warn!("检测到路径遍历尝试: {resource}");
        }
        let cache = cache_header(resource).map(str::to_string);
        match &self.frontend {
            FrontendSource::Disk(dir) => match resolve_static(dir, resource) {
                Some(path) => Ok(Response::file(path, None, cache)),
                None => {
                    tracing::warn!("访问资源不存在: {resource}");
                    Err(ApiError::new(
                        404,
                        self.handler.message(lang, "error.resource_not_found", &[]),
                    ))
                }
            },
            FrontendSource::Embedded => match resolve_embedded(resource) {
                Some(bytes) => Ok(Response::bytes(bytes, mime_for(resource), cache)),
                None => {
                    tracing::warn!("访问资源不存在: {resource}");
                    Err(ApiError::new(
                        404,
                        self.handler.message(lang, "error.resource_not_found", &[]),
                    ))
                }
            },
        }
    }

    fn dispatch_api(
        &self,
        module: String,
        function: String,
        env: &Env,
        body: &[u8],
        lang: Lang,
    ) -> Result<Response, ApiError> {
        let params = parse_params(env, body);
        let method = env_get(env, "REQUEST_METHOD");
        let client_ip = auth::get_client_ip(env);
        let req = ApiRequest {
            module,
            function,
            params,
            method,
            env: env.clone(),
            client_ip,
            lang,
        };
        let state = self.handler.auth_state();
        let renewed = self.enforce_access(&req, &state, lang)?;
        tracing::debug!(
            "API 请求 {}.{} method={} client={}",
            req.module,
            req.function,
            req.method,
            req.client_ip
        );

        let mut response = match self.handler.handle(&req) {
            Ok(resp) => resp,
            Err(err) => {
                log_http_error(
                    err.status,
                    &format!("API {}.{}", req.module, req.function),
                    &err.message,
                );
                error_response(err)
            }
        };
        if let Some(token) = renewed {
            if !response
                .headers
                .keys()
                .any(|k| k.eq_ignore_ascii_case("Set-Cookie"))
            {
                response.headers.insert(
                    "Set-Cookie".to_string(),
                    auth::token_cookie_header(
                        &token,
                        state.token_ttl,
                        auth::effective_https_enabled(&state, &req.env),
                    ),
                );
            }
        }
        Ok(response)
    }

    /// 鉴权闸门（对齐 `_enforce_access`），返回续期后的新令牌（若有）。
    fn enforce_access(
        &self,
        req: &ApiRequest,
        state: &AuthState,
        lang: Lang,
    ) -> Result<Option<String>, ApiError> {
        if !state.enabled {
            return Ok(None);
        }
        if req.module == "auth" && matches!(req.function.as_str(), "login" | "reset_password") {
            return Ok(None);
        }
        if auth::is_local_client(&req.env) {
            if auth::is_cross_site_request(&req.method, &req.env) {
                return Err(ApiError::new(
                    403,
                    self.handler.message(lang, "error.access_csrf_blocked", &[]),
                ));
            }
            if !state.local_auth {
                return Ok(None);
            }
        }
        let token = auth::extract_token(&req.env);
        let (valid, renewed) =
            auth::verify_and_renew(&token, &state.salt, &state.hash, state.token_ttl);
        if valid {
            return Ok(renewed);
        }
        if is_download_endpoint(&req.module, &req.function) {
            if let Some(t) = req.params.get("token").and_then(|v| v.as_str()) {
                if !t.is_empty() && self.handler.verify_download_token(t) {
                    return Ok(None);
                }
            }
        }
        let err = ApiError::new(
            401,
            self.handler
                .message(lang, "error.access_token_required", &[]),
        )
        .with_header("X-Auth-Required", "1")
        .with_header(
            "Set-Cookie",
            auth::clear_token_cookie_header(auth::effective_https_enabled(state, &req.env)),
        );
        Err(err)
    }
}

fn is_download_endpoint(module: &str, function: &str) -> bool {
    matches!(
        (module, function),
        ("settings", "download_log")
            | ("et_eui", "download_result")
            | ("windows", "download_mgr_pro_result")
            | ("configs", "download_share_config")
    )
}

/// 记录请求失败：5xx 记 error，4xx 记 warn，HTTP 200 的业务错误（校验失败等）记 debug。
fn log_http_error(status: u16, target: &str, message: &str) {
    if status >= 500 {
        tracing::error!("{target} 失败 (HTTP {status}): {message}");
    } else if status >= 400 {
        tracing::warn!("{target} 失败 (HTTP {status}): {message}");
    } else {
        tracing::debug!("{target} 返回业务错误 (HTTP {status}): {message}");
    }
}

/// 将 `ApiError` 映射为统一错误响应 `{code:1, data: message}`。
fn error_response(err: ApiError) -> Response {
    let mut resp = Response::json(1, Value::String(err.message));
    resp.status = err.status;
    for (k, v) in err.headers {
        resp.headers.insert(k, v);
    }
    resp
}

fn apply_cors(resp: &mut Response) {
    let cors = [
        (
            "Access-Control-Allow-Methods",
            "GET, POST, PUT, DELETE, OPTIONS",
        ),
        (
            "Access-Control-Allow-Headers",
            "Content-Type, Authorization, X-Requested-With",
        ),
        ("Access-Control-Max-Age", "86400"),
        ("Access-Control-Expose-Headers", "X-Auth-Required"),
    ];
    for (k, v) in cors {
        let exists = resp
            .headers
            .keys()
            .any(|existing| existing.eq_ignore_ascii_case(k));
        if !exists {
            resp.headers.insert(k.to_string(), v.to_string());
        }
    }
}

fn env_get(env: &Env, key: &str) -> String {
    env.get(key).cloned().unwrap_or_default()
}

/// 解析参数：JSON body（对象）+ query 合并（query 覆盖/补充，对齐 `get_request`）。
pub fn parse_params(env: &Env, body: &[u8]) -> Value {
    let mut parsed: Option<Value> = if body.is_empty() {
        None
    } else {
        serde_json::from_slice::<Value>(body).ok()
    };
    let query_string = env_get(env, "QUERY_STRING");
    if !query_string.is_empty() {
        let mut query = Map::new();
        for param in query_string.split('&') {
            if let Some((key, value)) = param.split_once('=') {
                query.insert(unquote(key), Value::String(unquote(value)));
            }
        }
        if !query.is_empty() {
            match parsed.as_mut() {
                Some(Value::Object(obj)) => {
                    for (k, v) in query {
                        obj.insert(k, v);
                    }
                }
                None => parsed = Some(Value::Object(query)),
                Some(_) => {
                    // 非对象 body + query：Python 会在 update 时抛异常；这里保留 body 原值。
                }
            }
        }
    }
    parsed.unwrap_or(Value::Null)
}

/// 百分号解码（对齐 `urllib.parse.unquote`：不把 `+` 转为空格）。
fn unquote(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(hi), Some(lo)) = (hi, lo) {
                out.push(((hi << 4) | lo) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 从统一 `Request` 构造 CGI 风格 env。
pub fn env_from_request(req: &Request) -> Env {
    let mut env = Env::new();
    env.insert(
        "REQUEST_METHOD".to_string(),
        req.method.as_str().to_string(),
    );
    let request_uri = if req.query.is_empty() {
        req.path.clone()
    } else {
        format!("{}?{}", req.path, req.query)
    };
    env.insert("REQUEST_URI".to_string(), request_uri);
    env.insert("QUERY_STRING".to_string(), req.query.clone());
    for (k, v) in &req.headers {
        let upper = k.to_uppercase().replace('-', "_");
        if upper == "CONTENT_TYPE" || upper == "CONTENT_LENGTH" {
            env.insert(upper.clone(), v.clone());
        }
        env.insert(format!("HTTP_{upper}"), v.clone());
    }
    if let Some(ip) = req.peer_addr {
        env.insert("REMOTE_ADDR".to_string(), ip.to_string());
    }
    env
}

/// 统一的 CORS 头集合（供 transport 层复用）。
pub const CORS_HEADERS: [(&str, &str); 4] = [
    (
        "Access-Control-Allow-Methods",
        "GET, POST, PUT, DELETE, OPTIONS",
    ),
    (
        "Access-Control-Allow-Headers",
        "Content-Type, Authorization, X-Requested-With",
    ),
    ("Access-Control-Max-Age", "86400"),
    ("Access-Control-Expose-Headers", "X-Auth-Required"),
];

/// 测试/占位用 handler：所有 API 返回 `{code:0, data:null}`。
pub struct NullHandler;

impl ApiHandler for NullHandler {
    fn handle(&self, _req: &ApiRequest) -> Result<Response, ApiError> {
        Ok(Response::json(0, Value::Null))
    }

    fn auth_state(&self) -> AuthState {
        AuthState::default()
    }

    fn verify_download_token(&self, _token: &str) -> bool {
        false
    }

    fn message(&self, _lang: Lang, key: &str, _args: &[(&str, &str)]) -> String {
        key.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Body;
    use std::collections::HashMap;

    fn env(pairs: &[(&str, &str)]) -> Env {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn accept_language_parsing() {
        assert_eq!(Lang::parse_accept_language(""), Lang::ZhCn);
        assert_eq!(Lang::parse_accept_language("en-US,en;q=0.9"), Lang::EnUs);
        assert_eq!(Lang::parse_accept_language("zh-TW,zh;q=0.8"), Lang::ZhTw);
        assert_eq!(
            Lang::parse_accept_language("fr-FR;q=0.5,de;q=0.9"),
            Lang::DeDe
        );
        assert_eq!(Lang::parse_accept_language("ja-JP"), Lang::ZhCn);
    }

    #[test]
    fn param_merge_query_overrides_body() {
        let e = env(&[("QUERY_STRING", "profile=a%20b&x=1")]);
        let body = br#"{"profile":"old","keep":true}"#;
        let params = parse_params(&e, body);
        assert_eq!(params["profile"], "a b");
        assert_eq!(params["x"], "1");
        assert_eq!(params["keep"], true);
    }

    #[test]
    fn param_query_only_and_no_equals() {
        let e = env(&[("QUERY_STRING", "a=1&ignored&b=%E4%B8%AD")]);
        let params = parse_params(&e, b"");
        assert_eq!(params["a"], "1");
        assert_eq!(params["b"], "中");
        assert!(params.get("ignored").is_none());
    }

    #[test]
    fn redirects_base_without_trailing_slash_for_relative_assets() {
        let dispatcher = Dispatcher::new(
            std::env::temp_dir(),
            "/cgi-bin/easytier-eui",
            Arc::new(NullHandler),
        );
        let env = env(&[
            ("REQUEST_METHOD", "GET"),
            ("REQUEST_URI", "/cgi-bin/easytier-eui?x=1"),
        ]);
        let resp = dispatcher.handle(&env, &[]);
        assert_eq!(resp.status, 302);
        assert_eq!(
            resp.headers.get("Location").map(String::as_str),
            Some("/cgi-bin/easytier-eui/?x=1")
        );
    }

    #[test]
    fn params_from_request_env() {
        let mut headers = HashMap::new();
        headers.insert("Cookie".to_string(), "eui_token=abc".to_string());
        headers.insert("Host".to_string(), "example:5666".to_string());
        let req = Request {
            method: crate::Method::Post,
            path: "/api/x/y".to_string(),
            query: "k=v".to_string(),
            headers,
            body: b"{}".to_vec(),
            peer_addr: Some("127.0.0.1".parse().unwrap()),
            base_uri: "/".to_string(),
        };
        let e = env_from_request(&req);
        assert_eq!(e["REQUEST_METHOD"], "POST");
        assert_eq!(e["REQUEST_URI"], "/api/x/y?k=v");
        assert_eq!(e["HTTP_COOKIE"], "eui_token=abc");
        assert_eq!(e["HTTP_HOST"], "example:5666");
        assert_eq!(e["REMOTE_ADDR"], "127.0.0.1");
    }

    #[cfg(feature = "embed-frontend")]
    #[test]
    fn embedded_frontend_serves_index_without_disk() {
        if !crate::static_files::embedded_available() {
            eprintln!("skip: frontend/dist 未构建，内嵌表为空");
            return;
        }
        let dispatcher =
            Dispatcher::with_frontend(FrontendSource::Embedded, "/", Arc::new(NullHandler));
        let req = Request {
            method: crate::Method::Get,
            path: "/".to_string(),
            query: String::new(),
            headers: HashMap::new(),
            body: Vec::new(),
            peer_addr: Some("127.0.0.1".parse().unwrap()),
            base_uri: "/".to_string(),
        };
        let resp = dispatcher.handle_request(&req);
        assert_eq!(resp.status, 200);
        match resp.body {
            Body::Bytes(bytes) => {
                assert_eq!(bytes.mime_type.as_deref(), Some("text/html; charset=utf-8"));
                assert_eq!(bytes.cache_control.as_deref(), Some("no-cache"));
                assert!(!bytes.data.is_empty());
            }
            _ => panic!("expected embedded bytes body"),
        }
    }
}
