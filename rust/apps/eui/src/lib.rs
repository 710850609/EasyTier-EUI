//! `eui`：无界面统一程序（唯一 headless 发布产物）与桌面壳共享后端库。
//!
//! 子命令：`serve` / `cgi` / `core-host`（按 feature 裁剪）。

pub use eui_config::Layout;
pub use eui_platform::access;

pub mod compose;
pub mod config;
#[cfg(feature = "core-host")]
pub mod core_host;
#[cfg(feature = "fn-service")]
pub mod fn_service;
pub mod instance;
pub mod layout;
#[cfg(feature = "fn-service")]
pub mod lifecycle_cli;
#[cfg(any(feature = "serve", feature = "cgi"))]
pub mod serve;
