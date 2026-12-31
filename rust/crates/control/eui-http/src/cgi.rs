//! `cgi` feature：CGI 传输层（对齐 `dispatcher.http_handle` + `HttpResponse.output_cgi`）。
//!
//! 每次请求一个进程：从环境变量读请求、stdin 读请求体，CGI 格式写 stdout。
//! 飞牛 fnOS 默认部署形态即 CGI 应用。请求处理统一委托给 `Dispatcher`。

use std::io::{Read, Write};

use crate::auth::Env;
use crate::dispatcher::{Dispatcher, CORS_HEADERS};
use crate::download::{content_disposition, mime_for};
use crate::http_wire::status_reason;
use crate::response::{Body, Response};

pub struct CgiHandler {
    dispatcher: Dispatcher,
}

impl CgiHandler {
    pub fn new(dispatcher: Dispatcher) -> Self {
        Self { dispatcher }
    }

    pub fn dispatcher(&self) -> &Dispatcher {
        &self.dispatcher
    }

    /// 纯处理：CGI 风格环境变量 + 请求体 → 响应（可单测）。
    pub fn handle(&self, env: &Env, body: &[u8]) -> Response {
        self.dispatcher.handle(env, body)
    }

    /// 从进程环境变量 + stdin 读取请求，CGI 格式写 stdout。
    pub fn run_from_env(&self) -> std::io::Result<()> {
        let env: Env = std::env::vars().collect();
        let body = read_stdin_body(&env);
        let response = self.handle(&env, &body);
        let stdout = std::io::stdout();
        let mut lock = stdout.lock();
        write_cgi(&response, &mut lock)
    }
}

fn env_get(env: &Env, key: &str) -> String {
    env.get(key).cloned().unwrap_or_default()
}

fn read_stdin_body(env: &Env) -> Vec<u8> {
    let len: usize = env_get(env, "CONTENT_LENGTH").parse().unwrap_or(0);
    if len == 0 {
        return Vec::new();
    }
    let mut buf = vec![0u8; len];
    let mut stdin = std::io::stdin();
    let n = stdin.read(&mut buf).unwrap_or(0);
    buf.truncate(n);
    buf
}

fn has_header(headers: &[(String, String)], name: &str) -> bool {
    headers.iter().any(|(k, _)| k.eq_ignore_ascii_case(name))
}

/// 构造终态响应头（对齐 `fill_headers`）：CORS + 文件/JSON 头 + 显式响应头。
pub fn finalize_headers(response: &Response) -> Vec<(String, String)> {
    let mut headers: Vec<(String, String)> = Vec::new();
    for (k, v) in CORS_HEADERS {
        if !response
            .headers
            .keys()
            .any(|existing| existing.eq_ignore_ascii_case(k))
        {
            headers.push((k.to_string(), v.to_string()));
        }
    }
    match &response.body {
        Body::Empty => {}
        Body::Json(_) => {
            if !response
                .headers
                .keys()
                .any(|k| k.eq_ignore_ascii_case("Content-Type"))
            {
                headers.push((
                    "Content-Type".to_string(),
                    "application/json; charset=utf-8".to_string(),
                ));
            }
        }
        Body::File(file) => {
            let resource = file.path.to_string_lossy().to_string();
            let mime = file
                .mime_type
                .clone()
                .unwrap_or_else(|| mime_for(&resource).to_string());
            headers.push(("Content-Type".to_string(), mime));
            if let Some(name) = &file.download_name {
                headers.push(("Content-Disposition".to_string(), content_disposition(name)));
            }
            let size = std::fs::metadata(&file.path).map(|m| m.len()).unwrap_or(0);
            headers.push(("Content-Length".to_string(), size.to_string()));
            if let Some(cc) = &file.cache_control {
                headers.push(("Cache-Control".to_string(), cc.clone()));
            }
        }
        Body::Bytes(bytes) => {
            let mime = bytes
                .mime_type
                .clone()
                .unwrap_or_else(|| mime_for("").to_string());
            headers.push(("Content-Type".to_string(), mime));
            if let Some(name) = &bytes.download_name {
                headers.push(("Content-Disposition".to_string(), content_disposition(name)));
            }
            headers.push(("Content-Length".to_string(), bytes.data.len().to_string()));
            if let Some(cc) = &bytes.cache_control {
                headers.push(("Cache-Control".to_string(), cc.clone()));
            }
        }
    }
    for (k, v) in &response.headers {
        // 避免与上面已生成的头重复（如自定义 Content-Type / Cache-Control）。
        if has_header(&headers, k) {
            if let Some(slot) = headers
                .iter_mut()
                .find(|(existing, _)| existing.eq_ignore_ascii_case(k))
            {
                slot.1 = v.clone();
            }
        } else {
            headers.push((k.clone(), v.clone()));
        }
    }
    headers
}

/// CGI 格式输出（对齐 `HttpResponse.output_cgi`）：
/// `Status: {code}\r\n` + 头 + 空行 + 正文（文件按 64KB 分块流式写出）。
pub fn write_cgi(response: &Response, out: &mut dyn Write) -> std::io::Result<()> {
    let headers = finalize_headers(response);
    write!(
        out,
        "Status: {} {}\r\n",
        response.status,
        status_reason(response.status)
    )?;
    for (k, v) in &headers {
        write!(out, "{k}: {v}\r\n")?;
    }
    write!(out, "\r\n")?;
    match &response.body {
        Body::Empty => {}
        Body::Json(value) => {
            out.write_all(&serde_json::to_vec(value).unwrap_or_default())?;
        }
        Body::File(file) => {
            if let Ok(mut f) = std::fs::File::open(&file.path) {
                let mut buf = [0u8; 65536];
                loop {
                    let n = f.read(&mut buf)?;
                    if n == 0 {
                        break;
                    }
                    if out.write_all(&buf[..n]).is_err() {
                        break;
                    }
                    let _ = out.flush();
                }
            }
        }
        Body::Bytes(bytes) => {
            out.write_all(bytes.data.as_ref())?;
        }
    }
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatcher::NullHandler;
    use std::path::PathBuf;
    use std::sync::Arc;

    fn env(entries: &[(&str, &str)]) -> Env {
        entries
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("eui-cgi-{}-{tag}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn handler(dir: PathBuf, base: &str) -> CgiHandler {
        let dispatcher = Dispatcher::new(dir, base, Arc::new(NullHandler));
        CgiHandler::new(dispatcher)
    }

    #[test]
    fn options_preflight() {
        let dir = temp_dir("options");
        let h = handler(dir.clone(), "/cgi/x/index.cgi");
        let env = env(&[("REQUEST_METHOD", "OPTIONS")]);
        let resp = h.handle(&env, b"");
        assert_eq!(resp.status, 200);
        assert!(matches!(resp.body, Body::Json(_)));

        // CGI 输出含 Status 行与 CORS 头。
        let mut out = Vec::new();
        write_cgi(&resp, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("Status: 200 OK\r\n"));
        assert!(text.contains("Access-Control-Allow-Methods"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn base_mismatch_redirect() {
        let dir = temp_dir("redirect");
        let h = handler(dir.clone(), "/cgi/x/index.cgi");
        let env = env(&[("REQUEST_METHOD", "GET"), ("REQUEST_URI", "/other")]);
        let resp = h.handle(&env, b"");
        assert_eq!(resp.status, 302);
        assert_eq!(resp.headers.get("Location").unwrap(), "/cgi/x/index.cgi");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn static_file_with_headers() {
        let dir = temp_dir("static");
        std::fs::write(dir.join("index.html"), "<html>hi</html>").unwrap();

        let base = "/cgi/x/index.cgi";
        let h = handler(dir.clone(), base);
        let env = env(&[
            ("REQUEST_METHOD", "GET"),
            ("REQUEST_URI", &format!("{base}/")),
        ]);
        let resp = h.handle(&env, b"");
        assert_eq!(resp.status, 200);
        match &resp.body {
            Body::File(f) => assert_eq!(f.cache_control.as_deref(), Some("no-cache")),
            _ => panic!("expected file body"),
        }

        let mut out = Vec::new();
        write_cgi(&resp, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("Content-Type: text/html; charset=utf-8"));
        assert!(text.contains("Cache-Control: no-cache"));
        assert!(text.contains("Content-Length: 15"));
        assert!(text.ends_with("<html>hi</html>"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn bytes_body_headers_and_payload() {
        let resp = Response::bytes(
            b"hello bytes".to_vec(),
            "text/plain; charset=utf-8",
            Some("no-cache".to_string()),
        );
        let mut out = Vec::new();
        write_cgi(&resp, &mut out).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.starts_with("Status: 200 OK\r\n"));
        assert!(text.contains("Content-Type: text/plain; charset=utf-8"));
        assert!(text.contains("Content-Length: 11"));
        assert!(text.contains("Cache-Control: no-cache"));
        assert!(text.ends_with("hello bytes"));
    }

    #[test]
    fn api_placeholder() {
        let dir = temp_dir("api");
        let base = "/cgi/x/index.cgi";
        let h = handler(dir.clone(), base);
        let env = env(&[
            ("REQUEST_METHOD", "GET"),
            ("REQUEST_URI", &format!("{base}/api/monitor/list")),
        ]);
        let resp = h.handle(&env, b"");
        assert_eq!(resp.status, 200);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
