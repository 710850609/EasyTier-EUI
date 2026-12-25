//! `et_run.json`（对齐 `backend/utils/et_run_info.py`）。

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::atomic::write_atomic;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EtRunInfo {
    pub profile: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rpc_portal: Option<String>,
    #[serde(default)]
    pub autostart: bool,
    #[serde(default)]
    pub use_system_service: bool,
    #[serde(default = "default_log_level")]
    pub log_level: String,
}

fn default_log_level() -> String {
    "error".to_string()
}

impl EtRunInfo {
    pub fn new(profile: impl Into<String>) -> Self {
        Self {
            profile: profile.into(),
            rpc_portal: None,
            autostart: false,
            use_system_service: false,
            log_level: default_log_level(),
        }
    }
}

/// `et_run.json` 顶层：`{ "<profile>.toml": EtRunInfo }`。
pub type EtRunFile = BTreeMap<String, EtRunInfo>;

pub fn load(path: &Path) -> std::io::Result<EtRunFile> {
    if !path.exists() {
        return Ok(BTreeMap::new());
    }
    let bytes = std::fs::read(path)?;
    Ok(serde_json::from_slice(&bytes).unwrap_or_default())
}

pub fn save(path: &Path, data: &EtRunFile) -> std::io::Result<()> {
    let json = serde_json::to_vec_pretty(data)?;
    write_atomic(path, &json)
}
