//! Android HTTP 服务生命周期管理：固定端口启动、同端口停止并重建（用于
//! `settings.restart_web` 切换 HTTP/HTTPS）。
//!
//! 与 JNI/全局状态解耦，`build` 闭包负责按当前配置构造 `HttpServer` 并返回
//! `(server, https_enabled)`；便于桌面单测验证同端口重启行为。

use std::io;
use std::time::Duration;

use eui_http::{HttpServer, ServerShutdown};

/// Android 沿用 Python `EUI_RUN_PORT` 固定端口。
pub const ANDROID_HTTP_PORT: u16 = 15666;

#[derive(Debug, Clone)]
pub struct HttpRuntimeConfig {
    pub frontend_dir: String,
    pub base_uri: String,
    pub host: String,
    pub port: u16,
}

pub struct ManagedHttp {
    config: HttpRuntimeConfig,
    https_enabled: bool,
    shutdown: Option<ServerShutdown>,
}

impl ManagedHttp {
    pub fn start<F>(config: HttpRuntimeConfig, mut build: F) -> io::Result<Self>
    where
        F: FnMut() -> io::Result<(HttpServer, bool)>,
    {
        let (server, https_enabled) = build()?;
        let (addr, shutdown) = server.start_managed(&config.host, config.port)?;
        let mut config = config;
        config.port = addr.port();
        Ok(Self {
            config,
            https_enabled,
            shutdown: Some(shutdown),
        })
    }

    /// 停止旧监听器并重建同一 host/port（端口释放前的瞬时竞争做短重试）。
    pub fn restart<F>(&mut self, mut build: F) -> io::Result<()>
    where
        F: FnMut() -> io::Result<(HttpServer, bool)>,
    {
        self.stop_listener();
        let mut last_err: Option<io::Error> = None;
        for attempt in 0..30 {
            let (server, https_enabled) = build()?;
            match server.start_managed(&self.config.host, self.config.port) {
                Ok((addr, shutdown)) => {
                    self.config.port = addr.port();
                    self.https_enabled = https_enabled;
                    self.shutdown = Some(shutdown);
                    return Ok(());
                }
                Err(e) => {
                    last_err = Some(e);
                    if attempt < 29 {
                        std::thread::sleep(Duration::from_millis(100));
                    }
                }
            }
        }
        Err(last_err
            .unwrap_or_else(|| io::Error::new(io::ErrorKind::AddrInUse, "restart bind failed")))
    }

    pub fn stop(&mut self) {
        self.stop_listener();
        self.https_enabled = false;
    }

    fn stop_listener(&mut self) {
        if let Some(shutdown) = self.shutdown.take() {
            shutdown.stop();
        }
    }

    pub fn config(&self) -> &HttpRuntimeConfig {
        &self.config
    }

    pub fn port(&self) -> u16 {
        self.config.port
    }

    pub fn https_enabled(&self) -> bool {
        self.https_enabled
    }
}

impl Drop for ManagedHttp {
    fn drop(&mut self) {
        self.stop_listener();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eui_http::dispatcher::{Dispatcher, NullHandler};
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "eui-android-http-test-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &Path) {
        let parent_ok = dir.parent() == Some(std::env::temp_dir().as_path());
        let name_ok = dir
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with("eui-android-http-test-"))
            .unwrap_or(false);
        if parent_ok && name_ok {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    fn http_get(addr: SocketAddr, path: &str) -> String {
        let mut stream = TcpStream::connect(addr).unwrap();
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).unwrap();
        String::from_utf8_lossy(&buf).into_owned()
    }

    #[test]
    fn restart_keeps_port_and_switches_https() {
        let dir = temp_dir("restart");
        std::fs::write(dir.join("index.html"), "<html>android</html>").unwrap();
        let cert_path = dir.join("https/server.crt");
        let key_path = dir.join("https/server.key");
        let _ = eui_http::https_cert::ensure_cert(&cert_path, &key_path, &Default::default(), true)
            .unwrap();

        let frontend = dir.to_string_lossy().into_owned();
        let https = Arc::new(AtomicBool::new(false));
        let build = {
            let frontend = frontend.clone();
            let https = Arc::clone(&https);
            let cert_path = cert_path.clone();
            let key_path = key_path.clone();
            move || -> io::Result<(HttpServer, bool)> {
                let dispatcher = Dispatcher::new(frontend.clone(), "/", Arc::new(NullHandler));
                if https.load(Ordering::SeqCst) {
                    let server = HttpServer::with_cert_files(dispatcher, &cert_path, &key_path)?;
                    Ok((server, true))
                } else {
                    Ok((HttpServer::new(dispatcher), false))
                }
            }
        };
        let config = HttpRuntimeConfig {
            frontend_dir: frontend,
            base_uri: "/".to_string(),
            host: "127.0.0.1".to_string(),
            port: 0,
        };
        let mut runtime = ManagedHttp::start(config, build.clone()).unwrap();
        let port = runtime.port();
        assert!(port > 0);
        assert!(!runtime.https_enabled());
        let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
        let resp = http_get(addr, "/index.html");
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
        assert!(resp.contains("<html>android</html>"));

        // 开启 HTTPS 后重启：同端口变成 TLS 协议嗅探服务，明文请求返回 301。
        https.store(true, Ordering::SeqCst);
        runtime.restart(build.clone()).unwrap();
        assert_eq!(runtime.port(), port);
        assert!(runtime.https_enabled());
        let resp = http_get(addr, "/index.html");
        assert!(resp.starts_with("HTTP/1.1 301 Moved Permanently"), "{resp}");
        assert!(
            resp.contains("Location: https://127.0.0.1/index.html"),
            "{resp}"
        );

        // 关闭 HTTPS 后再次重启：同端口恢复纯 HTTP。
        https.store(false, Ordering::SeqCst);
        runtime.restart(build).unwrap();
        assert_eq!(runtime.port(), port);
        assert!(!runtime.https_enabled());
        let resp = http_get(addr, "/index.html");
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");

        runtime.stop();
        let rebound = TcpListener::bind(addr);
        assert!(
            rebound.is_ok(),
            "stop 后端口应可重新绑定: {:?}",
            rebound.err()
        );
        cleanup(&dir);
    }
}
