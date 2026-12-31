//! 访问鉴权服务（对齐 `backend/actions/auth.py` + `backend/http_dispatcher/auth.py`）。

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use eui_config::settings::AppSettings;
use eui_config::Layout;
use eui_domain::CoreError;
use eui_http::auth::{
    self, clamp_ttl, clear_token_cookie_header, hash_password, issue_token, token_cookie_header,
    verify_password, DEFAULT_TOKEN_TTL_SECONDS,
};
use eui_http::dispatcher::{ApiError, AuthState, Lang};
use serde_json::{json, Value};

use crate::i18n::message;

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 失败退避控制器（对齐 `_AttemptGuard`）。
///
/// 线程模式用内存记录；飞牛 CGI（每请求独立进程）通过 `with_persistence` 落盘，
/// 使跨进程的失败计数、退避延时与锁定状态保持一致。
pub struct AttemptGuard {
    max_failures: u32,
    base_delay: f64,
    max_delay: f64,
    lockout_seconds: f64,
    reset_seconds: f64,
    free_failures: u32,
    records: HashMap<String, Record>,
    store_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct Record {
    failures: u32,
    /// 锁定截止时间（Unix 毫秒；0 表示未锁定）。
    #[serde(default)]
    locked_until_ms: u64,
    #[serde(default)]
    last_failure_ms: u64,
}

impl AttemptGuard {
    pub fn new(free_failures: u32) -> Self {
        Self::build(free_failures, None)
    }

    /// 持久化版本：每次读取/变更都从文件同步（CGI 跨进程）。
    pub fn with_persistence(free_failures: u32, store_path: PathBuf) -> Self {
        Self::build(free_failures, Some(store_path))
    }

    fn build(free_failures: u32, store_path: Option<PathBuf>) -> Self {
        let mut guard = Self {
            max_failures: 7,
            base_delay: 1.0,
            max_delay: 30.0,
            lockout_seconds: 60.0,
            reset_seconds: 300.0,
            free_failures,
            records: HashMap::new(),
            store_path,
        };
        guard.reload();
        guard
    }

    fn reload(&mut self) {
        let Some(path) = &self.store_path else {
            return;
        };
        let Ok(text) = std::fs::read_to_string(path) else {
            self.records.clear();
            return;
        };
        self.records = serde_json::from_str::<HashMap<String, Record>>(&text).unwrap_or_default();
    }

    fn save(&self) {
        let Some(path) = &self.store_path else {
            return;
        };
        if let Some(parent) = path.parent() {
            if std::fs::create_dir_all(parent).is_err() {
                return;
            }
        }
        let Ok(bytes) = serde_json::to_vec(&self.records) else {
            return;
        };
        let _ = eui_config::atomic::write_atomic(path, &bytes);
    }

    fn lockout_ms(&self) -> u64 {
        (self.lockout_seconds * 1000.0) as u64
    }

    /// 返回本次尝试允许的等待延时（秒）；已锁定返回 `None`。
    pub fn acquire(&mut self, key: &str) -> Option<f64> {
        self.reload();
        let now = now_ms();
        let record = self
            .records
            .entry(key.to_string())
            .or_insert_with(|| Record {
                failures: 0,
                locked_until_ms: 0,
                last_failure_ms: now,
            });
        if record.locked_until_ms > now {
            return None;
        }
        if now.saturating_sub(record.last_failure_ms) > (self.reset_seconds * 1000.0) as u64 {
            record.failures = 0;
        }
        if record.failures < self.free_failures {
            return Some(0.0);
        }
        Some((self.base_delay * 2f64.powi(record.failures as i32)).min(self.max_delay))
    }

    pub fn record_failure(&mut self, key: &str) {
        self.reload();
        let now = now_ms();
        let lockout_ms = self.lockout_ms();
        let record = self
            .records
            .entry(key.to_string())
            .or_insert_with(|| Record {
                failures: 0,
                locked_until_ms: 0,
                last_failure_ms: now,
            });
        record.failures += 1;
        record.last_failure_ms = now;
        if record.failures >= self.max_failures {
            record.locked_until_ms = now + lockout_ms;
        }
        self.save();
    }

    pub fn reset(&mut self, key: &str) {
        self.reload();
        self.records.remove(key);
        self.save();
    }

    pub fn is_locked(&self, key: &str) -> bool {
        let now = now_ms();
        self.records
            .get(key)
            .map(|r| r.locked_until_ms > now)
            .unwrap_or(false)
    }

    pub fn remaining_lockout(&self, key: &str) -> f64 {
        let now = now_ms();
        self.records
            .get(key)
            .map(|r| {
                if r.locked_until_ms > now {
                    (r.locked_until_ms - now) as f64 / 1000.0
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0)
    }
}

pub struct AuthService {
    layout: Layout,
    guard: Mutex<AttemptGuard>,
}

impl AuthService {
    pub fn new(layout: Layout) -> Self {
        let guard = AttemptGuard::with_persistence(2, layout.attempt_guard_file());
        Self {
            layout,
            guard: Mutex::new(guard),
        }
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    fn load_settings(&self) -> AppSettings {
        AppSettings::load(&self.layout.setting_file()).unwrap_or_default()
    }

    fn save_settings(&self, settings: &AppSettings) -> Result<(), CoreError> {
        if let Some(parent) = self.layout.setting_file().parent() {
            std::fs::create_dir_all(parent)?;
        }
        settings.save(&self.layout.setting_file())?;
        Ok(())
    }

    fn update_settings<F: FnOnce(&mut AppSettings)>(&self, f: F) -> Result<(), CoreError> {
        let mut settings = self.load_settings();
        f(&mut settings);
        self.save_settings(&settings)
    }

    pub fn is_enabled(&self) -> bool {
        let s = self.load_settings();
        enabled_from(&s)
    }

    pub fn is_local_auth_enabled(&self) -> bool {
        self.load_settings().local_access_auth.unwrap_or(false)
    }

    pub fn get_token_ttl(&self) -> i64 {
        let s = self.load_settings();
        ttl_from(&s)
    }

    pub fn https_enabled(&self) -> bool {
        crate::settings_service::https_supported_now()
            && self.load_settings().https_enabled.unwrap_or(false)
    }

    pub fn auth_state(&self) -> AuthState {
        let s = self.load_settings();
        let enabled = enabled_from(&s);
        AuthState {
            enabled,
            salt: s.access_password_salt.clone().unwrap_or_default(),
            hash: s.access_password_hash.clone().unwrap_or_default(),
            local_auth: s.local_access_auth.unwrap_or(false),
            token_ttl: ttl_from(&s),
            https_enabled: crate::settings_service::https_supported_now()
                && s.https_enabled.unwrap_or(false),
        }
    }

    pub fn status(&self, client_ip: &str) -> Value {
        json!({
            "enabled": self.is_enabled(),
            "is_local": auth::is_local_ip(client_ip),
        })
    }

    pub fn issue_download_token(&self) -> Result<String, CoreError> {
        let s = self.load_settings();
        let salt = s.access_password_salt.clone().unwrap_or_default();
        let hash = s.access_password_hash.clone().unwrap_or_default();
        if salt.is_empty() || hash.is_empty() {
            return Ok(String::new());
        }
        auth::issue_download_token(&self.layout.data_dir(), &salt, &hash)
    }

    pub fn verify_download_token(&self, token: &str) -> bool {
        let s = self.load_settings();
        let salt = s.access_password_salt.clone().unwrap_or_default();
        let hash = s.access_password_hash.clone().unwrap_or_default();
        if salt.is_empty() || hash.is_empty() {
            return false;
        }
        auth::verify_download_token(&self.layout.data_dir(), &salt, &hash, token)
    }

    fn set_password_internal(&self, password: &str) -> Result<Option<String>, CoreError> {
        if password.is_empty() {
            self.update_settings(|s| {
                s.access_password_hash = None;
                s.access_password_salt = None;
                s.local_access_auth = Some(false);
            })?;
            return Ok(None);
        }
        let (salt, hash) = hash_password(password);
        self.update_settings(|s| {
            s.access_password_salt = Some(salt.clone());
            s.access_password_hash = Some(hash.clone());
        })?;
        let ttl = self.get_token_ttl();
        Ok(Some(issue_token(&salt, &hash, ttl)))
    }

    pub fn set_password(&self, password: &str) -> Result<Option<String>, CoreError> {
        self.set_password_internal(password)
    }

    fn locked_exception(&self, guard_key: &str, lang: Lang) -> ApiError {
        let remaining = self
            .guard
            .lock()
            .map(|g| g.remaining_lockout(guard_key))
            .unwrap_or(0.0);
        tracing::warn!(
            "尝试过于频繁，已锁定: {guard_key}（剩余 {:.0} 秒）",
            remaining
        );
        ApiError::new(429, message(lang, "error.access_login_locked", &[]))
            .with_header("Retry-After", (remaining as i64).to_string())
    }

    pub fn login(
        &self,
        params: &Value,
        client_ip: &str,
        lang: Lang,
    ) -> Result<(Value, Vec<(String, String)>), ApiError> {
        let s = self.load_settings();
        if !enabled_from(&s) {
            return Err(ApiError::biz(message(
                lang,
                "error.access_password_not_enabled",
                &[],
            )));
        }
        let password = params
            .get("password")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let guard_key = format!("login:{client_ip}");
        let delay = {
            let mut guard = self
                .guard
                .lock()
                .map_err(|_| ApiError::new(500, message(lang, "error.server_error", &[])))?;
            guard.acquire(&guard_key)
        };
        let Some(delay) = delay else {
            return Err(self.locked_exception(&guard_key, lang));
        };
        let salt = s.access_password_salt.clone().unwrap_or_default();
        let hash = s.access_password_hash.clone().unwrap_or_default();
        if !verify_password(password, &salt, &hash) {
            tracing::warn!("访问密码校验失败 (client={client_ip})");
            let locked = {
                let mut guard = self
                    .guard
                    .lock()
                    .map_err(|_| ApiError::new(500, message(lang, "error.server_error", &[])))?;
                guard.record_failure(&guard_key);
                guard.is_locked(&guard_key)
            };
            if locked {
                return Err(self.locked_exception(&guard_key, lang));
            }
            return Err(
                ApiError::new(401, message(lang, "error.access_password_incorrect", &[]))
                    .with_header("Retry-After", (delay as i64).to_string()),
            );
        }
        if let Ok(mut guard) = self.guard.lock() {
            guard.reset(&guard_key);
        }
        let ttl = ttl_from(&s);
        let https =
            crate::settings_service::https_supported_now() && s.https_enabled.unwrap_or(false);
        let token = issue_token(&salt, &hash, ttl);
        let cookie = token_cookie_header(&token, ttl, https);
        tracing::info!("访问密码校验成功，已签发访问令牌 (client={client_ip})");
        let data = json!({
            "expires_in": ttl,
            "message": message(lang, "auth.login_success", &[]),
        });
        Ok((data, vec![("Set-Cookie".to_string(), cookie)]))
    }

    pub fn set_password_action(
        &self,
        params: &Value,
        client_ip: &str,
        lang: Lang,
    ) -> Result<(Value, Vec<(String, String)>), ApiError> {
        let password = params
            .get("password")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let old_password = params
            .get("old_password")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if !password.is_empty() && password.chars().count() < 4 {
            return Err(ApiError::new(
                400,
                message(lang, "error.access_password_too_short", &[]),
            ));
        }
        let s = self.load_settings();
        let is_local = auth::is_local_ip(client_ip);
        if enabled_from(&s) && !is_local {
            let guard_key = format!("set_password:{client_ip}");
            let delay = {
                let mut guard = self
                    .guard
                    .lock()
                    .map_err(|_| ApiError::new(500, message(lang, "error.server_error", &[])))?;
                guard.acquire(&guard_key)
            };
            let Some(delay) = delay else {
                return Err(self.locked_exception(&guard_key, lang));
            };
            let salt = s.access_password_salt.clone().unwrap_or_default();
            let hash = s.access_password_hash.clone().unwrap_or_default();
            if !verify_password(old_password, &salt, &hash) {
                tracing::warn!("旧密码校验失败，拒绝修改/清除访问密码 (client={client_ip})");
                let locked = {
                    let mut guard = self.guard.lock().map_err(|_| {
                        ApiError::new(500, message(lang, "error.server_error", &[]))
                    })?;
                    guard.record_failure(&guard_key);
                    guard.is_locked(&guard_key)
                };
                if locked {
                    return Err(self.locked_exception(&guard_key, lang));
                }
                return Err(ApiError::new(
                    401,
                    message(lang, "error.access_old_password_incorrect", &[]),
                )
                .with_header("Retry-After", (delay as i64).to_string()));
            }
            if let Ok(mut guard) = self.guard.lock() {
                guard.reset(&guard_key);
            }
        }
        let token = self
            .set_password_internal(password)
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        if password.is_empty() {
            tracing::info!("已清除访问密码");
        } else {
            tracing::info!("已更新访问密码");
        }
        let ttl = self.get_token_ttl();
        let https = self.https_enabled();
        if !password.is_empty() {
            let cookie = token_cookie_header(token.as_deref().unwrap_or(""), ttl, https);
            let data = json!({
                "enabled": true,
                "message": message(lang, "auth.password_set", &[]),
            });
            Ok((data, vec![("Set-Cookie".to_string(), cookie)]))
        } else {
            let data = json!({
                "enabled": false,
                "message": message(lang, "auth.password_cleared", &[]),
            });
            Ok((
                data,
                vec![("Set-Cookie".to_string(), clear_token_cookie_header(https))],
            ))
        }
    }

    pub fn set_local_access_auth(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let enabled = params.get("enabled").map(truthy).unwrap_or(false);
        if enabled && !self.is_enabled() {
            return Err(ApiError::biz(message(
                lang,
                "error.access_password_not_enabled",
                &[],
            )));
        }
        self.update_settings(|s| s.local_access_auth = Some(enabled))
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        Ok(json!({ "enabled": self.is_local_auth_enabled() }))
    }

    pub fn set_token_ttl(&self, params: &Value) -> Result<Value, ApiError> {
        let seconds = params
            .get("seconds")
            .and_then(|v| match v {
                Value::Number(n) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)),
                Value::String(s) => s.trim().parse::<i64>().ok(),
                _ => None,
            })
            .unwrap_or(DEFAULT_TOKEN_TTL_SECONDS);
        let ttl = clamp_ttl(seconds);
        self.update_settings(|s| s.access_token_ttl_seconds = Some(ttl))
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        tracing::info!("已更新访问令牌有效期: {ttl} 秒");
        Ok(json!({ "token_ttl": ttl }))
    }

    pub fn reset_password(&self, lang: Lang) -> Result<Value, ApiError> {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
        let mut new_password = String::with_capacity(12);
        for _ in 0..12 {
            let idx = (rand::random::<u8>() as usize) % ALPHABET.len();
            new_password.push(ALPHABET[idx] as char);
        }
        self.set_password_internal(&new_password)
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        let target_dir = if eui_platform::env::is_fn_system() {
            self.layout
                .config_dir()
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| self.layout.base().to_path_buf())
        } else {
            self.layout
                .log_dir()
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| self.layout.base().to_path_buf())
        };
        std::fs::create_dir_all(&target_dir).map_err(|e| ApiError::new(500, e.to_string()))?;
        let password_file = target_dir.join("access_password.txt");
        std::fs::write(&password_file, &new_password)
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        tracing::info!("已重置访问密码，密码文件: {}", password_file.display());
        let _ = lang;
        Ok(json!({ "password_file": password_file.to_string_lossy() }))
    }
}

fn enabled_from(s: &AppSettings) -> bool {
    let salt = s.access_password_salt.as_deref().unwrap_or("");
    let hash = s.access_password_hash.as_deref().unwrap_or("");
    !salt.is_empty() && !hash.is_empty()
}

fn ttl_from(s: &AppSettings) -> i64 {
    clamp_ttl(
        s.access_token_ttl_seconds
            .unwrap_or(DEFAULT_TOKEN_TTL_SECONDS),
    )
}

pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Value::String(s) => !s.is_empty() && !s.eq_ignore_ascii_case("false") && s != "0",
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attempt_guard_backoff_and_lockout_in_memory() {
        let mut g = AttemptGuard::new(2);
        assert_eq!(g.acquire("k"), Some(0.0));
        g.record_failure("k"); // 1
        assert_eq!(g.acquire("k"), Some(0.0));
        g.record_failure("k"); // 2
        assert_eq!(g.acquire("k"), Some(4.0)); // 1.0 * 2^2
        for _ in 0..5 {
            g.record_failure("k");
        }
        assert!(g.is_locked("k"));
        assert!(g.acquire("k").is_none());
        assert!(g.remaining_lockout("k") > 0.0);
        g.reset("k");
        assert!(!g.is_locked("k"));
        assert_eq!(g.acquire("k"), Some(0.0));
    }

    #[test]
    fn attempt_guard_persists_lockout_across_processes() {
        let base = std::env::temp_dir().join(format!(
            "eui-attempt-{}-{}",
            std::process::id(),
            crate::download::random_id(6)
        ));
        let store = base.join("attempt_guard.json");
        {
            let mut g = AttemptGuard::with_persistence(2, store.clone());
            for _ in 0..7 {
                g.record_failure("login:203.0.113.9");
            }
            assert!(g.is_locked("login:203.0.113.9"));
        }
        // 新实例模拟 CGI 新进程：从文件恢复锁定状态。
        let mut g2 = AttemptGuard::with_persistence(2, store.clone());
        assert!(g2.is_locked("login:203.0.113.9"));
        assert!(g2.acquire("login:203.0.113.9").is_none());
        assert!(g2.remaining_lockout("login:203.0.113.9") > 0.0);
        assert_eq!(g2.acquire("set_password:203.0.113.9"), Some(0.0));
        g2.reset("login:203.0.113.9");
        // 再次新实例：锁定已清除。
        let g3 = AttemptGuard::with_persistence(2, store.clone());
        assert!(!g3.is_locked("login:203.0.113.9"));
        let safe = base.parent() == Some(std::env::temp_dir().as_path())
            && base
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-attempt-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&base);
        }
    }
}
