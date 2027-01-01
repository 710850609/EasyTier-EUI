//! `eui-platform`：平台/环境探测、路径定位、日志初始化与热调级、单实例、自启、提权、网络与文件工具、分配器调优。

pub mod access;
pub mod alloc;
pub mod autostart;
pub mod boot;
pub mod boot_service;
pub mod env;
pub mod fs;
pub mod logging;
pub mod net;
pub mod paths;
pub mod privilege;
pub mod signal;
pub mod single_instance;
