//! HTTPS 自签证书生成（对齐 `backend/utils/https_cert.py` 路径/内容语义）。
//!
//! 离线依赖集不含 `rcgen`，这里直接用 `ring` 生成 ECDSA P-256 密钥并手写最小
//! X.509 v3 DER 证书（基本约束/密钥用途/扩展密钥用途/SAN），输出 PEM：
//! `data/https/server.crt` + `data/https/server.key`（权限 0600）。
//! 现代浏览器与 rustls 均支持 ECDSA P-256 服务端证书。

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use ring::rand::SystemRandom;
use ring::signature::{EcdsaKeyPair, KeyPair, ECDSA_P256_SHA256_ASN1_SIGNING};

const CERT_LABEL: &str = "CERTIFICATE";
const KEY_LABEL: &str = "PRIVATE KEY";

const OID_EC_PUBLIC_KEY: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01];
const OID_PRIME256V1: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07];
const OID_ECDSA_WITH_SHA256: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02];
const OID_COMMON_NAME: &[u8] = &[0x55, 0x04, 0x03];
const OID_ORGANIZATION: &[u8] = &[0x55, 0x04, 0x0A];
const OID_BASIC_CONSTRAINTS: &[u8] = &[0x55, 0x1D, 0x13];
const OID_KEY_USAGE: &[u8] = &[0x55, 0x1D, 0x0F];
const OID_EXT_KEY_USAGE: &[u8] = &[0x55, 0x1D, 0x25];
const OID_SUBJECT_ALT_NAME: &[u8] = &[0x55, 0x1D, 0x11];
const OID_SERVER_AUTH: &[u8] = &[0x2B, 0x06, 0x01, 0x05, 0x05, 0x07, 0x03, 0x01];

/// 生成参数（对齐 Python `https_cert._collect_domains/_collect_ips` 与固定主题）。
#[derive(Debug, Clone)]
pub struct CertOptions {
    pub common_name: String,
    pub organization: String,
    pub domains: Vec<String>,
    pub ips: Vec<[u8; 4]>,
    pub validity_days: u32,
}

impl Default for CertOptions {
    fn default() -> Self {
        Self {
            common_name: "EasyTier-EUI".to_string(),
            organization: "EasyTier-EUI".to_string(),
            domains: vec!["localhost".to_string()],
            ips: vec![[127, 0, 0, 1]],
            validity_days: 3650,
        }
    }
}

/// 证书与私钥材料（PEM 文本 + DER 字节）。
#[derive(Debug, Clone)]
pub struct CertKey {
    pub cert_pem: String,
    pub key_pem: String,
    pub cert_der: Vec<u8>,
    pub key_der: Vec<u8>,
}

/// 确保自签证书存在；`force=true` 强制重新生成（对齐 `ensure_cert`）。
pub fn ensure_cert(
    cert_path: &Path,
    key_path: &Path,
    opts: &CertOptions,
    force: bool,
) -> Result<CertKey, String> {
    if !force && cert_path.exists() && key_path.exists() {
        return load_cert_key(cert_path, key_path);
    }
    let ck = generate_self_signed(opts)?;
    if let Some(parent) = cert_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if let Some(parent) = key_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    std::fs::write(cert_path, &ck.cert_pem).map_err(|e| {
        tracing::error!("生成 HTTPS 自签证书失败: {e}");
        e.to_string()
    })?;
    std::fs::write(key_path, &ck.key_pem).map_err(|e| {
        tracing::error!("生成 HTTPS 自签证书失败: {e}");
        e.to_string()
    })?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(key_path, std::fs::Permissions::from_mode(0o600));
    }
    tracing::info!("HTTPS 自签证书已生成: {}", cert_path.display());
    Ok(ck)
}

/// 从 PEM 文件加载证书与私钥（返回 DER 供 rustls 使用）。
pub fn load_cert_key(cert_path: &Path, key_path: &Path) -> Result<CertKey, String> {
    let cert_pem = std::fs::read_to_string(cert_path).map_err(|e| e.to_string())?;
    let key_pem = std::fs::read_to_string(key_path).map_err(|e| e.to_string())?;
    let cert_der = parse_pem_label(&cert_pem, CERT_LABEL)
        .ok_or_else(|| "server.crt 缺少 CERTIFICATE PEM 块".to_string())?;
    let key_der = parse_pem_label(&key_pem, KEY_LABEL)
        .ok_or_else(|| "server.key 缺少 PRIVATE KEY PEM 块".to_string())?;
    Ok(CertKey {
        cert_pem,
        key_pem,
        cert_der,
        key_der,
    })
}

/// 解析 PEM 指定标签的第一个块并解码为 DER。
pub fn parse_pem_label(pem: &str, label: &str) -> Option<Vec<u8>> {
    let begin = format!("-----BEGIN {label}-----");
    let end = format!("-----END {label}-----");
    let mut inside = false;
    let mut b64 = String::new();
    for line in pem.lines() {
        let line = line.trim();
        if line == begin {
            inside = true;
            continue;
        }
        if line == end && inside {
            let cleaned: String = b64.chars().filter(|c| !c.is_whitespace()).collect();
            return STANDARD.decode(cleaned).ok();
        }
        if inside {
            b64.push_str(line);
        }
    }
    None
}

/// 生成 ECDSA P-256 自签 X.509 v3 证书。
pub fn generate_self_signed(opts: &CertOptions) -> Result<CertKey, String> {
    let rng = SystemRandom::new();
    let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
        .map_err(|_| "生成 ECDSA 密钥失败".to_string())?;
    let key_der = pkcs8.as_ref().to_vec();
    let key_pair = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &key_der, &rng)
        .map_err(|_| "加载生成的 ECDSA 密钥失败".to_string())?;
    let public_key = key_pair.public_key().as_ref();

    let subject = name_der(&opts.common_name, &opts.organization);
    let alg_id = seq(&[oid(OID_ECDSA_WITH_SHA256)]);

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let not_before = time_der(now - 86_400);
    let not_after = time_der(now + opts.validity_days as i64 * 86_400);
    let validity = seq(&[not_before, not_after]);

    let mut serial = rand::random::<[u8; 16]>();
    serial[0] &= 0x7F;
    if serial[0] == 0 {
        serial[0] = 1;
    }

    let spki = seq(&[
        seq(&[oid(OID_EC_PUBLIC_KEY), oid(OID_PRIME256V1)]),
        bit_string(public_key),
    ]);

    // extensions: basicConstraints(critical) + keyUsage(critical) + extKeyUsage + subjectAltName
    let basic_constraints = ext(OID_BASIC_CONSTRAINTS, true, &seq(&[]));
    // digitalSignature(bit0) + keyEncipherment(bit2) = 0xA0, 5 unused bits（对齐 Python KeyUsage）
    let key_usage = ext(OID_KEY_USAGE, true, &tlv(0x03, &[0x05, 0xA0]));
    let ext_key_usage = ext(OID_EXT_KEY_USAGE, false, &seq(&[oid(OID_SERVER_AUTH)]));
    let mut san_items: Vec<Vec<u8>> = Vec::new();
    for domain in &opts.domains {
        let mut der = vec![0x82];
        push_der_len(&mut der, domain.len());
        der.extend_from_slice(domain.as_bytes());
        san_items.push(der);
    }
    for ip in &opts.ips {
        let mut der = vec![0x87];
        push_der_len(&mut der, 4);
        der.extend_from_slice(ip);
        san_items.push(der);
    }
    let san = ext(OID_SUBJECT_ALT_NAME, false, &seq(&san_items));
    let extensions = tlv(
        0xA3,
        &seq(&[basic_constraints, key_usage, ext_key_usage, san]),
    );

    let tbs = seq(&[
        tlv(0xA0, &integer(&[2])),
        integer(&serial),
        alg_id.clone(),
        subject.clone(),
        validity,
        subject,
        spki,
        extensions,
    ]);

    let signature = key_pair
        .sign(&rng, &tbs)
        .map_err(|_| "证书签名失败".to_string())?;
    let cert_der = seq(&[tbs, alg_id, bit_string(signature.as_ref())]);

    Ok(CertKey {
        cert_pem: pem_encode(CERT_LABEL, &cert_der),
        key_pem: pem_encode(KEY_LABEL, &key_der),
        cert_der,
        key_der,
    })
}

fn pem_encode(label: &str, der: &[u8]) -> String {
    let b64 = STANDARD.encode(der);
    let mut out = format!("-----BEGIN {label}-----\n");
    for chunk in b64.as_bytes().chunks(64) {
        out.push_str(std::str::from_utf8(chunk).unwrap_or(""));
        out.push('\n');
    }
    out.push_str(&format!("-----END {label}-----\n"));
    out
}

// ── 最小 DER 编码器 ──────────────────────────────────────────────────────────

fn push_der_len(out: &mut Vec<u8>, len: usize) {
    if len < 0x80 {
        out.push(len as u8);
    } else if len < 0x100 {
        out.push(0x81);
        out.push(len as u8);
    } else if len < 0x10000 {
        out.push(0x82);
        out.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        out.push(0x83);
        out.push((len >> 16) as u8);
        out.push((len >> 8) as u8);
        out.push(len as u8);
    }
}

fn tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(content.len() + 6);
    out.push(tag);
    push_der_len(&mut out, content.len());
    out.extend_from_slice(content);
    out
}

fn concat(parts: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

fn seq(parts: &[Vec<u8>]) -> Vec<u8> {
    tlv(0x30, &concat(parts))
}

fn oid(bytes: &[u8]) -> Vec<u8> {
    tlv(0x06, bytes)
}

fn integer(bytes: &[u8]) -> Vec<u8> {
    let mut content = Vec::with_capacity(bytes.len() + 1);
    if bytes.first().map(|b| b & 0x80 != 0).unwrap_or(false) {
        content.push(0);
    }
    content.extend_from_slice(bytes);
    tlv(0x02, &content)
}

fn bit_string(bytes: &[u8]) -> Vec<u8> {
    let mut content = Vec::with_capacity(bytes.len() + 1);
    content.push(0);
    content.extend_from_slice(bytes);
    tlv(0x03, &content)
}

fn octet_string(bytes: &[u8]) -> Vec<u8> {
    tlv(0x04, bytes)
}

fn utf8_string(s: &str) -> Vec<u8> {
    tlv(0x0C, s.as_bytes())
}

fn name_der(common_name: &str, organization: &str) -> Vec<u8> {
    let cn = tlv(
        0x31,
        &seq(&[oid(OID_COMMON_NAME), utf8_string(common_name)]),
    );
    let org = tlv(
        0x31,
        &seq(&[oid(OID_ORGANIZATION), utf8_string(organization)]),
    );
    seq(&[cn, org])
}

fn ext(oid_bytes: &[u8], critical: bool, value_der: &[u8]) -> Vec<u8> {
    let mut parts = vec![oid(oid_bytes)];
    if critical {
        parts.push(vec![0x01, 0x01, 0xFF]);
    }
    parts.push(octet_string(value_der));
    seq(&parts)
}

fn time_der(unix_secs: i64) -> Vec<u8> {
    let (year, month, day, hour, min, sec) = unix_to_utc(unix_secs);
    if (1950..=2049).contains(&year) {
        let s = format!(
            "{:02}{:02}{:02}{:02}{:02}{:02}Z",
            year % 100,
            month,
            day,
            hour,
            min,
            sec
        );
        tlv(0x17, s.as_bytes())
    } else {
        let s = format!("{year:04}{month:02}{day:02}{hour:02}{min:02}{sec:02}Z");
        tlv(0x18, s.as_bytes())
    }
}

/// Unix 秒 → UTC (year, month, day, hour, minute, second)。
fn unix_to_utc(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400) as u32;
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    if m <= 2 {
        y += 1;
    }
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let sec = rem % 60;
    (y, m, d, hour, min, sec)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("eui-https-{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn unix_time_conversion() {
        assert_eq!(unix_to_utc(0), (1970, 1, 1, 0, 0, 0));
        assert_eq!(unix_to_utc(1_893_456_000), (2030, 1, 1, 0, 0, 0));
        assert_eq!(unix_to_utc(1_709_164_800), (2024, 2, 29, 0, 0, 0));
    }

    #[test]
    fn generate_save_load_and_force_regenerate() {
        let dir = temp_root("gen");
        let cert = dir.join("server.crt");
        let key = dir.join("server.key");
        let opts = CertOptions {
            domains: vec![
                "localhost".into(),
                "*.fnos.net".into(),
                "*.5ddd.com".into(),
                "office.app.5ddd.com".into(),
            ],
            ips: vec![[127, 0, 0, 1], [192, 168, 1, 10]],
            ..Default::default()
        };
        let ck = ensure_cert(&cert, &key, &opts, false).unwrap();
        assert!(ck.cert_pem.starts_with("-----BEGIN CERTIFICATE-----"));
        assert!(ck.key_pem.starts_with("-----BEGIN PRIVATE KEY-----"));
        assert!(ck.cert_der.len() > 300 && ck.key_der.len() > 100);
        assert!(cert.exists() && key.exists());

        // SAN 中应包含 DNS 与 IPv4 原始字节。
        let find = |needle: &[u8]| ck.cert_der.windows(needle.len()).any(|w| w == needle);
        assert!(find(b"localhost"));
        assert!(find(b"*.fnos.net"));
        assert!(find(&[127, 0, 0, 1]));
        assert!(find(&[192, 168, 1, 10]));

        // force=false 复用磁盘文件（相同 DER）。
        let loaded = ensure_cert(&cert, &key, &opts, false).unwrap();
        assert_eq!(loaded.cert_der, ck.cert_der);
        assert_eq!(loaded.key_der, ck.key_der);

        // force=true 重新生成（新密钥/序列号导致 DER 不同）。
        let regen = ensure_cert(&cert, &key, &opts, true).unwrap();
        assert_ne!(regen.cert_der, ck.cert_der);
        assert_ne!(regen.key_der, ck.key_der);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&key).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-https-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
