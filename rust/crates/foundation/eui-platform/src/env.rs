//! 平台/运行模式探测（对齐 `backend/utils/run_configs.py`）。

pub fn is_windows() -> bool {
    cfg!(windows)
}

pub fn is_macos() -> bool {
    cfg!(target_os = "macos")
}

pub fn is_linux() -> bool {
    cfg!(target_os = "linux")
}

/// 是否在 Docker 容器内。
pub fn is_docker() -> bool {
    std::path::Path::new("/.dockerenv").exists()
}

/// 是否 Android 环境（Chaquopy/环境变量注入）。
pub fn is_android() -> bool {
    std::env::var_os("ANDROID_ARGUMENT").is_some() || std::env::var_os("ANDROID_ROOT").is_some()
}

/// 是否 OpenWrt / ImmortalWrt（`/etc/openwrt_release`）。
pub fn is_openwrt() -> bool {
    is_linux() && std::path::Path::new("/etc/openwrt_release").exists()
}

/// 是否飞牛 fnOS（内核 release 含 `trim`）。
pub fn is_fn_system() -> bool {
    if is_docker() || !is_linux() {
        return false;
    }
    std::fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.to_lowercase().contains("trim"))
        .unwrap_or(false)
}

/// 是否存在 fnOS 注入的运行时环境变量（也用于本地/CI 模拟 fnOS 环境）。
pub fn has_fn_system_env() -> bool {
    ["TRIM_APPDEST", "TRIM_PKGVAR", "TRIM_SHARE_DIR"]
        .iter()
        .any(|key| {
            std::env::var_os(key)
                .map(|v| !v.is_empty())
                .unwrap_or(false)
        })
}

/// 是否按 fnOS 路径布局运行（真实 fnOS 内核或注入 `TRIM_*` 环境）。
pub fn is_fn_system_runtime() -> bool {
    is_fn_system() || has_fn_system_env()
}

/// 是否 musl libc（对齐 `run_configs.is_musl_sys`：`ldd --version` 输出含 `musl`）。
pub fn is_musl() -> bool {
    if !is_linux() {
        return false;
    }
    std::process::Command::new("ldd")
        .arg("--version")
        .output()
        .map(|out| {
            let text = format!(
                "{}{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            )
            .to_lowercase();
            text.contains("musl")
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_flag_matches_cfg() {
        assert_eq!(is_windows(), cfg!(windows));
    }

    #[test]
    fn docker_detection_is_bool() {
        let _ = is_docker();
    }
}
