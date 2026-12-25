//! 假 `easytier-core` / `easytier-cli` 桩共用配置读取（文件配置隔离，支持测试并发无环境变量竞争）。

#![allow(dead_code)]

use std::path::{Path, PathBuf};

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(default)]
pub struct FakeConfig {
    pub core_mode: String,
    pub rpc_delay_ms: u64,
    pub peer_fail_times: u32,
    pub peer_success_file: Option<String>,
    pub route_file: Option<String>,
    pub proxy_file: Option<String>,
    pub version_text: String,
}

impl Default for FakeConfig {
    fn default() -> Self {
        Self {
            core_mode: "normal".to_string(),
            rpc_delay_ms: 0,
            peer_fail_times: 0,
            peer_success_file: None,
            route_file: None,
            proxy_file: None,
            version_text: "easytier-core 2.7.0-test".to_string(),
        }
    }
}

pub fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config() -> FakeConfig {
    let path = exe_dir().join("fake-config.json");
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn arg_value(args: &[String], names: &[&str]) -> Option<String> {
    for i in 0..args.len() {
        for n in names {
            if args[i] == *n {
                return args.get(i + 1).cloned();
            }
            if let Some(rest) = args[i].strip_prefix(&format!("{n}=")) {
                return Some(rest.to_string());
            }
        }
    }
    None
}
