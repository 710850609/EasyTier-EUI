//! 传输无关的轻量 HTTP/1.1 wire 层（TCP / TLS / Unix socket 共用）。
//!
//! `Dispatcher` 仍然只吃统一 `Request`；本模块负责从任意 `Read + Write` 流读取请求、
//! 写出响应（含 64KB 文件流式），保证三种 transport 与 CGI 语义一致。

use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
use std::net::IpAddr;

use crate::dispatcher::Dispatcher;
use crate::download::{content_disposition, mime_for};
use crate::request::{Method, Request};
use crate::response::{Body, Response};

pub const MAX_HEADER_BYTES: usize = 64 * 1024;
pub const MAX_BODY_BYTES: usize = 64 * 1024 * 1024;
const STREAM_CHUNK: usize = 64 * 1024;

/// 解析出的 HTTP 请求（尚未绑定 Dispatcher 的 base_uri）。
#[derive(Debug, Clone)]
pub struct WireRequest {
    pub method: Method,
    pub path: String,
    pub query: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub version: String,
}

impl WireRequest {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    pub fn is_keep_alive(&self) -> bool {
        let conn = self.header("connection").unwrap_or("").to_ascii_lowercase();
        if conn.split(',').any(|t| t.trim() == "close") {
            return false;
        }
        if conn.split(',').any(|t| t.trim() == "keep-alive") {
            return true;
        }
        self.version.eq_ignore_ascii_case("HTTP/1.1")
    }

    pub fn into_request(self, peer_addr: Option<IpAddr>) -> Request {
        Request {
            method: self.method,
            path: self.path,
            query: self.query,
            headers: self.headers,
            body: self.body,
            peer_addr,
            base_uri: String::new(),
        }
    }

    pub fn path_with_query(&self) -> String {
        if self.query.is_empty() {
            self.path.clone()
        } else {
            format!("{}?{}", self.path, self.query)
        }
    }
}

fn parse_method(s: &str) -> Method {
    match s {
        "GET" => Method::Get,
        "POST" => Method::Post,
        "PUT" => Method::Put,
        "DELETE" => Method::Delete,
        "OPTIONS" => Method::Options,
        other => Method::Other(other.to_string()),
    }
}

/// 从 `reader` 读取一个 HTTP/1.x 请求；对端在请求前正常 EOF 返回 `Ok(None)`。
pub fn read_request<R: BufRead>(reader: &mut R) -> io::Result<Option<WireRequest>> {
    let mut line = String::new();
    loop {
        line.clear();
        let n = read_line_limited(reader, &mut line, 8192)?;
        if n == 0 {
            return Ok(None);
        }
        if !line.trim().is_empty() {
            break;
        }
    }
    let request_line = line.trim_end_matches(['\r', '\n']);
    let mut parts = request_line.split_whitespace();
    let method = parts
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing method"))?
        .to_string();
    let target = parts
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing target"))?
        .to_string();
    let version = parts.next().unwrap_or("HTTP/1.1").to_string();

    let mut headers = HashMap::new();
    let mut header_bytes = request_line.len();
    loop {
        line.clear();
        let n = read_line_limited(reader, &mut line, 8192)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "eof inside headers",
            ));
        }
        header_bytes += n;
        if header_bytes > MAX_HEADER_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "headers too large",
            ));
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim().to_ascii_lowercase();
            let value = v.trim().to_string();
            headers
                .entry(key)
                .and_modify(|old: &mut String| {
                    old.push_str(", ");
                    old.push_str(&value);
                })
                .or_insert(value);
        }
    }

    let mut body = Vec::new();
    let chunked = headers
        .get("transfer-encoding")
        .map(|v| v.to_ascii_lowercase().contains("chunked"))
        .unwrap_or(false);
    if chunked {
        body = read_chunked_body(reader)?;
    } else if let Some(len) = headers
        .get("content-length")
        .and_then(|v| v.trim().parse::<usize>().ok())
    {
        if len > MAX_BODY_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "request body too large",
            ));
        }
        body.resize(len, 0);
        reader.read_exact(&mut body)?;
    }

    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), q.to_string()),
        None => (target.clone(), String::new()),
    };
    Ok(Some(WireRequest {
        method: parse_method(&method),
        path,
        query,
        headers,
        body,
        version,
    }))
}

fn read_line_limited<R: BufRead>(
    reader: &mut R,
    out: &mut String,
    max: usize,
) -> io::Result<usize> {
    let mut total = 0usize;
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok(total);
        }
        let (take, done) = match buf.iter().position(|b| *b == b'\n') {
            Some(pos) => (pos + 1, true),
            None => (buf.len(), false),
        };
        if total + take > max {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
        }
        let chunk = &buf[..take];
        out.push_str(&String::from_utf8_lossy(chunk));
        total += take;
        reader.consume(take);
        if done {
            return Ok(total);
        }
        if out.len() > max {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
        }
    }
}

fn read_chunked_body<R: BufRead>(reader: &mut R) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    loop {
        let mut size_line = String::new();
        let n = read_line_limited(reader, &mut size_line, 1024)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "truncated chunk",
            ));
        }
        let size_str = size_line
            .trim_end_matches(['\r', '\n'])
            .split(';')
            .next()
            .unwrap_or("")
            .trim();
        let size = usize::from_str_radix(size_str, 16)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk size"))?;
        if size == 0 {
            // 消费 trailer 直到空行。
            loop {
                let mut trailer = String::new();
                let n = read_line_limited(reader, &mut trailer, 8192)?;
                if n == 0 || trailer.trim().is_empty() {
                    break;
                }
            }
            break;
        }
        if out.len() + size > MAX_BODY_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "chunked body too large",
            ));
        }
        let start = out.len();
        out.resize(start + size, 0);
        reader.read_exact(&mut out[start..])?;
        let mut crlf = [0u8; 2];
        reader.read_exact(&mut crlf)?;
    }
    Ok(out)
}

pub fn status_reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        301 => "Moved Permanently",
        302 => "Found",
        304 => "Not Modified",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        413 => "Payload Too Large",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        _ => "",
    }
}

fn has_header(headers: &[(String, String)], name: &str) -> bool {
    headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
}

fn set_header(headers: &mut Vec<(String, String)>, name: &str, value: impl Into<String>) {
    let value = value.into();
    if let Some(slot) = headers
        .iter_mut()
        .find(|(k, _)| k.eq_ignore_ascii_case(name))
    {
        slot.1 = value;
    } else {
        headers.push((name.to_string(), value));
    }
}

enum OutBody {
    Empty,
    Bytes(Vec<u8>),
    File(std::fs::File),
}

/// 写出统一 `Response`（状态行 + 头 + 正文；文件按 64KB 分块流式写出）。
pub fn write_response<W: Write>(
    writer: &mut W,
    response: &Response,
    keep_alive: bool,
) -> io::Result<()> {
    let mut headers: Vec<(String, String)> = response
        .headers
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();

    // 提前打开文件并确定 headers / 长度（文件缺失按 404 处理）。
    let out_body = match &response.body {
        Body::Empty => {
            if !has_header(&headers, "Content-Length") {
                set_header(&mut headers, "Content-Length", "0");
            }
            OutBody::Empty
        }
        Body::Json(value) => {
            if !has_header(&headers, "Content-Type") {
                set_header(
                    &mut headers,
                    "Content-Type",
                    "application/json; charset=utf-8",
                );
            }
            let bytes = serde_json::to_vec(value).unwrap_or_default();
            set_header(&mut headers, "Content-Length", bytes.len().to_string());
            OutBody::Bytes(bytes)
        }
        Body::File(file) => {
            let resource = file.path.to_string_lossy().to_string();
            let mime = file
                .mime_type
                .clone()
                .unwrap_or_else(|| mime_for(&resource).to_string());
            let f = match std::fs::File::open(&file.path) {
                Ok(f) => f,
                Err(e) => {
                    tracing::warn!("Send file error: {} - {e}", file.path.display());
                    return write_simple(writer, 404, &[], &[]);
                }
            };
            let len = f.metadata().map(|m| m.len()).unwrap_or(0);
            set_header(&mut headers, "Content-Type", mime);
            if let Some(name) = &file.download_name {
                set_header(
                    &mut headers,
                    "Content-Disposition",
                    content_disposition(name),
                );
            }
            if let Some(cc) = &file.cache_control {
                set_header(&mut headers, "Cache-Control", cc.clone());
            }
            set_header(&mut headers, "Content-Length", len.to_string());
            OutBody::File(f)
        }
        Body::Bytes(bytes) => {
            if !has_header(&headers, "Content-Type") {
                let mime = bytes
                    .mime_type
                    .clone()
                    .unwrap_or_else(|| mime_for("").to_string());
                set_header(&mut headers, "Content-Type", mime);
            }
            if let Some(name) = &bytes.download_name {
                set_header(
                    &mut headers,
                    "Content-Disposition",
                    content_disposition(name),
                );
            }
            if let Some(cc) = &bytes.cache_control {
                set_header(&mut headers, "Cache-Control", cc.clone());
            }
            set_header(&mut headers, "Content-Length", bytes.data.len().to_string());
            OutBody::Bytes(bytes.data.as_ref().to_vec())
        }
    };

    if !keep_alive {
        set_header(&mut headers, "Connection", "close");
    }

    let status = response.status;
    let reason = status_reason(status);
    write!(writer, "HTTP/1.1 {status} {reason}\r\n")?;
    for (k, v) in &headers {
        write!(writer, "{k}: {v}\r\n")?;
    }
    write!(writer, "\r\n")?;

    match out_body {
        OutBody::Empty => {}
        OutBody::Bytes(bytes) => writer.write_all(&bytes)?,
        OutBody::File(mut f) => {
            let mut buf = vec![0u8; STREAM_CHUNK];
            loop {
                let n = f.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                writer.write_all(&buf[..n])?;
            }
        }
    }
    writer.flush()
}

/// 写出简单错误响应（用于解析失败/文件缺失等）。
fn write_simple<W: Write + ?Sized>(
    writer: &mut W,
    status: u16,
    headers: &[(&str, &str)],
    body: &[u8],
) -> io::Result<()> {
    write!(
        writer,
        "HTTP/1.1 {status} {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        status_reason(status),
        body.len()
    )?;
    for (k, v) in headers {
        write!(writer, "{k}: {v}\r\n")?;
    }
    write!(writer, "\r\n")?;
    writer.write_all(body)?;
    writer.flush()
}

/// 在任意双向流上服务 HTTP/1.1 请求循环（支持 keep-alive）。
///
/// `tls == true` 表示连接已由 rustls 包装；`https_enabled == true` 且 `tls == false`
/// 时按 Python `http_server.py` 行为对明文请求返回 301 到 `https://{Host}{path}`。
pub fn serve_http_stream<S: Read + Write>(
    dispatcher: &Dispatcher,
    stream: &mut S,
    peer_addr: Option<IpAddr>,
    tls: bool,
    https_enabled: bool,
) {
    let mut reader = io::BufReader::new(stream);
    loop {
        let wire = match read_request(&mut reader) {
            Ok(Some(req)) => req,
            Ok(None) => break,
            Err(e) => {
                let body = format!("400 Bad Request: {e}");
                let _ = write_simple(reader.get_mut(), 400, &[], body.as_bytes());
                break;
            }
        };

        if https_enabled && !tls {
            let host = wire
                .header("host")
                .filter(|h| !h.is_empty())
                .unwrap_or("127.0.0.1")
                .to_string();
            let location = format!("https://{host}{}", wire.path_with_query());
            let _ = write_simple(reader.get_mut(), 301, &[("Location", &location)], &[]);
            break;
        }

        let keep_alive = wire.is_keep_alive();
        let req = wire.into_request(peer_addr);
        let response = dispatcher.handle_request(&req);
        // 文件缺失时按 404 返回（与原 tiny_http 实现一致）。
        let response = if let Body::File(file) = &response.body {
            if !file.path.exists() {
                Response::empty(404)
            } else {
                response
            }
        } else {
            response
        };
        if write_response(reader.get_mut(), &response, keep_alive).is_err() {
            break;
        }
        if !keep_alive {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatcher::NullHandler;
    use std::io::Cursor;
    use std::sync::Arc;

    struct MockStream {
        input: Vec<u8>,
        pos: usize,
        output: Vec<u8>,
    }

    impl Read for MockStream {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let remain = &self.input[self.pos..];
            let n = remain.len().min(buf.len());
            buf[..n].copy_from_slice(&remain[..n]);
            self.pos += n;
            Ok(n)
        }
    }

    impl Write for MockStream {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.output.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn parses_get_post_and_chunked() {
        let raw = b"GET /api/x/y?a=1 HTTP/1.1\r\nHost: example\r\nCookie: eui_token=t\r\n\r\n";
        let mut cur = Cursor::new(raw.to_vec());
        let req = read_request(&mut cur).unwrap().unwrap();
        assert_eq!(req.method, Method::Get);
        assert_eq!(req.path, "/api/x/y");
        assert_eq!(req.query, "a=1");
        assert_eq!(req.header("host"), Some("example"));
        assert!(req.is_keep_alive());

        let raw =
            b"POST /api/x/y HTTP/1.1\r\nContent-Length: 7\r\nConnection: close\r\n\r\n{\"a\":1}";
        let mut cur = Cursor::new(raw.to_vec());
        let req = read_request(&mut cur).unwrap().unwrap();
        assert_eq!(req.body, b"{\"a\":1}");
        assert!(!req.is_keep_alive());

        let raw = b"POST /p HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n4\r\nWiki\r\n5\r\npedia\r\n0\r\n\r\n";
        let mut cur = Cursor::new(raw.to_vec());
        let req = read_request(&mut cur).unwrap().unwrap();
        assert_eq!(req.body, b"Wikipedia");

        let mut cur = Cursor::new(Vec::new());
        assert!(read_request(&mut cur).unwrap().is_none());
    }

    #[test]
    fn serves_wire_requests_json_static_and_redirect() {
        let dir = std::env::temp_dir().join(format!(
            "eui-wire-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "<html>wire</html>").unwrap();
        let dispatcher = Dispatcher::new(dir.clone(), "/", Arc::new(NullHandler));

        let mut stream = MockStream {
            input: b"GET /index.html HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n".to_vec(),
            pos: 0,
            output: Vec::new(),
        };
        serve_http_stream(
            &dispatcher,
            &mut stream,
            Some("127.0.0.1".parse().unwrap()),
            false,
            false,
        );
        let out = String::from_utf8_lossy(&stream.output);
        assert!(out.starts_with("HTTP/1.1 200 OK"));
        assert!(out.contains("Content-Type: text/html; charset=utf-8"));
        assert!(out.contains("Content-Length: 17"));
        assert!(out.ends_with("<html>wire</html>"));

        // API JSON
        let mut stream = MockStream {
            input: b"GET /api/monitor/list HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n"
                .to_vec(),
            pos: 0,
            output: Vec::new(),
        };
        serve_http_stream(&dispatcher, &mut stream, None, false, false);
        let out = String::from_utf8_lossy(&stream.output);
        assert!(out.starts_with("HTTP/1.1 200 OK"));
        assert!(out.contains("application/json; charset=utf-8"));
        assert!(out.contains("{\"code\":0,\"data\":null}"));

        // https_enabled + 明文 → 301
        let mut stream = MockStream {
            input: b"GET /api/x?y=1 HTTP/1.1\r\nHost: demo:5666\r\nConnection: close\r\n\r\n"
                .to_vec(),
            pos: 0,
            output: Vec::new(),
        };
        serve_http_stream(&dispatcher, &mut stream, None, false, true);
        let out = String::from_utf8_lossy(&stream.output);
        assert!(out.starts_with("HTTP/1.1 301 Moved Permanently"));
        assert!(out.contains("Location: https://demo:5666/api/x?y=1"));

        // 非法请求行 → 400 且不 panic
        let mut stream = MockStream {
            input: b"BADLINE\r\n\r\n".to_vec(),
            pos: 0,
            output: Vec::new(),
        };
        serve_http_stream(&dispatcher, &mut stream, None, false, false);
        assert!(String::from_utf8_lossy(&stream.output).starts_with("HTTP/1.1 400 Bad Request"));

        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-wire-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    #[test]
    fn writes_bytes_body_headers_and_payload() {
        let response = Response::bytes(
            b"wire-bytes".to_vec(),
            "application/octet-stream",
            Some("public, max-age=31536000, immutable".to_string()),
        );
        let mut out = Vec::new();
        write_response(&mut out, &response, true).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(text.contains("Content-Type: application/octet-stream\r\n"));
        assert!(text.contains("Content-Length: 10\r\n"));
        assert!(text.contains("Cache-Control: public, max-age=31536000, immutable\r\n"));
        assert!(text.ends_with("wire-bytes"));
    }

    #[cfg(feature = "embed-frontend")]
    #[test]
    fn serves_embedded_bytes_over_wire() {
        if !crate::static_files::embedded_available() {
            eprintln!("skip: frontend/dist 未构建，内嵌表为空");
            return;
        }
        let dispatcher = Dispatcher::with_frontend(
            crate::static_files::FrontendSource::Embedded,
            "/",
            Arc::new(NullHandler),
        );
        let mut stream = MockStream {
            input: b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n".to_vec(),
            pos: 0,
            output: Vec::new(),
        };
        serve_http_stream(&dispatcher, &mut stream, None, false, false);
        let out = String::from_utf8_lossy(&stream.output);
        assert!(out.starts_with("HTTP/1.1 200 OK"));
        assert!(out.contains("Content-Type: text/html; charset=utf-8"));
        assert!(out.contains("Cache-Control: no-cache"));
        assert!(out.contains("Content-Length: "));
        assert!(out.contains("<div id=\"app\""));
    }
}
