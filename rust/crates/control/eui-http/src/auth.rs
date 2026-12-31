//! 无状态访问鉴权（对齐 `backend/http_dispatcher/auth.py`，逐字段一致）。
//!
//! - PBKDF2-HMAC-SHA256 密码哈希；
//! - HMAC-SHA256 自包含令牌（payload = 过期时间戳）；
//! - 一次性下载令牌（文件落盘，兼容 CGI 无状态）。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use eui_domain::CoreError;
use hmac::{Hmac, Mac};
use sha2::Sha256;

pub const TOKEN_COOKIE_NAME: &str = "eui_token";
pub const PBKDF2_ITERATIONS: u32 = 120_000;
pub const DEFAULT_TOKEN_TTL_SECONDS: i64 = 30 * 60;
pub const MIN_TOKEN_TTL_SECONDS: i64 = 60;
pub const MAX_TOKEN_TTL_SECONDS: i64 = 7 * 24 * 60 * 60;
pub const DOWNLOAD_TOKEN_TTL_SECONDS: i64 = 60;

type HmacSha256 = Hmac<Sha256>;

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex_decode(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok())
        .collect()
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    a.iter()
        .zip(b.iter())
        .fold(0u8, |acc, (x, y)| acc | (x ^ y))
        == 0
}

/// 生成密码哈希，返回 `(salt_hex, hash_hex)`。
pub fn hash_password(password: &str) -> (String, String) {
    let salt: [u8; 16] = rand::random();
    let mut dk = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, PBKDF2_ITERATIONS, &mut dk);
    (hex_encode(&salt), hex_encode(&dk))
}

pub fn verify_password(password: &str, salt_hex: &str, hash_hex: &str) -> bool {
    if password.is_empty() || salt_hex.is_empty() || hash_hex.is_empty() {
        return false;
    }
    let salt = match hex_decode(salt_hex) {
        Some(s) => s,
        None => return false,
    };
    let expected = match hex_decode(hash_hex) {
        Some(h) => h,
        None => return false,
    };
    let mut dk = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, PBKDF2_ITERATIONS, &mut dk);
    constant_time_eq(&dk, &expected)
}

fn signing_key(salt_hex: &str, hash_hex: &str) -> Vec<u8> {
    format!("{salt_hex}:{hash_hex}").into_bytes()
}

fn sign(payload: &str, key: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(key).expect("hmac key");
    mac.update(payload.as_bytes());
    hex_encode(&mac.finalize().into_bytes())
}

/// 签发令牌：`{base64url(exp)}.{sig}`。
pub fn issue_token(salt_hex: &str, hash_hex: &str, ttl: i64) -> String {
    let exp = unix_now() + ttl;
    let payload = exp.to_string();
    let sig = sign(&payload, &signing_key(salt_hex, hash_hex));
    let encoded = URL_SAFE_NO_PAD.encode(payload.as_bytes());
    format!("{encoded}.{sig}")
}

/// 校验令牌，合法且未过期返回 `Some(exp)`。
pub fn verify_token(token: &str, salt_hex: &str, hash_hex: &str) -> Option<i64> {
    if token.is_empty() || !token.contains('.') || salt_hex.is_empty() || hash_hex.is_empty() {
        return None;
    }
    let (encoded, sig) = token.rsplit_once('.')?;
    let payload = String::from_utf8(URL_SAFE_NO_PAD.decode(encoded).ok()?).ok()?;
    let exp: i64 = payload.parse().ok()?;
    let expected = sign(&payload, &signing_key(salt_hex, hash_hex));
    if !constant_time_eq(sig.as_bytes(), expected.as_bytes()) {
        return None;
    }
    if unix_now() > exp {
        return None;
    }
    Some(exp)
}

pub fn verify_and_renew(
    token: &str,
    salt_hex: &str,
    hash_hex: &str,
    ttl: i64,
) -> (bool, Option<String>) {
    let Some(exp) = verify_token(token, salt_hex, hash_hex) else {
        return (false, None);
    };
    let remaining = exp - unix_now();
    if remaining <= ttl / 2 {
        return (true, Some(issue_token(salt_hex, hash_hex, ttl)));
    }
    (true, None)
}

/// 令牌有效期夹取 `[MIN, MAX]`。
pub fn clamp_ttl(ttl: i64) -> i64 {
    ttl.clamp(MIN_TOKEN_TTL_SECONDS, MAX_TOKEN_TTL_SECONDS)
}

pub fn effective_https_enabled(state: &crate::dispatcher::AuthState, env: &Env) -> bool {
    let forwarded = env_get(env, "HTTP_X_FORWARDED_PROTO")
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .eq_ignore_ascii_case("https");
    state.https_enabled || forwarded
}

pub fn token_cookie_header(token: &str, ttl: i64, https_enabled: bool) -> String {
    let secure = if https_enabled { "; Secure" } else { "" };
    format!("{TOKEN_COOKIE_NAME}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={ttl}{secure}")
}

pub fn clear_token_cookie_header(https_enabled: bool) -> String {
    let secure = if https_enabled { "; Secure" } else { "" };
    format!("{TOKEN_COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0{secure}")
}

// ── 请求来源 / CSRF ────────────────────────────────────────────

/// 请求环境（CGI 风格键，兼容线程模式显式传入）。
pub type Env = HashMap<String, String>;

fn env_get(env: &Env, key: &str) -> String {
    env.get(key).cloned().unwrap_or_default()
}

pub fn extract_token(env: &Env) -> String {
    let cookie = env_get(env, "HTTP_COOKIE");
    for item in cookie.split(';') {
        if let Some((name, value)) = item.trim().split_once('=') {
            if name == TOKEN_COOKIE_NAME && !value.is_empty() {
                return value.to_string();
            }
        }
    }
    String::new()
}

fn is_loopback(ip: &str) -> bool {
    matches!(ip, "127.0.0.1" | "::1" | "localhost" | "0:0:0:0:0:0:0:1")
}

/// 判断 IP 是否属于本机回环地址（对齐 `is_local_ip`）。
pub fn is_local_ip(ip: &str) -> bool {
    !ip.is_empty() && is_loopback(ip)
}

fn is_proxy_marker(ip: &str) -> bool {
    ip.is_empty() || ip == "@" || is_loopback(ip)
}

/// 获取客户端真实 IP（直连取 REMOTE_ADDR；反代取 X-Real-IP / X-Forwarded-For 末位）。
pub fn get_client_ip(env: &Env) -> String {
    let remote = env_get(env, "REMOTE_ADDR").trim().to_string();
    if !remote.is_empty() && !is_proxy_marker(&remote) {
        return remote;
    }
    let real = env_get(env, "HTTP_X_REAL_IP").trim().to_string();
    if !real.is_empty() {
        return real.split(',').next().unwrap_or("").trim().to_string();
    }
    let fwd = env_get(env, "HTTP_X_FORWARDED_FOR");
    let parts: Vec<&str> = fwd
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect();
    if let Some(last) = parts.last() {
        return (*last).to_string();
    }
    remote
}

pub fn is_local_client(env: &Env) -> bool {
    let ip = get_client_ip(env);
    tracing::debug!("请求客户端 IP: {ip}");
    if ip.is_empty() || ip == "@" {
        return false;
    }
    is_loopback(&ip)
}

fn origin_host(origin: &str) -> String {
    origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
        .unwrap_or(origin)
        .split('/')
        .next()
        .unwrap_or("")
        .to_string()
}

/// 浏览器跨站请求（CSRF）：仅对状态变更方法。
pub fn is_cross_site_request(method: &str, env: &Env) -> bool {
    let m = method.to_uppercase();
    if matches!(m.as_str(), "GET" | "HEAD" | "OPTIONS") {
        return false;
    }
    if env_get(env, "HTTP_SEC_FETCH_SITE").trim().to_lowercase() == "cross-site" {
        return true;
    }
    let origin = env_get(env, "HTTP_ORIGIN").trim().to_string();
    if !origin.is_empty() {
        let host = env_get(env, "HTTP_HOST").trim().to_string();
        let oh = origin_host(&origin);
        if !oh.is_empty() && !host.is_empty() && oh != host {
            return true;
        }
    }
    false
}

// ── 一次性下载令牌（文件落盘，兼容 CGI 无状态） ─────────────────

fn download_token_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("download_tokens")
}

fn download_token_file(data_dir: &Path, nonce: &str) -> PathBuf {
    download_token_dir(data_dir).join(format!("{nonce}.json"))
}

pub fn issue_download_token(
    data_dir: &Path,
    salt_hex: &str,
    hash_hex: &str,
) -> Result<String, CoreError> {
    let nonce = URL_SAFE_NO_PAD.encode(rand::random::<[u8; 16]>());
    let sig = sign(&nonce, &signing_key(salt_hex, hash_hex));
    let token = format!("{nonce}.{sig}");
    let file = download_token_file(data_dir, &nonce);
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let body = serde_json::json!({ "exp": unix_now() + DOWNLOAD_TOKEN_TTL_SECONDS });
    std::fs::write(&file, body.to_string())?;
    sweep_download_tokens(data_dir);
    Ok(token)
}

/// 校验一次性下载令牌：签名合法、未过期、且仅能使用一次（校验后立即删除）。
pub fn verify_download_token(data_dir: &Path, salt_hex: &str, hash_hex: &str, token: &str) -> bool {
    if token.is_empty() || !token.contains('.') {
        return false;
    }
    let (nonce, sig) = token.split_once('.').unwrap_or(("", ""));
    if nonce.is_empty() || salt_hex.is_empty() || hash_hex.is_empty() {
        return false;
    }
    let expected = sign(nonce, &signing_key(salt_hex, hash_hex));
    if !constant_time_eq(sig.as_bytes(), expected.as_bytes()) {
        return false;
    }
    let file = download_token_file(data_dir, nonce);
    let exp = match std::fs::read_to_string(&file)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get("exp").and_then(|e| e.as_f64()))
    {
        Some(e) => e,
        None => return false,
    };
    if unix_now() as f64 > exp {
        let _ = std::fs::remove_file(&file);
        return false;
    }
    // 一次性：校验通过立即删除。
    std::fs::remove_file(&file).is_ok()
}

pub fn sweep_download_tokens(data_dir: &Path) {
    let dir = download_token_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return;
    };
    let now = unix_now();
    for entry in entries.flatten() {
        let path = entry.path();
        if let Ok(meta) = entry.metadata() {
            if let Ok(modified) = meta.modified() {
                let age = SystemTime::now()
                    .duration_since(modified)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                if age > DOWNLOAD_TOKEN_TTL_SECONDS {
                    let _ = std::fs::remove_file(path);
                }
            }
        }
        let _ = now;
    }
}
