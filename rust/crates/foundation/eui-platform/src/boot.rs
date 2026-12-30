//! 开机身份标识（对齐 `backend/utils/fn_service.py` 的 `_boot_identity`）。
//!
//! Linux 下优先读取 `/proc/sys/kernel/random/boot_id`：每次真实重启都会变化，
//! 而休眠唤醒、时钟调整、NTP 同步不影响它。无法读取时回退到 `/proc/stat`
//! 中的 `btime`（与 `psutil.boot_time()` 一致，单位为秒）。

use std::io;

const BOOT_ID_PATH: &str = "/proc/sys/kernel/random/boot_id";
const PROC_STAT_PATH: &str = "/proc/stat";

/// 当前开机身份标识（boot_id，失败时回退为开机时间数字字符串）。
pub fn boot_identity() -> io::Result<String> {
    if let Ok(text) = std::fs::read_to_string(BOOT_ID_PATH) {
        let boot_id = text.trim();
        if !boot_id.is_empty() {
            return Ok(boot_id.to_string());
        }
    }
    match boot_time_secs() {
        Some(secs) => Ok(format!("{secs:.1}")),
        None => Err(io::Error::new(
            io::ErrorKind::NotFound,
            "unable to determine boot identity",
        )),
    }
}

/// 解析 `/proc/stat` 中的 `btime`（Unix 时间戳秒），返回 `psutil.boot_time()` 风格值。
pub fn boot_time_secs() -> Option<f64> {
    let text = std::fs::read_to_string(PROC_STAT_PATH).ok()?;
    for line in text.lines() {
        let mut parts = line.split_whitespace();
        if parts.next() == Some("btime") {
            return parts.next()?.parse::<f64>().ok();
        }
    }
    None
}

/// 判断文件内容是否为旧版写入的「开机时间」数字字符串，返回解析后的时间戳。
pub fn legacy_boot_time(value: &str) -> Option<f64> {
    value.trim().parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_boot_time_accepts_only_numeric_values() {
        assert_eq!(legacy_boot_time("1700000000.0"), Some(1700000000.0));
        assert_eq!(legacy_boot_time(" 1700000000 "), Some(1700000000.0));
        assert_eq!(
            legacy_boot_time("3f1c2f0e-0000-4000-8000-000000000000"),
            None
        );
        assert_eq!(legacy_boot_time(""), None);
    }
}
