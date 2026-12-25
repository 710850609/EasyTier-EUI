//! `eui-core-host`：PC 可选 FFI 的跨进程宿主（契约 §5 本地 IPC，长度前缀 4B BE + JSON）。
//!
//! - `CoreHost`：服务端，持有 `Arc<dyn EtAdapter>`（生产为 `FfiAdapter`），处理 6 种 `HostOp`。
//! - `RpcFfiClient`：客户端，实现 `EtAdapter`，每次调用通过本地 named pipe / Unix socket 收发一帧请求与响应。
//! - 协议类型统一定义在 `eui_et::ipc`，此处重导出以便宿主侧使用。

pub mod client;
pub mod host;
pub mod ipc;

pub use client::RpcFfiClient;
pub use host::CoreHost;
pub use ipc::{endpoint_available, Endpoint};
