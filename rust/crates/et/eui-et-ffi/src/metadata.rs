//! FFI 动态库版本与能力元数据（契约 §4）。
//!
//! 布局：`core/<version>/<target-triple>/libeasytier_ffi.*` + 同目录 `.meta.json`
//! 内容 `{version, source, checksum, abi_caps}`。

use std::path::{Path, PathBuf};

use eui_domain::CoreError;
use serde::{Deserialize, Serialize};

use crate::symbols::Capabilities;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FfiLibraryMetadata {
    pub version: String,
    pub source: String,
    /// SHA-256 hex（库文件内容摘要）。
    pub checksum: String,
    pub abi_caps: Vec<String>,
}

impl FfiLibraryMetadata {
    pub fn from_library(
        version: impl Into<String>,
        source: impl Into<String>,
        lib_bytes: &[u8],
        caps: &Capabilities,
    ) -> Self {
        let mut abi_caps = Vec::new();
        if caps.call_json_rpc {
            abi_caps.push("call_json_rpc".to_string());
        }
        if caps.config_server_client {
            abi_caps.push("config_server_client".to_string());
        }
        Self {
            version: version.into(),
            source: source.into(),
            checksum: sha256_hex(lib_bytes),
            abi_caps,
        }
    }
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    let digest = sha2::Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// 契约目录：`core/<version>/<target-triple>`。
pub fn versioned_lib_dir(core_dir: &Path, version: &str, target_triple: &str) -> PathBuf {
    core_dir.join(version).join(target_triple)
}

pub fn metadata_sidecar_path(lib_path: &Path) -> PathBuf {
    let mut s = lib_path.as_os_str().to_os_string();
    s.push(".meta.json");
    PathBuf::from(s)
}

pub fn save_metadata(lib_path: &Path, meta: &FfiLibraryMetadata) -> Result<(), CoreError> {
    let path = metadata_sidecar_path(lib_path);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(meta)
        .map_err(|e| CoreError::FfiCallFailed(format!("serialize metadata: {e}")))?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, bytes)?;
    std::fs::rename(&tmp, &path)?;
    Ok(())
}

pub fn load_metadata(lib_path: &Path) -> Result<FfiLibraryMetadata, CoreError> {
    let bytes = std::fs::read(metadata_sidecar_path(lib_path))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| CoreError::FfiCallFailed(format!("parse metadata: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_roundtrip_and_layout() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("eui-ffi-meta-{}-{nanos}", std::process::id()));
        let d = versioned_lib_dir(&dir, "v2.7.0", "x86_64-pc-windows-msvc");
        assert!(d.ends_with("v2.7.0/x86_64-pc-windows-msvc"));
        std::fs::create_dir_all(&d).unwrap();
        let lib = d.join(if cfg!(windows) {
            "easytier_ffi.dll"
        } else if cfg!(target_os = "macos") {
            "libeasytier_ffi.dylib"
        } else {
            "libeasytier_ffi.so"
        });
        std::fs::write(&lib, b"fake-so-bytes").unwrap();
        let meta = FfiLibraryMetadata::from_library(
            "v2.7.0",
            "official",
            b"fake-so-bytes",
            &Capabilities {
                call_json_rpc: true,
                config_server_client: false,
            },
        );
        assert_eq!(meta.abi_caps, vec!["call_json_rpc".to_string()]);
        assert_eq!(meta.checksum.len(), 64);
        save_metadata(&lib, &meta).unwrap();
        assert_eq!(load_metadata(&lib).unwrap(), meta);
        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-ffi-meta-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
