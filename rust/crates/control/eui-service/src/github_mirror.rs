//! GitHub 代理加速地址探测（对齐 `backend/utils/github_util.py::get_proxy_urls/check_proxy_url`）。
//! 返回真实检测字段：`delay`（秒）、`throughput`、`status`、`desc`、`supports_range`、`supports_api`、`file_size`。

use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eui_config::Layout;
use serde_json::{json, Value};

const PROXY_CACHE_TTL_MS: u64 = 1000 * 60 * 60;
const PROXY_CHECK_TIMEOUT_SECS: u64 = 3;
const THROUGHPUT_TIMEOUT_SECS: u64 = 6;
const DNS_TIMEOUT: Duration = Duration::from_secs(4);
const DNS_TXT_DOMAIN: &str = "github-proxy.v6.army";
const MAX_PROXY_CHECK_WORKERS: usize = 8;
const THROUGHPUT_TEST_BYTES: usize = 64 * 1024;
const SUFFICIENT_PROXY_COUNT: usize = 3;
const DEFAULT_TEST_FILE_URL: &str = "https://github.com/710850609/EasyTier-EUI/releases/download/0.9.020604/EasyTier-EUI-fnos-x86_64-0.9.020604.fpk";
const DEFAULT_TEST_API_URL: &str =
    "https://api.github.com/repos/710850609/EasyTier-EUI/releases/latest";
const FALLBACK_PROXY_URLS: [&str; 3] = [
    "https://ghfast.top",
    "https://gh-proxy.com",
    "https://gh.llkk.cc",
];

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn get_proxy_urls(layout: &Layout, refresh: bool) -> Vec<Value> {
    let cache_file = layout.data_dir().join("github_proxy.json");
    let now = now_ms();
    if !refresh {
        if let Ok(text) = std::fs::read_to_string(&cache_file) {
            if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&text) {
                let create = obj.get("create_time").and_then(|v| v.as_u64()).unwrap_or(0);
                if let Some(arr) = obj.get("sources").and_then(|v| v.as_array()) {
                    if !arr.is_empty() && now.saturating_sub(create) < PROXY_CACHE_TTL_MS {
                        tracing::info!("使用缓存代理列表: {arr:?}");
                        return arr.clone();
                    }
                }
            }
        }
    }

    let mut urls = query_dns_txt(DNS_TXT_DOMAIN, DNS_TIMEOUT);
    urls.retain(|u| u.starts_with("http://") || u.starts_with("https://"));
    if urls.is_empty() {
        tracing::warn!("DNS TXT 查询返回空，使用默认加速地址");
        urls = FALLBACK_PROXY_URLS.iter().map(|s| s.to_string()).collect();
    }
    tracing::info!("获取到GitHub 加速地址: {urls:?}");
    urls.push(String::new()); // 直连候选

    let ok = detect_proxy_urls(
        &urls,
        DEFAULT_TEST_FILE_URL,
        DEFAULT_TEST_API_URL,
        Duration::from_secs(PROXY_CHECK_TIMEOUT_SECS),
        Duration::from_secs(THROUGHPUT_TIMEOUT_SECS),
    );
    tracing::debug!("GitHub加速地址检测结果: {ok:?}");

    if !ok.is_empty() {
        let cache = json!({ "sources": ok, "create_time": now });
        if let Ok(bytes) = serde_json::to_vec_pretty(&cache) {
            let _ = eui_config::atomic::write_atomic(&cache_file, &bytes);
        }
    }
    ok
}

pub(crate) fn detect_proxy_urls(
    urls: &[String],
    test_file_url: &str,
    test_api_url: &str,
    head_timeout: Duration,
    throughput_timeout: Duration,
) -> Vec<Value> {
    if urls.is_empty() {
        return Vec::new();
    }
    let candidates: Arc<Vec<Arc<str>>> =
        Arc::new(urls.iter().map(|u| Arc::from(u.as_str())).collect());
    let next = Arc::new(AtomicUsize::new(0));
    let ok_count = Arc::new(AtomicUsize::new(0));
    let (tx, rx) = mpsc::channel::<Value>();

    let workers = candidates.len().clamp(1, MAX_PROXY_CHECK_WORKERS);
    for _ in 0..workers {
        let candidates = Arc::clone(&candidates);
        let next = Arc::clone(&next);
        let ok_count = Arc::clone(&ok_count);
        let tx = tx.clone();
        let file_url = test_file_url.to_string();
        let api_url = test_api_url.to_string();
        std::thread::spawn(move || loop {
            if ok_count.load(Ordering::SeqCst) >= SUFFICIENT_PROXY_COUNT {
                break;
            }
            let idx = next.fetch_add(1, Ordering::SeqCst);
            if idx >= candidates.len() {
                break;
            }
            let result = probe_one(
                &candidates[idx],
                &file_url,
                &api_url,
                head_timeout,
                throughput_timeout,
            );
            if result.get("status").and_then(|v| v.as_str()) == Some("ok") {
                ok_count.fetch_add(1, Ordering::SeqCst);
            }
            if tx.send(result).is_err() {
                break;
            }
        });
    }
    drop(tx);

    let mut collected = Vec::new();
    let mut ok_seen = 0usize;
    while let Ok(item) = rx.recv_timeout(throughput_timeout + Duration::from_secs(4)) {
        if item.get("status").and_then(|v| v.as_str()) == Some("ok") {
            ok_seen += 1;
        }
        collected.push(item);
        if ok_seen >= SUFFICIENT_PROXY_COUNT {
            break;
        }
    }
    drop(rx);

    collected.sort_by(|a, b| {
        let a_ok = a.get("status").and_then(|v| v.as_str()) == Some("ok");
        let b_ok = b.get("status").and_then(|v| v.as_str()) == Some("ok");
        if a_ok != b_ok {
            return if a_ok {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            };
        }
        let at = a.get("throughput").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let bt = b.get("throughput").and_then(|v| v.as_f64()).unwrap_or(0.0);
        if (bt - at).abs() > f64::EPSILON {
            return bt.partial_cmp(&at).unwrap_or(std::cmp::Ordering::Equal);
        }
        let ad = a.get("delay").and_then(|v| v.as_f64()).unwrap_or(-1.0);
        let bd = b.get("delay").and_then(|v| v.as_f64()).unwrap_or(-1.0);
        let ak = if ad > 0.0 { ad } else { f64::INFINITY };
        let bk = if bd > 0.0 { bd } else { f64::INFINITY };
        ak.partial_cmp(&bk).unwrap_or(std::cmp::Ordering::Equal)
    });

    collected
        .into_iter()
        .filter(|v| v.get("status").and_then(|s| s.as_str()) == Some("ok"))
        .collect()
}

fn join_url(proxy: &str, target: &str) -> String {
    if proxy.is_empty() {
        target.to_string()
    } else {
        format!(
            "{}/{}",
            proxy.trim_end_matches('/'),
            target.trim_start_matches('/')
        )
    }
}

fn probe_one(
    proxy: &str,
    test_file_target: &str,
    test_api_target: &str,
    head_timeout: Duration,
    throughput_timeout: Duration,
) -> Value {
    let mut result = json!({
        "url": proxy,
        "delay": -1,
        "throughput": 0,
        "status": "",
        "desc": "",
        "supports_range": false,
        "supports_api": false,
        "file_size": 0,
    });
    crate::download::ensure_crypto_provider();
    let agent = ureq::Agent::config_builder()
        .timeout_connect(Some(head_timeout))
        .timeout_per_read(Some(head_timeout))
        .timeout_per_write(Some(head_timeout))
        .timeout_global(Some(head_timeout))
        .build()
        .new_agent();
    let file_url = join_url(proxy, test_file_target);
    let api_url = join_url(proxy, test_api_target);

    let start = Instant::now();
    let head_res = agent.head(&file_url).header("Range", "bytes=0-0").call();
    let resp = match head_res {
        Ok(r) => r,
        Err(e) => {
            fill_error(&mut result, &e);
            return result;
        }
    };
    let status_code = resp.status().as_u16();
    if status_code >= 400 {
        if let Some(obj) = result.as_object_mut() {
            obj.insert("status".into(), json!(format!("http_{status_code}")));
            obj.insert("desc".into(), json!(format!("不可用(HTTP {status_code})")));
        }
        return result;
    }

    let elapsed = start.elapsed().as_secs_f64();
    let delay = (elapsed * 100.0).round() / 100.0;
    let supports_range = status_code == 206;
    let file_size: u64 = if supports_range {
        resp.headers()
            .get("Content-Range")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.rsplit_once('/'))
            .and_then(|(_, s)| s.trim().parse::<u64>().ok())
            .unwrap_or(0)
    } else {
        resp.headers()
            .get("Content-Length")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok())
            .unwrap_or(0)
    };
    if let Some(obj) = result.as_object_mut() {
        obj.insert("delay".into(), json!(delay));
        obj.insert("status".into(), json!("ok"));
        obj.insert("supports_range".into(), json!(supports_range));
        obj.insert("file_size".into(), json!(file_size));
    }

    // 吞吐量测试：最多下载 64KB（对齐 Python Range bytes=0-65535）。
    let tp_start = Instant::now();
    if let Ok(dl) = agent
        .get(&file_url)
        .header("Range", &format!("bytes=0-{}", THROUGHPUT_TEST_BYTES - 1))
        .config()
        .timeout_global(Some(throughput_timeout))
        .build()
        .call()
    {
        if dl.status().as_u16() == 200 || dl.status().as_u16() == 206 {
            let mut reader = dl
                .into_body()
                .into_reader()
                .take(THROUGHPUT_TEST_BYTES as u64);
            let mut total: u64 = 0;
            let mut buf = [0u8; 8192];
            loop {
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => total += n as u64,
                    Err(_) => break,
                }
            }
            let secs = tp_start.elapsed().as_secs_f64();
            if secs > 0.0 && total > 0 {
                let throughput = (total as f64 / secs).round();
                if let Some(obj) = result.as_object_mut() {
                    obj.insert("throughput".into(), json!(throughput));
                }
            }
        }
    }

    let api_agent = ureq::Agent::config_builder()
        .timeout_connect(Some(head_timeout))
        .timeout_per_read(Some(head_timeout))
        .timeout_per_write(Some(head_timeout))
        .timeout_global(Some(head_timeout))
        .build()
        .new_agent();
    let supports_api = api_agent
        .head(&api_url)
        .call()
        .map(|r| r.status().as_u16() == 200)
        .unwrap_or(false);
    if let Some(obj) = result.as_object_mut() {
        obj.insert("supports_api".into(), json!(supports_api));
    }

    result
}

fn fill_error(result: &mut Value, err: &ureq::Error) {
    let (status, desc) = match err {
        ureq::Error::StatusCode(code) => (format!("http_{code}"), format!("不可用(HTTP {code})")),
        other => {
            let text = other.to_string();
            let lower = text.to_lowercase();
            if lower.contains("timeout") || lower.contains("timed out") || lower.contains("超时")
            {
                ("timeout".to_string(), "超时".to_string())
            } else {
                (text, "不可用".to_string())
            }
        }
    };
    if let Some(obj) = result.as_object_mut() {
        obj.insert("status".into(), json!(status));
        obj.insert("desc".into(), json!(desc));
    }
}

// ── DNS TXT 查询（纯 UDP，无外部命令依赖）─────────────────────────────

fn query_dns_txt(domain: &str, timeout: Duration) -> Vec<String> {
    let mut packet = Vec::with_capacity(128);
    let id: u16 = rand::random();
    packet.extend_from_slice(&id.to_be_bytes());
    packet.extend_from_slice(&0x0100u16.to_be_bytes()); // RD
    packet.extend_from_slice(&1u16.to_be_bytes()); // qdcount
    packet.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    for label in domain.trim_end_matches('.').split('.') {
        if label.is_empty() || label.len() > 63 {
            return Vec::new();
        }
        packet.push(label.len() as u8);
        packet.extend_from_slice(label.as_bytes());
    }
    packet.push(0);
    packet.extend_from_slice(&16u16.to_be_bytes()); // TXT
    packet.extend_from_slice(&1u16.to_be_bytes()); // IN

    let mut out = Vec::new();
    for ns in nameservers() {
        let bind_addr = if ns.is_ipv4() { "0.0.0.0:0" } else { "[::]:0" };
        let Ok(sock) = UdpSocket::bind(bind_addr) else {
            continue;
        };
        let _ = sock.set_read_timeout(Some(timeout));
        let _ = sock.set_write_timeout(Some(timeout));
        if sock.send_to(&packet, SocketAddr::new(ns, 53)).is_err() {
            continue;
        }
        let mut buf = [0u8; 4096];
        let Ok((n, _)) = sock.recv_from(&mut buf) else {
            continue;
        };
        if n < 12 || u16::from_be_bytes([buf[0], buf[1]]) != id {
            continue;
        }
        parse_txt_response(&buf[..n], &mut out);
        if !out.is_empty() {
            break;
        }
    }
    out
}

fn nameservers() -> Vec<IpAddr> {
    let mut ns: Vec<IpAddr> = Vec::new();
    if let Ok(text) = std::fs::read_to_string("/etc/resolv.conf") {
        for line in text.lines() {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("nameserver") {
                if let Ok(ip) = rest.trim().parse::<IpAddr>() {
                    if !ns.contains(&ip) {
                        ns.push(ip);
                    }
                }
            }
        }
    }
    #[cfg(target_os = "android")]
    for key in ["net.dns1", "net.dns2", "net.dns3", "net.dns4"] {
        if let Ok(out) = std::process::Command::new("getprop").arg(key).output() {
            if let Ok(ip) = String::from_utf8_lossy(&out.stdout)
                .trim()
                .parse::<IpAddr>()
            {
                if !ns.contains(&ip) {
                    ns.push(ip);
                }
            }
        }
    }
    for ip in [
        IpAddr::V4(Ipv4Addr::new(223, 5, 5, 5)),
        IpAddr::V4(Ipv4Addr::new(119, 29, 29, 29)),
        IpAddr::V4(Ipv4Addr::new(114, 114, 114, 114)),
        IpAddr::V4(Ipv4Addr::new(8, 8, 8, 8)),
    ] {
        if !ns.contains(&ip) {
            ns.push(ip);
        }
    }
    ns
}

fn skip_dns_name(buf: &[u8], mut pos: usize) -> Option<usize> {
    loop {
        let b = *buf.get(pos)?;
        if b == 0 {
            return Some(pos + 1);
        }
        if b & 0xc0 == 0xc0 {
            buf.get(pos + 1)?;
            return Some(pos + 2);
        }
        pos += 1 + b as usize;
    }
}

fn parse_txt_response(buf: &[u8], out: &mut Vec<String>) {
    let qdcount = u16::from_be_bytes([buf[4], buf[5]]) as usize;
    let ancount = u16::from_be_bytes([buf[6], buf[7]]) as usize;
    let mut pos = 12usize;
    for _ in 0..qdcount {
        if let Some(next) = skip_dns_name(buf, pos) {
            pos = next.saturating_add(4);
        } else {
            return;
        }
    }
    for _ in 0..ancount {
        let Some(next) = skip_dns_name(buf, pos) else {
            return;
        };
        pos = next;
        if pos + 10 > buf.len() {
            return;
        }
        let rtype = u16::from_be_bytes([buf[pos], buf[pos + 1]]);
        let rdlen = u16::from_be_bytes([buf[pos + 8], buf[pos + 9]]) as usize;
        pos += 10;
        if pos + rdlen > buf.len() {
            return;
        }
        if rtype == 16 {
            let mut s = String::new();
            let mut i = pos;
            while i < pos + rdlen {
                let len = buf[i] as usize;
                i += 1;
                if i + len > pos + rdlen {
                    break;
                }
                s.push_str(&String::from_utf8_lossy(&buf[i..i + len]));
                i += len;
            }
            if !s.is_empty() && !out.contains(&s) {
                out.push(s);
            }
        }
        pos += rdlen;
    }
}

/// 供上层计算流量通知（同构导出字符串/数字解析）。
pub fn value_f64(v: &Value) -> f64 {
    v.as_f64()
        .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
        .unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::net::TcpListener;
    use std::sync::atomic::{AtomicBool, Ordering};

    fn start_local_http() -> (String, Arc<AtomicBool>, std::thread::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        listener.set_nonblocking(true).unwrap();
        let addr = listener.local_addr().unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        let handle = std::thread::spawn(move || {
            while !flag.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_nonblocking(false);
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                        let mut head = Vec::new();
                        let mut buf = [0u8; 512];
                        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
                            let Ok(n) = stream.read(&mut buf) else {
                                break;
                            };
                            if n == 0 {
                                break;
                            }
                            head.extend_from_slice(&buf[..n]);
                            if head.len() > 8192 {
                                break;
                            }
                        }
                        let first = String::from_utf8_lossy(&head)
                            .lines()
                            .next()
                            .unwrap_or("")
                            .to_string();
                        let method = first.split_whitespace().next().unwrap_or("GET");
                        let path = first.split_whitespace().nth(1).unwrap_or("/");
                        let is_api = path.contains("api");
                        let status = if is_api {
                            "200 OK"
                        } else {
                            "206 Partial Content"
                        };
                        let mut resp = format!(
                            "HTTP/1.1 {status}\r\nContent-Range: bytes 0-0/100000\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            if is_api || method == "HEAD" { 0 } else { 65536 }
                        )
                        .into_bytes();
                        if !is_api && method != "HEAD" {
                            resp.extend_from_slice(&vec![b'x'; 65536]);
                        }
                        let _ = stream.write_all(&resp);
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        (format!("http://{addr}"), stop, handle)
    }

    #[test]
    fn probe_returns_real_delay_throughput_and_flags() {
        let (base, stop, handle) = start_local_http();
        let candidates = vec![base.clone()];
        let out = detect_proxy_urls(
            &candidates,
            &format!("{base}/file"),
            &format!("{base}/api"),
            Duration::from_secs(2),
            Duration::from_secs(3),
        );
        stop.store(true, Ordering::SeqCst);
        handle.join().unwrap();

        assert_eq!(out.len(), 1, "mirror probe failed: {out:?}");
        let item = &out[0];
        assert_eq!(item["status"], "ok");
        assert!(item["delay"].as_f64().unwrap_or(-1.0) >= 0.0);
        assert!(item["throughput"].as_f64().unwrap_or(0.0) > 0.0);
        assert_eq!(item["supports_api"], true);
        assert_eq!(item["supports_range"], true);
        assert_eq!(item["file_size"], 100000);
    }
}
