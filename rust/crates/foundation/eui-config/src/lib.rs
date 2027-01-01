//! `eui-config`：legacy 目录布局、`setting.json`/`et_run.json`/任务文件、TOML 编辑、原子写。

pub mod atomic;
pub mod boot_tasks;
pub mod et_run;
pub mod layout;
pub mod settings;
pub mod tasks;
pub mod toml;

pub use layout::Layout;
