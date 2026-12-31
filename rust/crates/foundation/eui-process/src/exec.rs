//! 可执行权限辅助（对齐旧 Python `os.chmod(..., S_IEXEC)` 修复解压后丢执行位的行为）。

use std::io;
use std::path::Path;

/// 确保普通文件具备可执行权限（Unix）。
///
/// 解压/安装/自更新链路可能把 `eui`、`easytier-core`、`easytier-cli` 写成
/// `0644`。旧 Python 后端在启动前会 `chmod +x`；Rust 后端在启动/调用前统一
/// 补齐执行位，覆盖 fnOS、Linux、macOS、OpenWrt 等所有 Unix 平台。
/// Windows 下为空操作；文件不存在时也返回 `Ok(())`，由后续启动逻辑报错。
pub fn ensure_executable(path: &Path) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let meta = match std::fs::metadata(path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e),
        };
        if !meta.is_file() {
            return Ok(());
        }
        let mode = meta.permissions().mode();
        if mode & 0o111 == 0o111 {
            return Ok(());
        }
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode | 0o111))
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_file(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "eui-exec-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("bin")
    }

    #[test]
    fn missing_file_is_noop() {
        let path = temp_file("missing");
        ensure_executable(&path).unwrap();
        assert!(!path.exists());
    }

    #[cfg(unix)]
    #[test]
    fn adds_execute_bits_for_all_users() {
        use std::os::unix::fs::PermissionsExt;

        let path = temp_file("chmod");
        std::fs::write(&path, b"bin").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        ensure_executable(&path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode & 0o111, 0o111);

        // 已可执行时保持幂等
        ensure_executable(&path).unwrap();
        let again = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(again, mode);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }
}
