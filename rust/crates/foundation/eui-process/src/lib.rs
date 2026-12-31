//! `eui-process`：通用进程管理（与 EasyTier 无关）。
//!
//! detached 启动（Windows 可选 Job Object）、PID/启动时间/exe 校验、状态文件管理、停止进程树、文件锁、命令执行。

pub mod command;
pub mod exec;
pub mod lock;
pub mod pid;
pub mod spawn;
pub mod status;
pub mod stop;

pub use lock::FileLock;
