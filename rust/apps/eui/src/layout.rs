//! 运行目录布局解析（fnOS/Android 走平台环境变量，其余 `EUI_HOME` > `EUI_BASE_DIR` > 可执行文件目录）。
//!
//! 独立于 `serve`/`cgi` feature，供 `core-host` 与桌面端隐藏子命令复用。

use eui_config::Layout;

/// 以显式 base 目录构造布局（桌面端传入已解析的便携/应用数据目录）。
pub fn layout_for_base(base: impl Into<std::path::PathBuf>) -> Layout {
    Layout::new(base)
}

pub fn layout_from_env() -> Layout {
    if eui_platform::env::is_fn_system_runtime() || eui_platform::env::is_android() {
        if let Ok(p) = eui_platform::paths::PlatformPaths::from_current_env() {
            return Layout::with_dirs(
                p.base_dir,
                p.config_dir,
                p.core_dir,
                p.data_dir,
                p.log_dir,
                p.frontend_dir,
            );
        }
    }
    Layout::new(crate::config::resolve_base_dir())
}
