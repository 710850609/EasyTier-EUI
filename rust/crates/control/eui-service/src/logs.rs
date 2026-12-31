//! 日志读取（对齐 `backend/utils/log_reader.py` 的 tail + 增量 offset）。

use std::io::Read;
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogPage {
    pub lines: String,
    pub offset: u64,
    pub appending: bool,
}

/// 无状态日志读取：首次 tail 最后 `max_lines` 行；后续按 `offset` 增量读取。
pub fn read_log(path: &Path, max_lines: usize, max_bytes: usize, offset: u64) -> LogPage {
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!("读取日志文件失败: {} - {e}", path.display());
            }
            return LogPage {
                lines: String::new(),
                offset: 0,
                appending: false,
            };
        }
    };
    let file_size = meta.len();

    if offset > 0 && offset <= file_size {
        let bytes = read_from(path, offset, max_bytes);
        let text = String::from_utf8_lossy(&bytes).into_owned();
        return LogPage {
            lines: text,
            offset: (offset + bytes.len() as u64).min(file_size),
            appending: true,
        };
    }

    let text = tail_lines(path, max_lines, max_bytes);
    LogPage {
        lines: text,
        offset: file_size,
        appending: false,
    }
}

fn read_from(path: &Path, offset: u64, max_bytes: usize) -> Vec<u8> {
    let mut f = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!("读取日志文件失败: {} - {e}", path.display());
            return Vec::new();
        }
    };
    use std::io::Seek;
    if let Err(e) = f.seek(std::io::SeekFrom::Start(offset)) {
        tracing::warn!("读取日志文件失败: {} - {e}", path.display());
        return Vec::new();
    }
    let mut buf = vec![0u8; max_bytes];
    let n = match f.read(&mut buf) {
        Ok(n) => n,
        Err(e) => {
            tracing::warn!("读取日志文件失败: {} - {e}", path.display());
            0
        }
    };
    buf.truncate(n);
    buf
}

fn tail_lines(path: &Path, max_lines: usize, max_bytes: usize) -> String {
    let content = match std::fs::read(path) {
        Ok(content) => content,
        Err(e) => {
            tracing::warn!("读取日志文件失败: {} - {e}", path.display());
            return String::new();
        }
    };
    if content.is_empty() {
        return String::new();
    }
    // 从末尾截取最多 max_bytes 字节，再按行取最后 max_lines 行。
    let start = content.len().saturating_sub(max_bytes);
    let tail = String::from_utf8_lossy(&content[start..]);
    let lines: Vec<&str> = tail.lines().collect();
    let keep = if lines.len() > max_lines {
        &lines[lines.len() - max_lines..]
    } else {
        &lines[..]
    };
    keep.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tail_and_incremental() {
        let path = std::env::temp_dir().join(format!("eui-log-{}.log", std::process::id()));
        std::fs::write(&path, "line1\nline2\nline3\n").unwrap();

        // 首次 tail
        let p = read_log(&path, 2, 128 * 1024, 0);
        assert_eq!(p.lines, "line2\nline3");
        assert_eq!(p.offset, 18); // "line1\nline2\nline3\n" = 18 字节
        assert!(!p.appending);

        // 追加一行后增量读取
        std::fs::write(&path, "line1\nline2\nline3\nline4\n").unwrap();
        let p2 = read_log(&path, 2, 128 * 1024, 18);
        assert_eq!(p2.lines, "line4\n");
        assert!(p2.appending);

        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn missing_file() {
        let path = std::env::temp_dir().join("eui-log-missing.log");
        let p = read_log(&path, 10, 1024, 0);
        assert!(p.lines.is_empty());
        assert_eq!(p.offset, 0);
    }
}
