//! `eui-service`：业务用例层（配置 / 服务 / 监控 / 认证 / 设置 / 版本 / 节点 / 任务…）。
//!
//! 只依赖 `eui-et`（trait + facade）与 `eui-config`（存储），不直接依赖具体监听器。

pub mod actions;
pub mod auth_service;
pub mod boot_autostart;
pub mod boot_tasks;
pub mod config;
pub mod download;
pub mod et_app;
pub mod et_core;
pub mod et_eui;
pub mod et_run_info;
pub mod github_mirror;
pub mod i18n;
pub mod lifecycle;
pub mod logs;
pub mod messages_data;
pub mod monitor;
pub mod nat_check;
pub mod openwrt;
pub mod peers;
pub mod service;
pub mod settings_service;
pub mod stun;
pub mod windows;
pub mod zip;

pub use actions::ActionRouter;
pub use auth_service::AuthService;
pub use config::ConfigService;
pub use monitor::MonitorService;
pub use service::InstanceService;
pub use settings_service::SettingsService;
