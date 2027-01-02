//! Android HTTP 服务生命周期管理：固定端口启动、同端口停止并重建（用于
//! `settings.restart_web` 切换 HTTP/HTTPS）。
//!
//! 与 JNI/全局状态解耦，`build` 闭包负责按当前配置构造 `HttpServer` 并返回
//! `(server, https_enabled)`；便于桌面单测验证同端口重启行为。

use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use eui_http::{HttpServer, ServerShutdown};

/// Android 沿用 Python `EUI_RUN_PORT` 固定端口。
pub const ANDROID_HTTP_PORT: u16 = 15666;

const RESTART_ATTEMPTS: u32 = 30;
const RESTART_RETRY_DELAY: Duration = Duration::from_millis(50);

#[derive(Debug, Clone)]
pub struct HttpRuntimeConfig {
    pub frontend_dir: String,
    pub base_uri: String,
    pub host: String,
    pub port: u16,
    /// 首次启动时固定端口被占用则回退随机端口；`restart` 仍保持当前端口。
    pub fallback_to_random_port: bool,
}

pub struct ManagedHttp {
    config: HttpRuntimeConfig,
    https_enabled: bool,
    server: Option<HttpServer>,
    shutdown: Option<ServerShutdown>,
}

impl ManagedHttp {
    pub fn start<F>(config: HttpRuntimeConfig, mut build: F) -> io::Result<Self>
    where
        F: FnMut() -> io::Result<(HttpServer, bool)>,
    {
        let (server, https_enabled) = build()?;
        let current = server.clone();
        let (addr, shutdown) = server.start_managed_with_fallback(
            &config.host,
            config.port,
            config.fallback_to_random_port,
        )?;
        let mut config = config;
        config.port = addr.port();
        Ok(Self {
            config,
            https_enabled,
            server: Some(current),
            shutdown: Some(shutdown),
        })
    }

    /// 停止旧监听器并按新配置重建同一 host/port（端口释放前的瞬时竞争做短重试）。
    ///
    /// 新配置构建失败时旧监听保持不变；若新配置绑定失败则回滚旧监听并返回错误，
    /// 避免重启失败后 Web 服务彻底不可用。
    pub fn restart<F>(&mut self, build: F) -> io::Result<()>
    where
        F: FnMut() -> io::Result<(HttpServer, bool)>,
    {
        self.restart_impl(
            build,
            |server, host, port| server.start_managed(host, port),
            RESTART_ATTEMPTS,
            RESTART_RETRY_DELAY,
        )
    }

    fn restart_impl<F, B>(
        &mut self,
        mut build: F,
        mut bind: B,
        attempts: u32,
        retry_delay: Duration,
    ) -> io::Result<()>
    where
        F: FnMut() -> io::Result<(HttpServer, bool)>,
        B: FnMut(HttpServer, &str, u16) -> io::Result<(SocketAddr, ServerShutdown)>,
    {
        let attempts = attempts.max(1);
        // 先构建新配置：构建失败不应打断现有监听。
        let (new_server, new_https) = build()?;
        let old_server = self.server.clone();
        let old_https = self.https_enabled;
        let host = self.config.host.clone();
        let port = self.config.port;
        self.stop_listener();

        let mut last_err: Option<io::Error> = None;
        for attempt in 0..attempts {
            match bind(new_server.clone(), &host, port) {
                Ok((addr, shutdown)) => {
                    self.config.port = addr.port();
                    self.https_enabled = new_https;
                    self.server = Some(new_server);
                    self.shutdown = Some(shutdown);
                    return Ok(());
                }
                Err(e) => {
                    last_err = Some(e);
                    if attempt + 1 < attempts {
                        std::thread::sleep(retry_delay);
                    }
                }
            }
        }
        let new_err = last_err
            .unwrap_or_else(|| io::Error::new(io::ErrorKind::AddrInUse, "restart bind failed"));

        // 新配置绑定失败：回滚到此前可用的监听配置。
        if let Some(old_server) = old_server {
            let mut restore_err: Option<io::Error> = None;
            for attempt in 0..attempts {
                match bind(old_server.clone(), &host, port) {
                    Ok((addr, shutdown)) => {
                        self.config.port = addr.port();
                        self.https_enabled = old_https;
                        self.server = Some(old_server);
                        self.shutdown = Some(shutdown);
                        return Err(io::Error::new(
                            new_err.kind(),
                            format!(
                                "restart bind failed: {new_err}; rolled back to previous listener"
                            ),
                        ));
                    }
                    Err(e) => {
                        restore_err = Some(e);
                        if attempt + 1 < attempts {
                            std::thread::sleep(retry_delay);
                        }
                    }
                }
            }
            self.server = None;
            self.https_enabled = false;
            let restore_err = restore_err
                .map(|e| e.to_string())
                .unwrap_or_else(|| "rollback bind failed".to_string());
            return Err(io::Error::new(
                new_err.kind(),
                format!("restart bind failed: {new_err}; rollback failed: {restore_err}"),
            ));
        }

        self.server = None;
        self.https_enabled = false;
        Err(new_err)
    }

    pub fn stop(&mut self) {
        self.stop_listener();
        self.server = None;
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
        self.shutdown.is_some() && self.https_enabled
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
    use std::net::{TcpListener, TcpStream};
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
    fn start_falls_back_to_random_port_when_fixed_port_in_use() {
        let dir = temp_dir("fallback");
        std::fs::write(dir.join("index.html"), "<html>fallback</html>").unwrap();
        let blocker = TcpListener::bind("127.0.0.1:0").unwrap();
        let occupied = blocker.local_addr().unwrap().port();
        let frontend = dir.to_string_lossy().into_owned();
        let build = {
            let frontend = frontend.clone();
            move || -> io::Result<(HttpServer, bool)> {
                Ok((
                    HttpServer::new(Dispatcher::new(
                        frontend.clone(),
                        "/",
                        Arc::new(NullHandler),
                    )),
                    false,
                ))
            }
        };
        let config = HttpRuntimeConfig {
            frontend_dir: frontend,
            base_uri: "/".to_string(),
            host: "127.0.0.1".to_string(),
            port: occupied,
            fallback_to_random_port: true,
        };
        let mut runtime = ManagedHttp::start(config, build.clone()).unwrap();
        let port = runtime.port();
        assert_ne!(port, occupied);
        let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
        let resp = http_get(addr, "/index.html");
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
        assert!(resp.contains("<html>fallback</html>"));

        // 回退后的实际端口在 restart 时保持不变。
        runtime.restart(build).unwrap();
        assert_eq!(runtime.port(), port);

        drop(blocker);
        runtime.stop();
        cleanup(&dir);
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
            fallback_to_random_port: false,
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
        // 并行测试或系统回收端口存在短暂竞态，短暂重试以区分“未释放”与“瞬时占用”。
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let rebound = loop {
            match TcpListener::bind(addr) {
                Ok(listener) => break Ok(listener),
                Err(err)
                    if err.kind() == io::ErrorKind::AddrInUse
                        && std::time::Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(err) => break Err(err),
            }
        };
        assert!(
            rebound.is_ok(),
            "stop 后端口应可重新绑定: {:?}",
            rebound.err()
        );
        cleanup(&dir);
    }

    #[test]
    fn restart_build_failure_keeps_previous_listener() {
        let dir = temp_dir("build-fail");
        std::fs::write(dir.join("index.html"), "<html>keep</html>").unwrap();
        let dispatcher = Dispatcher::new(
            dir.to_string_lossy().into_owned(),
            "/",
            Arc::new(NullHandler),
        );
        let config = HttpRuntimeConfig {
            frontend_dir: dir.to_string_lossy().into_owned(),
            base_uri: "/".to_string(),
            host: "127.0.0.1".to_string(),
            port: 0,
            fallback_to_random_port: false,
        };
        let mut runtime = ManagedHttp::start(config, move || {
            Ok((HttpServer::new(dispatcher.clone()), false))
        })
        .unwrap();
        let port = runtime.port();
        let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();
        let before = http_get(addr, "/index.html");
        assert!(before.starts_with("HTTP/1.1 200 OK"), "{before}");

        let err = runtime
            .restart(|| Err(io::Error::other("build failed")))
            .unwrap_err();
        assert!(err.to_string().contains("build failed"), "{err}");
        assert_eq!(runtime.port(), port);
        assert!(!runtime.https_enabled());
        let after = http_get(addr, "/index.html");
        assert!(after.starts_with("HTTP/1.1 200 OK"), "{after}");
        assert!(after.contains("<html>keep</html>"));

        cleanup(&dir);
    }

    #[test]
    fn restart_bind_failure_rolls_back_previous_listener() {
        let dir = temp_dir("bind-fail");
        std::fs::write(dir.join("index.html"), "<html>rollback</html>").unwrap();
        let frontend = dir.to_string_lossy().into_owned();
        let config = HttpRuntimeConfig {
            frontend_dir: frontend.clone(),
            base_uri: "/".to_string(),
            host: "127.0.0.1".to_string(),
            port: 0,
            fallback_to_random_port: false,
        };
        let mut runtime = ManagedHttp::start(config, move || {
            Ok((
                HttpServer::new(Dispatcher::new(
                    frontend.clone(),
                    "/",
                    Arc::new(NullHandler),
                )),
                false,
            ))
        })
        .unwrap();
        let port = runtime.port();
        let addr: SocketAddr = format!("127.0.0.1:{port}").parse().unwrap();

        // 新配置绑定持续失败 → 应回滚旧监听，端口仍可服务。
        let mut calls = 0usize;
        let err = runtime
            .restart_impl(
                || {
                    Ok((
                        HttpServer::new(Dispatcher::new(
                            dir.to_string_lossy().into_owned(),
                            "/",
                            Arc::new(NullHandler),
                        )),
                        true,
                    ))
                },
                |server, host, bind_port| {
                    calls += 1;
                    if calls <= 2 {
                        Err(io::Error::new(
                            io::ErrorKind::AddrInUse,
                            "simulated bind failure",
                        ))
                    } else {
                        server.start_managed(host, bind_port)
                    }
                },
                2,
                Duration::ZERO,
            )
            .unwrap_err();
        assert!(err.to_string().contains("rolled back"), "{err}");
        assert_eq!(calls, 3, "新配置重试 2 次失败后回滚旧监听");
        assert_eq!(runtime.port(), port);
        assert!(!runtime.https_enabled());
        let resp = http_get(addr, "/index.html");
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
        assert!(resp.contains("<html>rollback</html>"));

        runtime.stop();
        cleanup(&dir);
    }
}
