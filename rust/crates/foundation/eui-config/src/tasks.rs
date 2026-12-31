//! 任务状态文件（对齐 `backend/utils/async_task.py`）。

use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::atomic::write_atomic;

pub const STATUS_RUNNING: i32 = 0;
pub const STATUS_SUCCESS: i32 = 1;
pub const STATUS_FAILED: i32 = 2;

/// 任务状态：`status` 0=运行中 1=成功 2=失败。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskState {
    pub task_id: String,
    pub total_progress: i32,
    pub current_progress: i32,
    pub description: String,
    pub status: i32,
    /// Rust 后台 worker 进程/线程所属 PID（可选，用于中断任务恢复；兼容旧任务文件）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker_pid: Option<u32>,
}

/// `DownloadTask` 落盘结构（对齐 `async_task.DownloadTask._build_save_data`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DownloadTaskState {
    #[serde(flatten)]
    pub base: TaskState,
    pub download_id: String,
    pub file_path: Option<String>,
    pub file_name: Option<String>,
}

/// `UpdateTask` 落盘结构（对齐 `async_task.UpdateTask._build_save_data`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTaskState {
    #[serde(flatten)]
    pub base: TaskState,
    pub update_id: String,
    pub update_version: String,
    pub file_path: Option<String>,
}

/// `InstallCoreTask` 落盘结构（对齐 `async_task.InstallCoreTask._build_save_data`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallCoreTaskState {
    #[serde(flatten)]
    pub base: TaskState,
    pub install_id: String,
}

pub fn load(path: &Path) -> std::io::Result<Option<TaskState>> {
    load_typed(path)
}

pub fn save(path: &Path, task: &TaskState) -> std::io::Result<()> {
    save_typed(path, task)
}

pub fn load_download(path: &Path) -> std::io::Result<Option<DownloadTaskState>> {
    load_typed(path)
}

pub fn save_download(path: &Path, task: &DownloadTaskState) -> std::io::Result<()> {
    save_typed(path, task)
}

pub fn load_update(path: &Path) -> std::io::Result<Option<UpdateTaskState>> {
    load_typed(path)
}

pub fn save_update(path: &Path, task: &UpdateTaskState) -> std::io::Result<()> {
    save_typed(path, task)
}

pub fn load_install_core(path: &Path) -> std::io::Result<Option<InstallCoreTaskState>> {
    load_typed(path)
}

pub fn save_install_core(path: &Path, task: &InstallCoreTaskState) -> std::io::Result<()> {
    save_typed(path, task)
}

fn load_typed<T: DeserializeOwned>(path: &Path) -> std::io::Result<Option<T>> {
    if !path.exists() {
        return Ok(None);
    }
    let bytes = std::fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    Ok(serde_json::from_str(trimmed).ok())
}

fn save_typed<T: Serialize>(path: &Path, task: &T) -> std::io::Result<()> {
    let json = serde_json::to_vec(task)?;
    write_atomic(path, &json)
}
