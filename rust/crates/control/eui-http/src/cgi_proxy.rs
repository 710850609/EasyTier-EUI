//! `cgi-proxy` feature：把 uhttpd CGI 请求转发到常驻 Unix Socket 网关。
//!
//! 与 `cgi` 不同，本模块不启动新的业务进程，只做轻量协议转换：
//! CGI 环境变量 + stdin → HTTP/1.1 over UDS → CGI 响应写 stdout。
//! 用于 OpenWrt 的 `/cgi-bin/easytier-eui` 同源内嵌入口。

use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;

#[cfg(test)]
use crate::http_wire::write_response;
use crate::response::{Body, Response};

const DEFAULT_SOCKET: &str = "/var/run/easytier-eui.sock";
const MAX_RESPONSE_BYTES: usize = 64 * 1024 * 1024;

pub fn default_socket_path() -> &'static str {
    DEFAULT_SOCKET
}

fn env_get(env: &std::collections::HashMap<String, String>, key: &str) -> String {
    env.get(key).cloned().unwrap_or_default()
}

/// 从 CGI 环境变量构造转发到 UDS 的 HTTP 请求路径（含 query）。
///
/// uhttpd 会提供原始 `REQUEST_URI`；优先使用它可完整保留尾斜杠，避免
/// `/cgi-bin/easytier-eui/` 因 `PATH_INFO` 为空被还原成无尾斜杠路径而触发
/// Dispatcher 302 自重定向循环。
pub fn proxy_request_target(env: &std::collections::HashMap<String, String>) -> String {
    let request_uri = env_get(env, "REQUEST_URI");
    if request_uri.starts_with('/') {
        return request_uri;
    }
    let script = env_get(env, "SCRIPT_NAME");
    let info = env_get(env, "PATH_INFO");
    let query = env_get(env, "QUERY_STRING");
    let mut path = format!("{script}{info}");
    if path.is_empty() {
        path = "/cgi-bin/easytier-eui".to_string();
    }
    if !path.starts_with('/') {
        path.insert(0, '/');
    }
    if query.is_empty() {
        path
    } else {
        format!("{path}?{query}")
    }
}

/// 将 CGI 环境变量 + stdin 转换为 HTTP/1.1 请求并写到 `writer`。
pub fn write_proxy_request<W: Write>(
    env: &std::collections::HashMap<String, String>,
    body: &[u8],
    writer: &mut W,
) -> io::Result<()> {
    let method = {
        let m = env_get(env, "REQUEST_METHOD");
        if m.is_empty() {
            "GET".to_string()
        } else {
            m.to_uppercase()
        }
    };
    let target = proxy_request_target(env);
    let host = env_get(env, "HTTP_HOST");
    let host = if host.is_empty() {
        "localhost".to_string()
    } else {
        host
    };
    write!(writer, "{method} {target} HTTP/1.1\r\nHost: {host}\r\n")?;

    // 逐项透传 HTTP_*；跳过 hop-by-hop 与 CGI 内部变量。
    let mut keys: Vec<&String> = env.keys().collect();
    keys.sort();
    for key in keys {
        let Some(name) = key.strip_prefix("HTTP_") else {
            continue;
        };
        let header = name.replace('_', "-").to_ascii_lowercase();
        if header.eq_ignore_ascii_case("HOST")
            || header.eq_ignore_ascii_case("CONNECTION")
            || header.eq_ignore_ascii_case("KEEP-ALIVE")
            || header.eq_ignore_ascii_case("TRANSFER-ENCODING")
            || header.eq_ignore_ascii_case("UPGRADE")
            || header.eq_ignore_ascii_case("PROXY-CONNECTION")
            || header.eq_ignore_ascii_case("PROXY-AUTHENTICATE")
        {
            continue;
        }
        let value = env_get(env, key);
        if !value.is_empty()
            && !value.contains('\r')
            && !value.contains('\n')
            && !header.contains(' ')
        {
            write!(writer, "{header}: {value}\r\n")?;
        }
    }

    let content_type = env_get(env, "CONTENT_TYPE");
    if !content_type.is_empty() {
        write!(writer, "Content-Type: {content_type}\r\n")?;
    }
    let remote = env_get(env, "REMOTE_ADDR");
    if !remote.is_empty() && !remote.contains('\r') && !remote.contains('\n') {
        write!(writer, "x-real-ip: {remote}\r\n")?;
    }
    if env_get(env, "HTTPS").eq_ignore_ascii_case("on") {
        write!(writer, "x-forwarded-proto: https\r\n")?;
    }
    write!(
        writer,
        "Content-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    writer.write_all(body)?;
    writer.flush()
}

type ProxyResponseHead = (u16, Vec<(String, String)>, bool, Option<usize>);

/// 解析 UDS 返回的 HTTP/1.1 响应头与状态，body 由调用方流式转发。
fn read_proxy_response_head<R: BufRead>(reader: &mut R) -> io::Result<ProxyResponseHead> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "empty proxy response",
        ));
    }
    let mut parts = line.trim_end_matches(['\r', '\n']).split_whitespace();
    let _version = parts.next().unwrap_or("HTTP/1.1");
    let status: u16 = parts
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad proxy status"))?;

    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "eof in proxy headers",
            ));
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_string();
            let value = v.trim().to_string();
            if let Some(slot) = headers
                .iter_mut()
                .find(|(ek, _)| ek.eq_ignore_ascii_case(&key))
            {
                slot.1 = value;
            } else {
                headers.push((key, value));
            }
        }
    }

    let chunked = headers.iter().any(|(k, v)| {
        k.eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked")
    });
    let len = headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, v)| v.trim().parse::<usize>().ok());
    Ok((status, headers, chunked, len))
}

/// 解析 UDS 返回的 HTTP/1.1 响应并转换为统一 `Response`（测试用，会缓冲 body）。
pub fn read_proxy_response<R: BufRead>(reader: &mut R) -> io::Result<Response> {
    let (status, headers, chunked, len) = read_proxy_response_head(reader)?;
    let mut data = Vec::new();
    if chunked {
        loop {
            let mut line = String::new();
            if reader.read_line(&mut line)? == 0 {
                break;
            }
            let size_str = line
                .trim_end_matches(['\r', '\n'])
                .split(';')
                .next()
                .unwrap_or("")
                .trim();
            let size = usize::from_str_radix(size_str, 16)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk size"))?;
            if size == 0 {
                break;
            }
            if data.len() + size > MAX_RESPONSE_BYTES {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "proxy response too large",
                ));
            }
            let start = data.len();
            data.resize(start + size, 0);
            reader.read_exact(&mut data[start..])?;
            let mut crlf = [0u8; 2];
            reader.read_exact(&mut crlf)?;
        }
    } else if let Some(len) = len {
        if len > MAX_RESPONSE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "proxy response too large",
            ));
        }
        data.resize(len, 0);
        reader.read_exact(&mut data)?;
    }

    let mut resp = Response::empty(status);
    for (k, v) in headers {
        if k.eq_ignore_ascii_case("content-length")
            || k.eq_ignore_ascii_case("transfer-encoding")
            || k.eq_ignore_ascii_case("connection")
        {
            continue;
        }
        resp.headers.insert(k, v);
    }
    if !data.is_empty() {
        resp.body = Body::Bytes(crate::response::BytesBody {
            data: data.into(),
            download_name: None,
            mime_type: None,
            cache_control: None,
        });
    }
    Ok(resp)
}

/// 从 CGI 环境变量 + stdin 执行代理，CGI 格式写 stdout。
pub fn run_proxy_from_env(socket_path: &Path) -> io::Result<()> {
    let env: std::collections::HashMap<String, String> = std::env::vars().collect();
    let body = {
        let len = env_get(&env, "CONTENT_LENGTH")
            .parse::<usize>()
            .unwrap_or(0);
        let mut buf = Vec::new();
        if len > 0 {
            buf.resize(len, 0);
            let mut stdin = io::stdin();
            let n = stdin.read(&mut buf)?;
            buf.truncate(n);
        }
        buf
    };
    let mut stream = UnixStream::connect(socket_path)?;
    stream.set_read_timeout(Some(std::time::Duration::from_secs(60)))?;
    stream.set_write_timeout(Some(std::time::Duration::from_secs(30)))?;
    write_proxy_request(&env, &body, &mut stream)?;
    let mut reader = BufReader::new(stream);
    let (status, headers, chunked, len) = read_proxy_response_head(&mut reader)?;
    let stdout = io::stdout();
    let mut lock = stdout.lock();
    let cgi_headers = crate::cgi::finalize_headers(&crate::response::Response {
        status,
        headers: headers.into_iter().collect(),
        body: Body::Empty,
    });
    write!(
        lock,
        "Status: {} {}\r\n",
        status,
        crate::http_wire::status_reason(status)
    )?;
    for (k, v) in cgi_headers {
        if k.eq_ignore_ascii_case("content-length")
            || k.eq_ignore_ascii_case("transfer-encoding")
            || k.eq_ignore_ascii_case("connection")
        {
            continue;
        }
        write!(lock, "{k}: {v}\r\n")?;
    }
    write!(lock, "\r\n")?;
    if chunked {
        let mut line = String::new();
        loop {
            line.clear();
            if reader.read_line(&mut line)? == 0 {
                break;
            }
            let size_str = line
                .trim_end_matches(['\r', '\n'])
                .split(';')
                .next()
                .unwrap_or("")
                .trim();
            let size = usize::from_str_radix(size_str, 16)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk size"))?;
            if size == 0 {
                break;
            }
            let mut buf = vec![0u8; 65536];
            let mut left = size;
            while left > 0 {
                let n = left.min(buf.len());
                reader.read_exact(&mut buf[..n])?;
                lock.write_all(&buf[..n])?;
                left -= n;
            }
            let mut crlf = [0u8; 2];
            reader.read_exact(&mut crlf)?;
        }
    } else if let Some(len) = len {
        let mut buf = vec![0u8; 65536];
        let mut left = len;
        while left > 0 {
            let n = left.min(buf.len());
            reader.read_exact(&mut buf[..n])?;
            lock.write_all(&buf[..n])?;
            left -= n;
        }
    }
    lock.flush()
}

/// 供直接用 HTTP/1.1 流测试的辅助：把统一 `Response` 写成 HTTP 响应再解析回来。
#[cfg(test)]
fn response_to_wire(response: &Response) -> Vec<u8> {
    let mut out = Vec::new();
    write_response(&mut out, response, false).unwrap();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env(entries: &[(&str, &str)]) -> std::collections::HashMap<String, String> {
        entries
            .iter()
            .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
            .collect()
    }

    #[test]
    fn target_prefers_request_uri_and_preserves_trailing_slash() {
        let e = env(&[
            ("REQUEST_URI", "/cgi-bin/easytier-eui/"),
            ("SCRIPT_NAME", "/cgi-bin/easytier-eui"),
            ("PATH_INFO", ""),
            ("QUERY_STRING", ""),
        ]);
        assert_eq!(proxy_request_target(&e), "/cgi-bin/easytier-eui/");
    }

    #[test]
    fn target_from_script_and_path_info() {
        let e = env(&[
            ("SCRIPT_NAME", "/cgi-bin/easytier-eui"),
            ("PATH_INFO", "/api/settings/sys_info"),
            ("QUERY_STRING", "keys=build_version"),
        ]);
        assert_eq!(
            proxy_request_target(&e),
            "/cgi-bin/easytier-eui/api/settings/sys_info?keys=build_version"
        );
    }

    #[test]
    fn request_headers_and_remote_addr() {
        let e = env(&[
            ("REQUEST_METHOD", "POST"),
            ("SCRIPT_NAME", "/cgi-bin/easytier-eui"),
            ("PATH_INFO", "/api/auth/login"),
            ("QUERY_STRING", ""),
            ("HTTP_HOST", "192.168.1.1"),
            ("HTTP_COOKIE", "eui_token=abc"),
            ("REMOTE_ADDR", "192.168.1.20"),
            ("CONTENT_TYPE", "application/json"),
            ("CONTENT_LENGTH", "2"),
        ]);
        let mut buf = Vec::new();
        write_proxy_request(&e, b"{}", &mut buf).unwrap();
        let text = String::from_utf8(buf).unwrap();
        assert!(text.starts_with("POST /cgi-bin/easytier-eui/api/auth/login HTTP/1.1\r\n"));
        assert!(text.contains("cookie: eui_token=abc\r\n"));
        assert!(text.contains("x-real-ip: 192.168.1.20\r\n"));
        assert!(text.contains("Content-Type: application/json\r\n"));
        assert!(text.contains("Content-Length: 2\r\n"));
    }

    #[test]
    fn parse_roundtrip_response() {
        let mut resp = Response::empty(302);
        resp.headers
            .insert("Location".to_string(), "/cgi-bin/easytier-eui/".to_string());
        resp.headers
            .insert("Set-Cookie".to_string(), "eui_token=t; Path=/".to_string());
        resp.body = Body::Bytes(crate::response::BytesBody {
            data: b"hi".as_slice().into(),
            download_name: None,
            mime_type: Some("text/plain".to_string()),
            cache_control: None,
        });
        let wire = response_to_wire(&resp);
        let mut reader = BufReader::new(wire.as_slice());
        let parsed = read_proxy_response(&mut reader).unwrap();
        assert_eq!(parsed.status, 302);
        assert_eq!(
            parsed.headers.get("Location").map(String::as_str),
            Some("/cgi-bin/easytier-eui/")
        );
        match parsed.body {
            Body::Bytes(b) => assert_eq!(b.data.as_ref(), b"hi"),
            _ => panic!("expected bytes body"),
        }
    }
}
