//! `setting.json`（对齐 `backend/utils/app_settings.py`，保留未知字段）。

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::atomic::write_atomic;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub et_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_level: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peer_source: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled_start_recovery: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub et_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub system_tray_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub https_enabled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webview_debug: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignore_ssl_errors: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_password_salt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_password_hash: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_access_auth: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub access_token_ttl_seconds: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_notify_prerelease: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_notify_stable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_notify_kernel: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub update_notify_app_level: Option<String>,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, serde_json::Value>,
}

impl AppSettings {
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

    /// 读取未知字段（供兼容逻辑用）。
    pub fn get_unknown(&self, key: &str) -> Option<&serde_json::Value> {
        self.unknown.get(key)
    }
}
