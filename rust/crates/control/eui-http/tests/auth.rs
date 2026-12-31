//! 鉴权 parity 测试（对齐 `auth.py` 行为）。

use eui_http::auth::{
    get_client_ip, hash_password, is_cross_site_request, issue_download_token, issue_token,
    verify_download_token, verify_password, verify_token, Env,
};

fn env(entries: &[(&str, &str)]) -> Env {
    entries
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
}

#[test]
fn password_roundtrip() {
    let (salt, hash) = hash_password("secret123");
    assert!(verify_password("secret123", &salt, &hash));
    assert!(!verify_password("wrong", &salt, &hash));
    assert!(!verify_password("secret123", "bad", "bad")); // 非法 hex
}

#[test]
fn python_legacy_pbkdf2_and_token_golden() {
    // 由 CPython 3.12 hashlib 生成的旧哈希/令牌 golden（对齐 auth.py 格式）。
    let golden: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../../tools/compat-check/golden/pbkdf2_legacy.json"
    ))
    .unwrap();
    assert_eq!(golden["iterations"], serde_json::json!(120_000));
    let password = golden["password"].as_str().unwrap();
    let salt = golden["salt_hex"].as_str().unwrap();
    let hash = golden["hash_hex"].as_str().unwrap();
    assert!(
        verify_password(password, salt, hash),
        "Python PBKDF2 旧哈希应可登录"
    );
    assert!(!verify_password("wrong-password", salt, hash));

    // Python 签发的自包含令牌（payload = 过期时间戳）应通过 Rust 校验。
    let token = golden["token"].as_str().unwrap();
    let exp = verify_token(token, salt, hash).expect("Python token should verify");
    assert_eq!(
        exp,
        golden["token_payload"]
            .as_str()
            .unwrap()
            .parse::<i64>()
            .unwrap()
    );
    // 篡改 payload 后签名不再匹配。
    let tampered = token.replacen("MTg5MzQ1NjAwMA", "MTg5MzQ1NjAwMQ", 1);
    assert!(verify_token(&tampered, salt, hash).is_none());
}

#[test]
fn token_roundtrip() {
    let (salt, hash) = hash_password("pw");
    let token = issue_token(&salt, &hash, 3600);
    assert!(verify_token(&token, &salt, &hash).is_some());

    // 篡改签名 → 无效
    let mut tampered = token.clone();
    tampered.pop();
    assert!(verify_token(&tampered, &salt, &hash).is_none());
}

#[test]
fn token_expiry() {
    let (salt, hash) = hash_password("pw");
    let expired = issue_token(&salt, &hash, -10); // 已过期
    assert!(verify_token(&expired, &salt, &hash).is_none());
}

#[test]
fn client_ip_direct_and_proxy() {
    // 直连：REMOTE_ADDR 非占位 → 直接返回
    assert_eq!(
        get_client_ip(&env(&[("REMOTE_ADDR", "1.2.3.4")])),
        "1.2.3.4"
    );
    // 反代：REMOTE_ADDR 为回环，取 X-Real-IP
    assert_eq!(
        get_client_ip(&env(&[
            ("REMOTE_ADDR", "127.0.0.1"),
            ("HTTP_X_REAL_IP", "5.6.7.8")
        ])),
        "5.6.7.8"
    );
    // 反代：取 X-Forwarded-For 末位（可信代理追加真实 IP 到末尾）
    assert_eq!(
        get_client_ip(&env(&[
            ("REMOTE_ADDR", "127.0.0.1"),
            ("HTTP_X_FORWARDED_FOR", "1.1.1.1, 9.9.9.9")
        ])),
        "9.9.9.9"
    );
}

#[test]
fn csrf_detection() {
    let mut e = env(&[
        ("HTTP_ORIGIN", "http://evil.com"),
        ("HTTP_HOST", "127.0.0.1:5666"),
    ]);
    assert!(is_cross_site_request("POST", &e)); // Origin != Host
    e.insert("HTTP_SEC_FETCH_SITE".to_string(), "cross-site".to_string());
    assert!(is_cross_site_request("POST", &e));
    assert!(!is_cross_site_request("GET", &e)); // 只读方法不拦截
}

#[test]
fn download_token_one_time() {
    let (salt, hash) = hash_password("pw");
    let dir = std::env::temp_dir().join(format!("eui-dltoken-{}", std::process::id()));
    let token = issue_download_token(&dir, &salt, &hash).unwrap();
    assert!(verify_download_token(&dir, &salt, &hash, &token));
    assert!(!verify_download_token(&dir, &salt, &hash, &token)); // 一次性
    let _ = std::fs::remove_dir_all(&dir);
}
