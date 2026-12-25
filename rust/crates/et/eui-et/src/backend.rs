//! 后端选择：`CoreBackend { Process, Ffi }` 由平台/部署推导（对齐总纲 §3.1）。

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoreBackend {
    Process,
    Ffi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Macos,
    Linux,
    Android,
    OpenWrt,
    FnOs,
    Windows7,
}

pub struct BackendInput {
    pub platform: Platform,
    /// 仅 PC 高级配置可能提供。
    pub pc_advanced_choice: Option<CoreBackend>,
    pub ffi_available: bool,
    pub ffi_host_available: bool,
}

/// 推导生效后端：Android 固定 FFI；OpenWrt/飞牛/Win7 固定 Process；PC 可选 FFI。
pub fn resolve(input: &BackendInput) -> CoreBackend {
    match input.platform {
        Platform::Android => CoreBackend::Ffi,
        Platform::OpenWrt | Platform::FnOs | Platform::Windows7 => CoreBackend::Process,
        Platform::Windows | Platform::Macos | Platform::Linux => {
            if input.pc_advanced_choice == Some(CoreBackend::Ffi)
                && input.ffi_available
                && input.ffi_host_available
            {
                CoreBackend::Ffi
            } else {
                CoreBackend::Process
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(platform: Platform) -> BackendInput {
        BackendInput {
            platform,
            pc_advanced_choice: None,
            ffi_available: true,
            ffi_host_available: true,
        }
    }

    #[test]
    fn fixed_backends() {
        assert_eq!(resolve(&input(Platform::Android)), CoreBackend::Ffi);
        assert_eq!(resolve(&input(Platform::OpenWrt)), CoreBackend::Process);
        assert_eq!(resolve(&input(Platform::FnOs)), CoreBackend::Process);
        assert_eq!(resolve(&input(Platform::Windows7)), CoreBackend::Process);
    }

    #[test]
    fn pc_defaults_process() {
        assert_eq!(resolve(&input(Platform::Windows)), CoreBackend::Process);
        assert_eq!(resolve(&input(Platform::Macos)), CoreBackend::Process);
        assert_eq!(resolve(&input(Platform::Linux)), CoreBackend::Process);
    }

    #[test]
    fn pc_ffi_requires_capabilities() {
        let mut i = input(Platform::Windows);
        i.pc_advanced_choice = Some(CoreBackend::Ffi);
        assert_eq!(resolve(&i), CoreBackend::Ffi);

        i.ffi_host_available = false;
        assert_eq!(resolve(&i), CoreBackend::Process); // host 不可用 → 回退 Process

        i.ffi_host_available = true;
        i.ffi_available = false;
        assert_eq!(resolve(&i), CoreBackend::Process); // 库不可用 → 回退 Process
    }
}
