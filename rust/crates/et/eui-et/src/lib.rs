//! `eui-et`：ET 调用层（trait + 后端选择 + 统一模型 + 统一映射助手）。
//!
//! 无 unsafe、无 IO/进程/FFI 细节；Process/FFI 实现依赖本 crate。

pub mod adapter;
pub mod backend;
pub mod facade;
pub mod ipc;
pub mod mapping;
pub mod models;
pub mod state;

pub use adapter::{EtAdapter, ServiceStatus, SystemServiceControl, TunFdInjection};
pub use backend::{resolve, BackendInput, CoreBackend, Platform};
pub use facade::EtFacade;
pub use models::{
    LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerReach, PeerView, ProxyInfo,
    RelayHop,
};
pub use state::InstanceState;
