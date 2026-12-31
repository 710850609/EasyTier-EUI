//! 日志初始化：`tracing` + 按大小滚动（默认 5MB × 5 备份）+ 运行时热调级（`reload`）。
//!
//! 对齐 `backend/utils/log_util.py` 的 `RotatingFileHandler(maxBytes=5MB, backupCount=5)`。

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tracing_subscriber::filter::LevelFilter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::reload;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::EnvFilter;

const DEFAULT_MAX_BYTES: u64 = 5 * 1024 * 1024;
const DEFAULT_BACKUPS: usize = 5;

type ReloadHandle = reload::Handle<EnvFilter, tracing_subscriber::Registry>;
static LEVEL_RELOAD: OnceLock<ReloadHandle> = OnceLock::new();

struct RotateInner {
    dir: PathBuf,
    filename: String,
    max_bytes: u64,
    max_backups: usize,
    file: File,
    written: u64,
}

impl RotateInner {
    fn rotate(&mut self) -> io::Result<()> {
        self.file.flush()?;
        if self.max_backups > 0 {
            let oldest = self
                .dir
                .join(format!("{}.{}", self.filename, self.max_backups));
            if oldest.exists() {
                let _ = fs::remove_file(&oldest);
            }
            for idx in (1..self.max_backups).rev() {
                let from = self.dir.join(format!("{}.{}", self.filename, idx));
                let to = self.dir.join(format!("{}.{}", self.filename, idx + 1));
                if from.exists() {
                    fs::rename(&from, &to)?;
                }
            }
            let active = self.dir.join(&self.filename);
            if active.exists() {
                fs::rename(&active, self.dir.join(format!("{}.1", self.filename)))?;
            }
        } else {
            let active = self.dir.join(&self.filename);
            if active.exists() {
                fs::remove_file(&active)?;
            }
        }
        self.file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join(&self.filename))?;
        self.written = 0;
        Ok(())
    }
}

#[derive(Clone)]
pub struct SizeRotatingMakeWriter {
    inner: Arc<Mutex<RotateInner>>,
}

impl SizeRotatingMakeWriter {
    pub fn new(dir: &Path, filename: &str, max_bytes: u64, max_backups: usize) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        let path = dir.join(filename);
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        let written = file.metadata().map(|m| m.len()).unwrap_or(0);
        Ok(Self {
            inner: Arc::new(Mutex::new(RotateInner {
                dir: dir.to_path_buf(),
                filename: filename.to_string(),
                max_bytes: max_bytes.max(1024),
                max_backups,
                file,
                written,
            })),
        })
    }

    pub fn for_app_log(dir: &Path) -> io::Result<Self> {
        Self::new(dir, "app.log", DEFAULT_MAX_BYTES, DEFAULT_BACKUPS)
    }
}

pub struct RotatingGuard {
    inner: Arc<Mutex<RotateInner>>,
}

impl Write for RotatingGuard {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| io::Error::other("log lock poisoned"))?;
        if guard.written > 0 && guard.written + buf.len() as u64 > guard.max_bytes {
            guard.rotate()?;
        }
        let n = guard.file.write(buf)?;
        guard.written += n as u64;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| io::Error::other("log lock poisoned"))?;
        guard.file.flush()
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for SizeRotatingMakeWriter {
    type Writer = RotatingGuard;

    fn make_writer(&'a self) -> Self::Writer {
        RotatingGuard {
            inner: Arc::clone(&self.inner),
        }
    }
}

/// 初始化全局日志（幂等：已初始化时不报错不 panic）。滚动 5MB×5，支持运行时 `set_log_level`。
pub fn init_logging(log_dir: &Path, level: tracing::Level) {
    init_logging_with_filter(log_dir, LevelFilter::from_level(level));
}

fn init_logging_with_filter(log_dir: &Path, level: LevelFilter) {
    if let Err(e) = fs::create_dir_all(log_dir) {
        eprintln!(
            "eui logging: create log dir failed ({}): {e}",
            log_dir.display()
        );
        return;
    }
    let writer = match SizeRotatingMakeWriter::for_app_log(log_dir) {
        Ok(writer) => writer,
        Err(e) => {
            eprintln!(
                "eui logging: open app.log failed ({}): {e}",
                log_dir.display()
            );
            return;
        }
    };
    let filter = filter_for(level);
    let (filter_layer, reload_handle) = reload::Layer::new(filter);
    let result = tracing_subscriber::registry()
        .with(filter_layer)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(writer)
                .with_ansi(false),
        )
        .try_init();
    if result.is_ok() {
        let _ = LEVEL_RELOAD.set(reload_handle);
    }
}

/// 按字符串级别初始化日志（解析失败回退 `warn`，不 panic；对齐 `setting.json.log_level`）。
pub fn init_logging_default(log_dir: &Path, level: &str) {
    let lv = parse_level_filter(level).unwrap_or(LevelFilter::WARN);
    init_logging_with_filter(log_dir, lv);
}

/// 热修改日志级别（如 `"debug"` / `"info"` / `"warn"` / `"error"` / `"off"`）。未初始化或解析失败返回 false。
pub fn set_log_level(level: &str) -> bool {
    let Some(lv) = parse_level_filter(level) else {
        return false;
    };
    let Some(handle) = LEVEL_RELOAD.get() else {
        return false;
    };
    handle.reload(filter_for(lv)).is_ok()
}

/// 显式级别过滤（不读取 `RUST_LOG`，确保界面选择的级别一定生效）。
fn filter_for(level: LevelFilter) -> EnvFilter {
    EnvFilter::builder()
        .with_default_directive(level.into())
        .parse_lossy("")
}

fn parse_level_filter(raw: &str) -> Option<LevelFilter> {
    Some(match raw.trim().to_ascii_lowercase().as_str() {
        "off" => LevelFilter::OFF,
        "error" => LevelFilter::ERROR,
        "warn" => LevelFilter::WARN,
        "info" => LevelFilter::INFO,
        "debug" => LevelFilter::DEBUG,
        "trace" => LevelFilter::TRACE,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing_subscriber::fmt::MakeWriter;

    #[test]
    fn rotates_by_size_and_keeps_backup_count() {
        let dir = std::env::temp_dir().join(format!(
            "eui-logrot-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let maker = SizeRotatingMakeWriter::new(&dir, "app.log", 1024, 5).unwrap();
        for i in 0..160 {
            let mut g = maker.make_writer();
            let line = format!("log line {i:03} 0123456789abcdef0123456789abcdef\n");
            g.write_all(line.as_bytes()).unwrap();
            g.flush().unwrap();
        }
        assert!(dir.join("app.log").exists());
        assert!(dir.join("app.log.1").exists());
        assert!(dir.join("app.log.5").exists());
        assert!(
            !dir.join("app.log.6").exists(),
            "backup count must stay <= 5"
        );
        drop(maker);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn init_is_idempotent_and_non_panicking() {
        let dir = std::env::temp_dir().join(format!("eui-log-{}", std::process::id()));
        init_logging(&dir, tracing::Level::INFO);
        init_logging(&dir, tracing::Level::DEBUG);
        let _ = set_log_level("debug");
        let _ = fs::remove_dir_all(&dir);
    }
}
