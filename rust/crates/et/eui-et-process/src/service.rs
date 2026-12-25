//! 系统服务（对齐 `core_background_adapter`）。

use eui_domain::CoreError;
use eui_et::ServiceStatus;

/// 解析 `easytier-cli service status` 输出 → 服务状态。
pub fn parse_service_status(output: &str) -> Result<ServiceStatus, CoreError> {
    // Python `result.find(...) > 0`：位置必须在 0 之后，顺序 stopped → running → not installed。
    let o = output.to_lowercase();
    if o.find("stopped").map(|i| i > 0).unwrap_or(false) {
        Ok(ServiceStatus::Stopped)
    } else if o.find("running").map(|i| i > 0).unwrap_or(false) {
        Ok(ServiceStatus::Running)
    } else if o.find("not installed").map(|i| i > 0).unwrap_or(false) {
        Ok(ServiceStatus::NotInstalled)
    } else {
        Err(CoreError::Unsupported(format!(
            "unknown service status: {output}"
        )))
    }
}

/// 2.7.0 起 core 参数必须放在 `--core-args` 之后；Nightly 同。
/// 输入可为 `v2.7.0`、`easytier-core 2.7.0-abc`、`Nightly` 等。
pub fn needs_core_args(et_version: &str) -> bool {
    let raw = et_version.trim();
    let stripped = raw
        .strip_prefix("easytier-core ")
        .unwrap_or(raw)
        .trim_start_matches(['v', 'V']);
    if stripped.eq_ignore_ascii_case("nightly") {
        return true;
    }
    let first = stripped.split('-').next().unwrap_or("");
    let mut nums = first.split('.').map(|p| p.parse::<u32>().unwrap_or(0));
    let ver = (
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
        nums.next().unwrap_or(0),
    );
    ver >= (2, 7, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_known_status() {
        assert_eq!(
            parse_service_status("service is running").unwrap(),
            ServiceStatus::Running
        );
        assert_eq!(
            parse_service_status("service stopped").unwrap(),
            ServiceStatus::Stopped
        );
        assert_eq!(
            parse_service_status("service not installed").unwrap(),
            ServiceStatus::NotInstalled
        );
    }

    #[test]
    fn rejects_unknown() {
        assert!(parse_service_status("garbage").is_err());
    }

    #[test]
    fn core_args_version_gate() {
        assert!(needs_core_args("v2.7.0"));
        assert!(needs_core_args("easytier-core 2.7.0-8428abc"));
        assert!(needs_core_args("Nightly"));
        assert!(needs_core_args("nightly"));
        assert!(needs_core_args("2.8.1"));
        assert!(!needs_core_args("v2.6.4"));
        assert!(!needs_core_args("2.4.5"));
    }
}
