//! `et_run.json` 读写助手（对齐 `backend/utils/et_run_info.py`）。

use eui_config::et_run::{self, EtRunFile, EtRunInfo};
use eui_config::Layout;
use eui_domain::CoreError;

pub fn load(layout: &Layout) -> EtRunFile {
    let path = layout.et_run_file();
    match et_run::load(&path) {
        Ok(data) => {
            tracing::debug!("加载元数据: {} 条记录", data.len());
            data
        }
        Err(e) => {
            tracing::error!("加载元数据异常 {}: {e}", path.display());
            EtRunFile::default()
        }
    }
}

fn save_file(layout: &Layout, data: &EtRunFile) -> Result<(), CoreError> {
    if let Some(parent) = layout.et_run_file().parent() {
        std::fs::create_dir_all(parent)?;
    }
    et_run::save(&layout.et_run_file(), data)?;
    Ok(())
}

/// 只读读取元数据；配置存在但元数据缺失时返回默认记录，不产生写盘副作用。
pub fn get(layout: &Layout, profile: &str) -> Option<EtRunInfo> {
    if profile.is_empty() {
        return None;
    }
    let data = load(layout);
    if let Some(info) = data.get(profile) {
        return Some(info.clone());
    }
    if layout.et_config_file(profile).exists() {
        tracing::debug!("元数据不存在，返回默认数据：{profile}");
        return Some(EtRunInfo::new(profile));
    }
    None
}

/// 对齐 `et_run_info.save`：`None` 表示保留原值；新记录使用默认值。
pub fn save(
    layout: &Layout,
    profile: &str,
    rpc_portal: Option<String>,
    autostart: Option<bool>,
    use_system_service: Option<bool>,
    log_level: Option<&str>,
) -> Result<(), CoreError> {
    if profile.is_empty() {
        return Err(CoreError::ProfileInvalid(
            "profile cannot be None for save".into(),
        ));
    }
    let mut data = load(layout);
    match data.get_mut(profile) {
        Some(info) => {
            if let Some(p) = rpc_portal {
                info.rpc_portal = Some(p);
            }
            if let Some(a) = autostart {
                info.autostart = a;
            }
            if let Some(u) = use_system_service {
                info.use_system_service = u;
            }
            if let Some(l) = log_level {
                info.log_level = l.to_string();
            }
        }
        None => {
            let mut info = EtRunInfo::new(profile);
            info.rpc_portal = rpc_portal;
            info.autostart = autostart.unwrap_or(false);
            info.use_system_service = use_system_service.unwrap_or(false);
            if let Some(l) = log_level {
                info.log_level = l.to_string();
            }
            data.insert(profile.to_string(), info);
        }
    }
    save_file(layout, &data)
}

/// 完整覆盖保存一条记录（用于 auto_start 等需要同时更新多字段的场景）。
pub fn put(layout: &Layout, info: EtRunInfo) -> Result<(), CoreError> {
    let mut data = load(layout);
    data.insert(info.profile.clone(), info);
    save_file(layout, &data)
}

pub fn remove(layout: &Layout, profile: &str) {
    if profile.is_empty() {
        return;
    }
    let mut data = load(layout);
    if data.remove(profile).is_some() {
        let _ = save_file(layout, &data);
    }
}

pub fn get_all(layout: &Layout) -> EtRunFile {
    load(layout)
}

pub fn get_log_level(layout: &Layout) -> String {
    let data = load(layout);
    data.values()
        .next()
        .map(|info| {
            if info.log_level.is_empty() {
                "error".to_string()
            } else {
                info.log_level.clone()
            }
        })
        .unwrap_or_else(|| "error".to_string())
}

pub fn set_log_level(layout: &Layout, level: &str) {
    let mut data = load(layout);
    for info in data.values_mut() {
        info.log_level = level.to_string();
    }
    if let Err(e) = save_file(layout, &data) {
        tracing::error!("保存内核日志级别元数据失败: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_missing_metadata_is_read_only() {
        let dir = std::env::temp_dir().join(format!(
            "eui-etrun-readonly-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let layout = Layout::new(dir.clone());
        let profile = "demo.toml";
        std::fs::write(layout.et_config_file(profile), "instance_name = \"demo\"\n").unwrap();

        let info = get(&layout, profile).expect("existing config should yield default info");
        assert!(!info.autostart);
        assert!(
            !layout.et_run_file().exists(),
            "reading metadata must not create et_run.json"
        );

        let safe = dir.parent() == Some(std::env::temp_dir().as_path())
            && dir
                .file_name()
                .and_then(|s| s.to_str())
                .map(|s| s.starts_with("eui-etrun-readonly-"))
                .unwrap_or(false);
        if safe {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
