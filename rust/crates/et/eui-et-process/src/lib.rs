//! `eui-et-process`：EasyTier Process 实现（`easytier-core`/`easytier-cli` 子进程 + 系统服务）。
//!
//! 通用进程能力来自 `eui-process`；统一映射来自 `eui-et`。

pub mod adapter;
pub mod check_peers;
pub mod cli;
pub mod port;
pub mod service;

/// 兼容旧内部路径 `crate::cmd::*` 的别名。
pub use cli as cmd;

pub use adapter::ProcessAdapter;
