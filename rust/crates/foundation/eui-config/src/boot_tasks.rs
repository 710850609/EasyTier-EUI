//! `boot_tasks.json`：系统级开机任务固定开关（仅保存内置任务开关，保留未知键）。
//!
//! 文件格式：
//! ```json
//! {"version": 1, "tasks": {"stun": true}}
//! ```
//! 不接受任意命令/可执行路径/STUN 配置 ID；读取与写入使用原子写。

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::atomic::write_atomic;

pub const BOOT_TASKS_VERSION: u32 = 1;
pub const BOOT_TASK_STUN: &str = "stun";

fn default_version() -> u32 {
    BOOT_TASKS_VERSION
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BootTasks {
    #[serde(default = "default_version")]
    pub version: u32,
    #[serde(default)]
    pub tasks: BTreeMap<String, Value>,
    /// 保留未知顶层字段，便于前向兼容。
    #[serde(flatten)]
    pub unknown: BTreeMap<String, Value>,
}

impl Default for BootTasks {
    fn default() -> Self {
        Self {
            version: BOOT_TASKS_VERSION,
            tasks: BTreeMap::new(),
            unknown: BTreeMap::new(),
        }
    }
}

impl BootTasks {
    pub fn load(path: &Path) -> std::io::Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let bytes = std::fs::read(path)?;
        Ok(serde_json::from_slice(&bytes).unwrap_or_default())
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(self)?;
        write_atomic(path, &json)
    }

    pub fn stun_enabled(&self) -> bool {
        self.tasks
            .get(BOOT_TASK_STUN)
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    pub fn set_stun(&mut self, enabled: bool) {
        self.version = BOOT_TASKS_VERSION;
        self.tasks
            .insert(BOOT_TASK_STUN.to_string(), Value::Bool(enabled));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "eui-boot-tasks-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let path = dir.join("data").join("boot_tasks.json");
        (dir, path)
    }

    fn cleanup(dir: &std::path::Path) {
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn defaults_disable_stun_and_use_version_one() {
        let (dir, path) = temp_path("default");
        let tasks = BootTasks::load(&path).unwrap();
        assert_eq!(tasks.version, 1);
        assert!(!tasks.stun_enabled());
        assert!(tasks.tasks.is_empty());
        cleanup(&dir);
    }

    #[test]
    fn save_is_atomic_and_preserves_unknown_keys() {
        let (dir, path) = temp_path("preserve");
        let input = serde_json::json!({
            "version": 1,
            "tasks": {
                "stun": false,
                "future_task": {"enabled": true},
            },
            "future_top": 42
        });
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, serde_json::to_vec(&input).unwrap()).unwrap();

        let mut tasks = BootTasks::load(&path).unwrap();
        assert!(!tasks.stun_enabled());
        tasks.set_stun(true);
        tasks.save(&path).unwrap();

        let saved: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(saved["version"], 1);
        assert_eq!(saved["tasks"]["stun"], true);
        assert_eq!(saved["tasks"]["future_task"]["enabled"], true);
        assert_eq!(saved["future_top"], 42);

        let reloaded = BootTasks::load(&path).unwrap();
        assert!(reloaded.stun_enabled());
        // 原子写入不应遗留临时文件。
        let entries: Vec<_> = std::fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
            .collect();
        assert_eq!(entries, vec!["boot_tasks.json".to_string()]);
        cleanup(&dir);
    }

    #[test]
    fn malformed_file_falls_back_to_defaults() {
        let (dir, path) = temp_path("malformed");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, b"not json").unwrap();
        let tasks = BootTasks::load(&path).unwrap();
        assert_eq!(tasks.version, 1);
        assert!(!tasks.stun_enabled());
        cleanup(&dir);
    }
}
