//! `server` feature：TCP HTTP/HTTPS（同端口协议嗅探）与 Unix Socket 服务。
//!
//! 请求通过 `http_wire` 解析为统一 `Request` 交给 `Dispatcher`（与 CGI 共用路由/鉴权/静态/下载语义）。
//! HTTPS 使用 rustls 包装 accept 后的连接：首字节 `0x16`（TLS ClientHello）走 TLS，
//! 明文请求在启用 HTTPS 时由 wire 层返回 301 到同地址 `https://`。

use std::io;
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::dispatcher::Dispatcher;
use crate::http_wire::serve_http_stream;
use crate::https_cert::{self, CertKey};

#[allow(deprecated)] // 固定使用 ring provider，与工作区其它 TLS 依赖一致
fn ring_provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

#[derive(Clone)]
pub struct HttpServer {
    dispatcher: Arc<Dispatcher>,
    https_enabled: bool,
    tls: Option<Arc<rustls::ServerConfig>>,
}

/// 受管监听句柄：`stop()`/Drop 时通知 accept 循环退出并回收监听 socket（用于同端口重启）。
pub struct ServerShutdown {
    shutdown: Arc<std::sync::atomic::AtomicBool>,
    handle: Option<std::thread::JoinHandle<()>>,
    detached: bool,
}

impl ServerShutdown {
    pub fn stop(self) {
        // Drop 中完成 stop。
    }

    /// 脱离管理（旧 `start()` 兼容：后台线程随进程存活）。
    pub fn detach(mut self) {
        self.detached = true;
        self.handle.take();
    }
}

impl Drop for ServerShutdown {
    fn drop(&mut self) {
        if self.detached {
            return;
        }
        self.shutdown
            .store(true, std::sync::atomic::Ordering::SeqCst);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

impl HttpServer {
    pub fn new(dispatcher: Dispatcher) -> Self {
        Self {
            dispatcher: Arc::new(dispatcher),
            https_enabled: false,
            tls: None,
        }
    }

    /// 携带 PEM 证书/私钥构建 HTTPS 服务；构建失败返回 `io::Error`。
    pub fn with_tls(dispatcher: Dispatcher, cert_pem: &str, key_pem: &str) -> io::Result<Self> {
        let cert_der = https_cert::parse_pem_label(cert_pem, "CERTIFICATE").ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "missing CERTIFICATE PEM")
        })?;
        let key_der = https_cert::parse_pem_label(key_pem, "PRIVATE KEY").ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "missing PRIVATE KEY PEM")
        })?;
        Self::with_tls_der(dispatcher, cert_der, key_der)
    }

    /// 从磁盘 PEM 证书/私钥文件构建 HTTPS 服务。
    pub fn with_cert_files(
        dispatcher: Dispatcher,
        cert_path: &Path,
        key_path: &Path,
    ) -> io::Result<Self> {
        let CertKey {
            cert_der, key_der, ..
        } = https_cert::load_cert_key(cert_path, key_path)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e))?;
        Self::with_tls_der(dispatcher, cert_der, key_der)
    }

    pub fn with_tls_der(
        dispatcher: Dispatcher,
        cert_der: Vec<u8>,
        key_der: Vec<u8>,
    ) -> io::Result<Self> {
        let config = rustls::ServerConfig::builder_with_provider(ring_provider())
            .with_safe_default_protocol_versions()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?
            .with_no_client_auth()
            .with_single_cert(
                vec![rustls::pki_types::CertificateDer::from(cert_der)],
                rustls::pki_types::PrivateKeyDer::Pkcs8(
                    rustls::pki_types::PrivatePkcs8KeyDer::from(key_der),
                ),
            )
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidInput, e.to_string()))?;
        Ok(Self {
            dispatcher: Arc::new(dispatcher),
            https_enabled: true,
            tls: Some(Arc::new(config)),
        })
    }

    pub fn dispatcher(&self) -> &Dispatcher {
        &self.dispatcher
    }

    pub fn https_enabled(&self) -> bool {
        self.https_enabled
    }

    /// 启动可停止的服务（后台线程），返回实际监听地址与停止句柄。port 0 表示随机端口。
    pub fn start_managed(self, host: &str, port: u16) -> io::Result<(SocketAddr, ServerShutdown)> {
        let listener = TcpListener::bind((host, port))?;
        let addr = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        tracing::info!("HTTP 服务开始监听 {addr} (https={})", self.https_enabled);
        let server = Arc::new(self);
        let shutdown = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = Arc::clone(&shutdown);
        let handle = std::thread::Builder::new()
            .name("eui-http-tcp".to_string())
            .spawn(move || {
                while !flag.load(std::sync::atomic::Ordering::SeqCst) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let srv = Arc::clone(&server);
                            let _ = std::thread::Builder::new()
                                .name("eui-http-conn".to_string())
                                .spawn(move || handle_tcp_conn(srv, stream));
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(15));
                        }
                        Err(_) => {
                            std::thread::sleep(Duration::from_millis(50));
                        }
                    }
                }
            })?;
        Ok((
            addr,
            ServerShutdown {
                shutdown,
                handle: Some(handle),
                detached: false,
            },
        ))
    }

    /// 启动受管服务；`fallback_to_random_port` 为真且固定端口被占用时改绑随机端口。
    pub fn start_managed_with_fallback(
        self,
        host: &str,
        port: u16,
        fallback_to_random_port: bool,
    ) -> io::Result<(SocketAddr, ServerShutdown)> {
        match self.clone().start_managed(host, port) {
            Ok(pair) => Ok(pair),
            Err(err)
                if fallback_to_random_port
                    && port != 0
                    && err.kind() == io::ErrorKind::AddrInUse =>
            {
                tracing::warn!("HTTP 端口 {port} 已被占用，回退随机端口: {err}");
                self.start_managed(host, 0).map_err(|fallback_err| {
                    io::Error::new(
                        fallback_err.kind(),
                        format!(
                            "bind port {port} failed: {err}; random port fallback failed: {fallback_err}"
                        ),
                    )
                })
            }
            Err(err) => Err(err),
        }
    }

    /// 启动服务（后台线程），返回实际监听地址。port 0 表示随机端口。
    pub fn start(self, host: &str, port: u16) -> io::Result<SocketAddr> {
        let (addr, handle) = self.start_managed(host, port)?;
        handle.detach();
        Ok(addr)
    }
}

fn handle_tcp_conn(server: Arc<HttpServer>, stream: TcpStream) {
    let peer = stream.peer_addr().ok().map(|a| a.ip());
    if server.https_enabled {
        if let Some(tls_cfg) = server.tls.clone() {
            let mut first = [0u8; 1];
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            let peek = stream.peek(&mut first);
            let _ = stream.set_read_timeout(None);
            match peek {
                Ok(1) if first[0] == 0x16 => {
                    match rustls::ServerConnection::new(tls_cfg) {
                        Ok(conn) => {
                            let mut tls_stream = rustls::StreamOwned::new(conn, stream);
                            if tls_stream.conn.complete_io(&mut tls_stream.sock).is_err() {
                                return;
                            }
                            serve_http_stream(
                                &server.dispatcher,
                                &mut tls_stream,
                                peer,
                                true,
                                true,
                            );
                            // 发送 TLS close_notify，避免客户端将裸 TCP 关闭视为 UnexpectedEof。
                            tls_stream.conn.send_close_notify();
                            let _ = tls_stream.conn.complete_io(&mut tls_stream.sock);
                        }
                        Err(_) => return,
                    }
                    return;
                }
                Ok(0) | Err(_) => return,
                _ => {}
            }
        }
    }
    let mut stream = stream;
    serve_http_stream(
        &server.dispatcher,
        &mut stream,
        peer,
        false,
        server.https_enabled,
    );
}

// ── Unix Socket 网关（飞牛可选形态，cfg(unix)）────────────────────────────────

#[cfg(unix)]
pub struct UnixHttpServer {
    dispatcher: Arc<Dispatcher>,
}

#[cfg(unix)]
impl UnixHttpServer {
    pub fn new(dispatcher: Dispatcher) -> Self {
        Self {
            dispatcher: Arc::new(dispatcher),
        }
    }

    pub fn dispatcher(&self) -> &Dispatcher {
        &self.dispatcher
    }

    /// 阻塞运行 Unix Socket 服务，直到 `shutdown` 置位；退出时清理 socket 文件。
    pub fn serve(
        self,
        path: &Path,
        shutdown: Arc<std::sync::atomic::AtomicBool>,
    ) -> io::Result<()> {
        use std::os::unix::fs::{FileTypeExt, PermissionsExt};
        use std::os::unix::net::UnixListener;

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if let Ok(meta) = std::fs::symlink_metadata(path) {
            if meta.file_type().is_socket() {
                std::fs::remove_file(path)?;
            }
        }
        let listener = UnixListener::bind(path)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        tracing::info!("Unix Socket 服务开始监听 {}", path.display());

        struct SocketCleanup(std::path::PathBuf);
        impl Drop for SocketCleanup {
            fn drop(&mut self) {
                if let Ok(meta) = std::fs::symlink_metadata(&self.0) {
                    if meta.file_type().is_socket() {
                        let _ = std::fs::remove_file(&self.0);
                    }
                }
            }
        }
        let _cleanup = SocketCleanup(path.to_path_buf());

        while !shutdown.load(std::sync::atomic::Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let dispatcher = Arc::clone(&self.dispatcher);
                    let _ = std::thread::Builder::new()
                        .name("eui-http-uds".to_string())
                        .spawn(move || {
                            let _ = stream.set_nonblocking(false);
                            serve_http_stream(&dispatcher, &mut stream, None, false, false);
                        });
                }
                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dispatcher::NullHandler;
    use std::io::{Read, Write};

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

    fn temp_root() -> std::path::PathBuf {
        // macOS 的 TMPDIR（/var/folders/...）较长，Unix socket 路径会超过 sun_path 104 字节上限。
        #[cfg(unix)]
        {
            std::path::PathBuf::from("/tmp")
        }
        #[cfg(not(unix))]
        {
            std::env::temp_dir()
        }
    }

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = temp_root().join(format!(
            "eui-http-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn cleanup(dir: &Path, prefix: &str) {
        let root = temp_root();
        let safe = dir.parent() == Some(root.as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with(prefix))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    fn rebind_released_port(addr: SocketAddr) -> io::Result<TcpListener> {
        // 并行测试或系统回收端口存在短暂竞态，短暂重试以区分“未释放”与“瞬时占用”。
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            match TcpListener::bind(addr) {
                Ok(listener) => return Ok(listener),
                Err(err)
                    if err.kind() == io::ErrorKind::AddrInUse
                        && std::time::Instant::now() < deadline =>
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(err) => return Err(err),
            }
        }
    }

    /// 受管启动后可在同端口停止并重新监听（重启 Web 服务）。
    #[test]
    fn managed_server_stops_and_releases_port() {
        let dir = temp_dir("managed");
        std::fs::write(dir.join("index.html"), "<html>managed</html>").unwrap();
        let dispatcher = Dispatcher::new(dir.clone(), "/", Arc::new(NullHandler));
        let server = HttpServer::new(dispatcher);
        let (addr, handle) = server.start_managed("127.0.0.1", 0).unwrap();
        let resp = http_get(addr, "/index.html");
        assert!(resp.contains("<html>managed</html>"));
        handle.stop();
        // stop 已 join accept 线程；端口通常可立即重新绑定，短暂重试容忍并行测试的瞬时占用。
        let rebound = rebind_released_port(addr);
        assert!(
            rebound.is_ok(),
            "stop 后端口应可重新绑定: {:?}",
            rebound.err()
        );
        cleanup(&dir, "eui-http-");
    }

    #[test]
    fn start_managed_fallback_uses_random_port_only_when_enabled() {
        let dir = temp_dir("fallback");
        std::fs::write(dir.join("index.html"), "<html>fallback</html>").unwrap();
        let blocker = TcpListener::bind("127.0.0.1:0").unwrap();
        let occupied = blocker.local_addr().unwrap().port();
        let dispatcher = Dispatcher::new(dir.clone(), "/", Arc::new(NullHandler));
        let server = HttpServer::new(dispatcher);

        let err = match server
            .clone()
            .start_managed_with_fallback("127.0.0.1", occupied, false)
        {
            Ok(_) => panic!("固定端口被占用时不应成功"),
            Err(err) => err,
        };
        assert_eq!(err.kind(), io::ErrorKind::AddrInUse);

        let (addr, handle) = server
            .start_managed_with_fallback("127.0.0.1", occupied, true)
            .unwrap();
        assert_ne!(addr.port(), occupied);
        let resp = http_get(addr, "/index.html");
        assert!(resp.contains("<html>fallback</html>"), "{resp}");

        drop(blocker);
        handle.stop();
        cleanup(&dir, "eui-http-");
    }

    #[test]
    fn serve_static_and_api() {
        let dir = temp_dir("static");
        std::fs::write(dir.join("index.html"), "<html>hi</html>").unwrap();

        let base = "/cgi/ThirdParty/EasyTier-EUI/index.cgi";
        let dispatcher = Dispatcher::new(dir.clone(), base, Arc::new(NullHandler));
        let server = HttpServer::new(dispatcher);
        let addr = server.start("127.0.0.1", 0).unwrap();

        let resp = http_get(addr, &format!("{base}/"));
        assert!(resp.contains("200"));
        assert!(resp.contains("<html>hi</html>"));

        let resp2 = http_get(addr, &format!("{base}/api/monitor/list"));
        assert!(resp2.contains("200"));
        assert!(resp2.contains("\"code\":0"));

        cleanup(&dir, "eui-http-");
    }

    #[test]
    fn https_server_handshake_and_plaintext_redirect() {
        let dir = temp_dir("https");
        std::fs::write(dir.join("index.html"), "<html>tls</html>").unwrap();
        let cert_path = dir.join("certs").join("server.crt");
        let key_path = dir.join("certs").join("server.key");
        let ck = https_cert::ensure_cert(&cert_path, &key_path, &Default::default(), true).unwrap();

        let dispatcher = Dispatcher::new(dir.clone(), "/", Arc::new(NullHandler));
        let server = HttpServer::with_cert_files(dispatcher, &cert_path, &key_path).unwrap();
        assert!(server.https_enabled());
        let addr = server.start("127.0.0.1", 0).unwrap();

        // 明文请求 → 301 到 https://Host/path（Host 取自请求头，对齐 Python）
        let plain = http_get(addr, "/index.html?x=1");
        assert!(
            plain.starts_with("HTTP/1.1 301 Moved Permanently"),
            "{plain}"
        );
        assert!(
            plain.contains("Location: https://127.0.0.1/index.html?x=1"),
            "{plain}"
        );

        // rustls 客户端（跳过证书链校验，仍验证握手签名与私钥匹配）走真实 TLS 请求。
        let provider = ring_provider();
        struct NoVerify(Arc<rustls::crypto::CryptoProvider>);
        impl std::fmt::Debug for NoVerify {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("NoVerify")
            }
        }
        impl rustls::client::danger::ServerCertVerifier for NoVerify {
            fn verify_server_cert(
                &self,
                _end_entity: &rustls::pki_types::CertificateDer<'_>,
                _intermediates: &[rustls::pki_types::CertificateDer<'_>],
                _server_name: &rustls::pki_types::ServerName<'_>,
                _ocsp_response: &[u8],
                _now: rustls::pki_types::UnixTime,
            ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
                Ok(rustls::client::danger::ServerCertVerified::assertion())
            }
            fn verify_tls12_signature(
                &self,
                message: &[u8],
                cert: &rustls::pki_types::CertificateDer<'_>,
                dss: &rustls::DigitallySignedStruct,
            ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error>
            {
                rustls::crypto::verify_tls12_signature(
                    message,
                    cert,
                    dss,
                    &self.0.signature_verification_algorithms,
                )
            }
            fn verify_tls13_signature(
                &self,
                message: &[u8],
                cert: &rustls::pki_types::CertificateDer<'_>,
                dss: &rustls::DigitallySignedStruct,
            ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error>
            {
                rustls::crypto::verify_tls13_signature(
                    message,
                    cert,
                    dss,
                    &self.0.signature_verification_algorithms,
                )
            }
            fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
                self.0.signature_verification_algorithms.supported_schemes()
            }
        }
        let client_cfg = rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(NoVerify(provider)))
            .with_no_client_auth();
        let server_name = rustls::pki_types::ServerName::try_from("localhost").unwrap();
        let conn = rustls::ClientConnection::new(Arc::new(client_cfg), server_name).unwrap();
        let tcp = TcpStream::connect(addr).unwrap();
        let mut tls = rustls::StreamOwned::new(conn, tcp);
        write!(
            tls,
            "GET /index.html HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        tls.conn.complete_io(&mut tls.sock).unwrap();
        let mut resp = Vec::new();
        tls.read_to_end(&mut resp).unwrap();
        let text = String::from_utf8_lossy(&resp);
        assert!(text.starts_with("HTTP/1.1 200 OK"), "{text}");
        assert!(text.ends_with("<html>tls</html>"), "{text}");

        // 证书 PEM 与生成结果一致（磁盘复用）。
        let disk_cert = std::fs::read_to_string(&cert_path).unwrap();
        assert_eq!(disk_cert, ck.cert_pem);

        cleanup(&dir, "eui-http-");
    }

    #[cfg(unix)]
    #[test]
    fn unix_socket_serves_http_and_cleans_up() {
        use std::os::unix::net::UnixStream;
        use std::sync::atomic::{AtomicBool, Ordering};

        let dir = temp_dir("uds");
        std::fs::write(dir.join("index.html"), "<html>uds</html>").unwrap();
        let sock = dir.join("app.sock");
        let dispatcher = Dispatcher::new(dir.clone(), "/", Arc::new(NullHandler));
        let server = UnixHttpServer::new(dispatcher);
        let shutdown = Arc::new(AtomicBool::new(false));
        let sd = Arc::clone(&shutdown);
        let sock_path = sock.clone();
        let handle = std::thread::spawn(move || server.serve(&sock_path, sd));

        // 等待 socket 就绪
        for _ in 0..100 {
            if sock.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let mut stream = UnixStream::connect(&sock).unwrap();
        write!(
            stream,
            "GET /index.html HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut resp = String::new();
        stream.read_to_string(&mut resp).unwrap();
        assert!(resp.starts_with("HTTP/1.1 200 OK"), "{resp}");
        assert!(resp.ends_with("<html>uds</html>"));

        shutdown.store(true, Ordering::SeqCst);
        handle.join().unwrap().unwrap();
        assert!(!sock.exists(), "退出后应清理 socket 文件");
        cleanup(&dir, "eui-http-");
    }
}
