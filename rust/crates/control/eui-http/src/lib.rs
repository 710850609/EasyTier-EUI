//! `eui-http`：控制面请求/响应、路由、鉴权、静态、下载、HTTPS 证书与传输层。
//!
//! 基础部分与监听器无关；`server`（TCP/HTTPS/Unix socket）与 `cgi` 为 feature 模块。

pub mod auth;
#[cfg(feature = "cgi")]
pub mod cgi;
#[cfg(all(feature = "cgi-proxy", unix))]
pub mod cgi_proxy;
pub mod dispatcher;
pub mod download;
pub mod http_wire;
pub mod https_cert;
pub mod request;
pub mod response;
pub mod router;
#[cfg(feature = "server")]
pub mod server;
pub mod static_files;

#[cfg(feature = "cgi")]
pub use cgi::{write_cgi, CgiHandler};
#[cfg(all(feature = "cgi-proxy", unix))]
pub use cgi_proxy::{
    default_socket_path, read_proxy_response, run_proxy_from_env, write_proxy_request,
};
pub use dispatcher::{ApiError, ApiHandler, ApiRequest, AuthState, Dispatcher, Lang};
pub use request::{Method, Request};
pub use response::{Body, BytesBody, FileBody, Response};
pub use router::{parse_path, RouteTarget};
#[cfg(all(feature = "server", unix))]
pub use server::UnixHttpServer;
#[cfg(feature = "server")]
pub use server::{HttpServer, ServerShutdown};
pub use static_files::FrontendSource;
