//! 组合根：后端解析 → adapter 构造 → `EtFacade`。

use std::path::Path;

use eui_config::Layout;
use eui_domain::CoreError;
use eui_et::{resolve, BackendInput, CoreBackend, EtFacade, Platform};
use eui_et_process::ProcessAdapter;
use eui_platform::env;

/// 由运行环境推断平台。
pub fn detect_platform() -> Platform {
    if env::is_android() {
        Platform::Android
    } else if env::is_fn_system() {
        Platform::FnOs
    } else if env::is_windows() {
        Platform::Windows
    } else if env::is_macos() {
        Platform::Macos
    } else {
        Platform::Linux
    }
}

/// FFI 库文件名（对齐 `ffi_adapter.get_ffi_lib_name`）。
pub fn ffi_lib_name() -> &'static str {
    ffi_lib_name_for(if cfg!(target_os = "android") {
        "android"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else if cfg!(target_os = "windows") {
        "windows"
    } else {
        "macos"
    })
}

fn ffi_lib_name_for(os: &str) -> &'static str {
    match os {
        "linux" | "android" => "libeasytier_ffi.so",
        "windows" => "easytier_ffi.dll",
        _ => "libeasytier_ffi.dylib",
    }
}

/// 由 core 路径推导 FFI 库路径（同目录）。
pub fn ffi_lib_path(core_path: &Path) -> std::path::PathBuf {
    let dir = core_path.parent().unwrap_or_else(|| Path::new("."));
    dir.join(ffi_lib_name())
}

/// 组合根：按平台/部署解析后端，注入具体 adapter。
///
/// - Process：`ProcessAdapter`（OpenWrt/飞牛/Win7 固定，不编译 FFI）；
/// - Ffi：仅 `core-host` feature 编译，PC 可选 FFI 通过 `RpcFfiClient` 调用独立宿主进程；
/// - 未编译 `core-host` 的构建（Linux/Win7/最小 `serve`/`cgi`）不提供 FFI 后端。
pub fn compose(
    layout: &Layout,
    cli_path: &Path,
    core_path: &Path,
    pc_advanced_choice: Option<CoreBackend>,
    ffi_available: bool,
    ffi_host_available: bool,
) -> Result<EtFacade, CoreError> {
    let input = BackendInput {
        platform: detect_platform(),
        pc_advanced_choice,
        ffi_available,
        ffi_host_available,
    };
    match resolve(&input) {
        CoreBackend::Process => {
            let adapter = ProcessAdapter::new(cli_path, core_path, layout.clone());
            Ok(EtFacade::new(Box::new(adapter)))
        }
        CoreBackend::Ffi => {
            #[cfg(feature = "core-host")]
            {
                let endpoint = eui_core_host::Endpoint::for_data_dir(&layout.data_dir());
                Ok(EtFacade::new(Box::new(eui_core_host::RpcFfiClient::new(
                    endpoint,
                ))))
            }
            #[cfg(not(feature = "core-host"))]
            {
                let _ = (layout, core_path);
                Err(CoreError::Unsupported(
                    "ffi backend requires the core-host feature".into(),
                ))
            }
        }
    }
}

/// 自动组合根：读取 `setting.json.et_mode`（`"ffi"` 时启用 PC 高级 FFI），
/// 并在编译了 `core-host` 且宿主可用时使用 FFI，否则按 `resolve` 规则回退 Process。
pub fn compose_auto(
    layout: &Layout,
    cli_path: &Path,
    core_path: &Path,
) -> Result<EtFacade, CoreError> {
    let settings =
        eui_config::settings::AppSettings::load(&layout.setting_file()).unwrap_or_default();
    let wants_ffi = settings.et_mode.as_deref() == Some("ffi");
    if !wants_ffi {
        return compose(layout, cli_path, core_path, None, false, false);
    }

    #[cfg(feature = "core-host")]
    {
        let endpoint = eui_core_host::Endpoint::for_data_dir(&layout.data_dir());
        let host_available = eui_core_host::endpoint_available(&endpoint);
        compose(
            layout,
            cli_path,
            core_path,
            Some(CoreBackend::Ffi),
            host_available,
            host_available,
        )
    }
    #[cfg(not(feature = "core-host"))]
    {
        compose(layout, cli_path, core_path, None, false, false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_layout(tag: &str) -> Layout {
        let dir = std::env::temp_dir().join(format!(
            "eui-app-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        Layout::new(dir)
    }

    fn cleanup(layout: &Layout) {
        let dir = layout.base();
        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-app-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn compose_process_backend() {
        let layout = temp_layout("process");
        let facade = compose(
            &layout,
            Path::new("cli"),
            Path::new("core"),
            None,
            false,
            false,
        )
        .unwrap();
        assert_eq!(facade.backend(), CoreBackend::Process);
        assert!(facade.system_service().is_some()); // Process 提供系统服务能力
        assert!(facade.tun().is_none());
        cleanup(&layout);
    }

    #[test]
    fn compose_auto_defaults_process_and_falls_back_without_ffi_host() {
        let layout = temp_layout("auto");
        let cli = layout.core_dir().join("easytier-cli");
        let core = layout.core_dir().join("easytier-core");

        // 未配置 et_mode → Process。
        let facade = compose_auto(&layout, &cli, &core).unwrap();
        assert_eq!(facade.backend(), CoreBackend::Process);

        // et_mode=ffi 但无 core-host 端点 / FFI 库 → 按 resolve 回退 Process。
        let settings = eui_config::settings::AppSettings {
            et_mode: Some("ffi".to_string()),
            ..Default::default()
        };
        settings.save(&layout.setting_file()).unwrap();
        let facade = compose_auto(&layout, &cli, &core).unwrap();
        assert_eq!(facade.backend(), CoreBackend::Process);
        cleanup(&layout);
    }

    #[cfg(feature = "core-host")]
    #[test]
    fn compose_pc_ffi_uses_rpc_client() {
        let layout = temp_layout("rpc");
        let facade = compose(
            &layout,
            Path::new("cli"),
            Path::new("core"),
            Some(CoreBackend::Ffi),
            true,
            true,
        )
        .unwrap();
        assert_eq!(facade.backend(), CoreBackend::Ffi);
        // RpcFfiClient::get_version 为本地常量，不触发 IPC 连接。
        assert_eq!(facade.get_version().unwrap(), "unknown");
        cleanup(&layout);
    }

    #[test]
    fn ffi_lib_name_per_platform() {
        assert_eq!(ffi_lib_name_for("android"), "libeasytier_ffi.so");
        #[cfg(target_os = "android")]
        assert_eq!(ffi_lib_name(), "libeasytier_ffi.so");
        #[cfg(target_os = "windows")]
        assert_eq!(ffi_lib_name(), "easytier_ffi.dll");
        #[cfg(all(target_os = "linux", not(target_os = "android")))]
        assert_eq!(ffi_lib_name(), "libeasytier_ffi.so");
    }

    #[test]
    fn ffi_lib_path_joins_core_dir() {
        let p = ffi_lib_path(Path::new("/opt/eui/core/easytier-core"));
        assert_eq!(p.parent().unwrap(), Path::new("/opt/eui/core"));
    }
}
