//! TOML 读写（`toml_edit` 保留注释/空行/未知字段，对齐 `tomlkit`）。

use std::path::Path;

use toml_edit::DocumentMut;

pub fn read(path: &Path) -> std::io::Result<DocumentMut> {
    let s = std::fs::read_to_string(path)?;
    Ok(s.parse::<DocumentMut>().unwrap_or_default())
}

pub fn write(path: &Path, doc: &DocumentMut) -> std::io::Result<()> {
    crate::atomic::write_atomic(path, doc.to_string().as_bytes())
}
