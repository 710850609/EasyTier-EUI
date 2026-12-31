//! Windows manager-pro 打包下载（对齐 `backend/actions/windows.py`）。

use std::path::{Path, PathBuf};
use std::sync::Arc;

use eui_config::Layout;
use eui_http::dispatcher::{ApiError, Lang};
use eui_http::download::mime_for;
use eui_http::response::Response;
use serde_json::{json, Value};

use crate::config::ConfigService;
use crate::download::{self, download_release_file_with_layout, get_api_with_layout, DownloadTask};
use crate::et_core::now_ms;
use crate::et_eui::copy_tree;
use crate::i18n::message;
use crate::zip;

pub struct WindowsService {
    layout: Layout,
}

impl WindowsService {
    pub fn new(layout: &Layout) -> Self {
        Self {
            layout: layout.clone(),
        }
    }

    pub fn download_mgr_pro(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let profile = params
            .get("profile")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let task = Arc::new(DownloadTask::new(&self.layout, lang));
        task.update_progress(0, Some(&message(lang, "download.init_task", &[])));
        let layout = self.layout.clone();
        let download_id = task.download_id();
        task.start(move |t, lang| {
            if let Err(err) = do_download_mgr_pro(&layout, t, &profile, lang) {
                t.set_error(&err);
            }
        });
        Ok(json!({ "download_id": download_id }))
    }

    pub fn get_download_mgr_pro_progress(
        &self,
        params: &Value,
        lang: Lang,
    ) -> Result<Value, ApiError> {
        let id = params
            .get("download_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if id.is_empty() {
            return Err(ApiError::new(
                500,
                message(lang, "download.id_required", &[]),
            ));
        }
        match download::download_state(&self.layout, id) {
            Ok(Some(state)) => {
                let mut value = download::download_state_to_json(&state);
                if let Some(obj) = value.as_object_mut() {
                    obj.remove("file_path");
                    obj.remove("file_name");
                }
                Ok(value)
            }
            _ => Err(ApiError::new(
                500,
                message(lang, "download.task_not_found", &[]),
            )),
        }
    }

    pub fn download_mgr_pro_result(
        &self,
        params: &Value,
        lang: Lang,
    ) -> Result<Response, ApiError> {
        let id = params
            .get("download_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if id.is_empty() {
            return Err(ApiError::new(
                500,
                message(lang, "download.id_required", &[]),
            ));
        }
        let state = match download::download_state(&self.layout, id) {
            Ok(Some(s)) => s,
            _ => {
                return Err(ApiError::new(
                    500,
                    message(lang, "download.task_not_found", &[]),
                ))
            }
        };
        if state.base.status == 0 {
            return Err(ApiError::new(
                500,
                message(lang, "download.not_completed", &[]),
            ));
        }
        if state.base.status == 2 {
            return Err(ApiError::new(500, message(lang, "download.failed", &[])));
        }
        let Some(file_path) = state.file_path else {
            return Err(ApiError::new(
                500,
                message(lang, "download.file_not_found", &[]),
            ));
        };
        let path = PathBuf::from(&file_path);
        if file_path.is_empty() || !path.exists() {
            return Err(ApiError::new(
                500,
                message(lang, "download.file_not_found", &[]),
            ));
        }
        let name = state.file_name.unwrap_or_else(|| {
            path.file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default()
        });
        let mime = mime_for(&name).to_string();
        Ok(Response::download(path, name, mime))
    }
}

fn latest_tag_version(layout: &Layout, api_url: &str) -> Result<String, String> {
    let data = get_api_with_layout(layout, api_url)?;
    let tag = data.get("tag_name").and_then(|v| v.as_str()).unwrap_or("");
    find_semver(tag).ok_or_else(|| format!("无法解析版本号: {tag}"))
}

fn find_semver(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    for start in 0..chars.len() {
        if !chars[start].is_ascii_digit() {
            continue;
        }
        let mut idx = start;
        let mut dots = 0;
        while idx < chars.len() {
            if chars[idx] == '.' {
                dots += 1;
                idx += 1;
            } else if chars[idx].is_ascii_digit() {
                idx += 1;
            } else {
                break;
            }
        }
        if dots == 2 {
            return Some(chars[start..idx].iter().collect());
        }
    }
    None
}

fn do_download_mgr_pro(
    layout: &Layout,
    task: &DownloadTask,
    profile: &str,
    lang: Lang,
) -> Result<(), String> {
    let download_dir = layout.download_dir();
    task.update_progress(5, Some(&message(lang, "download.fetching_version", &[])));
    let mut et_version = latest_tag_version(
        layout,
        "https://api.github.com/repos/EasyTier/EasyTier/releases/latest",
    )?;
    if et_version.as_str() < "2.5.0" {
        tracing::debug!("最新release小于 2.5.0, 使用 2.5.0");
        et_version = "2.5.0".to_string();
    }
    task.update_progress(
        10,
        Some(&format!(
            "{} ({et_version})",
            message(lang, "download.preparing", &[])
        )),
    );

    // `et_util.get_package_name('windows', 'x86_64', ver)` 文件名与 URL 均带 `v` 前缀。
    let pkg_name = format!("easytier-windows-x86_64-v{et_version}.zip");
    let et_package = download_dir.join(&pkg_name);
    if et_package.exists() {
        tracing::debug!("已存在缓存:{}", et_package.display());
    } else {
        tracing::debug!("不存在缓存，开始下载 {}", et_package.display());
        let url = format!(
            "https://github.com/EasyTier/EasyTier/releases/download/v{et_version}/{pkg_name}"
        );
        let core_desc = message(lang, "download.downloading_core", &[]);
        let et_ver_clone = et_version.clone();
        download_release_file_with_layout(layout, &url, &et_package, &pkg_name, |p, d| {
            let mapped = 10 + (p as f32 * 0.40) as i32;
            let detail = if d.is_empty() {
                format!("{p}")
            } else {
                d.to_string()
            };
            task.update_progress(
                mapped,
                Some(&format!("{core_desc} {et_ver_clone}({detail})")),
            );
        })?;
        tracing::debug!("已下载： {}", et_package.display());
    }

    task.update_progress(
        50,
        Some(&format!(
            "{} - EasyTier Manager",
            message(lang, "download.fetching_version", &[])
        )),
    );
    let mgr_version = latest_tag_version(
        layout,
        "https://api.github.com/repos/EasyTier/easytier-manager/releases/latest",
    )?;
    task.update_progress(
        55,
        Some(&format!(
            "{} ({mgr_version})",
            message(lang, "download.preparing", &[])
        )),
    );

    let mgr_name = format!("easytier-manager-pro-v{mgr_version}.zip");
    let mgr_package = download_dir.join(&mgr_name);
    if mgr_package.exists() {
        tracing::debug!("已存在缓存:{}", mgr_package.display());
    } else {
        tracing::debug!("不存在缓存，开始下载 {}", mgr_package.display());
        let url = format!(
            "https://github.com/EasyTier/easytier-manager/releases/download/v{mgr_version}/easytier-manager-pro.zip"
        );
        let mgr_desc = message(lang, "download.downloading_manager", &[]);
        let mgr_ver_clone = mgr_version.clone();
        download_release_file_with_layout(layout, &url, &mgr_package, &mgr_name, |p, d| {
            let mapped = 55 + (p as f32 * 0.35) as i32;
            let detail = if d.is_empty() {
                format!("{p}")
            } else {
                d.to_string()
            };
            task.update_progress(
                mapped,
                Some(&format!("{mgr_desc} {mgr_ver_clone}({detail})")),
            );
        })?;
        tracing::debug!("已下载： {}", mgr_package.display());
    }

    task.update_progress(90, Some(&message(lang, "download.merging_package", &[])));
    let temp_dir = layout.download_temp_dir();
    let output_file = temp_dir.join(format!(
        "easytier-manager-pro-v{mgr_version}-v{et_version}.zip"
    ));
    merge_mgr_package(layout, profile, &et_package, &mgr_package, &output_file)?;
    task.update_progress(95, Some(&message(lang, "download.preparing", &[])));
    let final_name = output_file
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or(mgr_name);
    task.set_completed(&output_file.to_string_lossy(), &final_name);
    Ok(())
}

fn merge_mgr_package(
    layout: &Layout,
    profile: &str,
    et_package: &Path,
    mgr_package: &Path,
    output_file: &Path,
) -> Result<(), String> {
    let unzip_temp_dir = layout
        .download_temp_dir()
        .join(format!("{}", now_ms() / 1000));
    let _ = std::fs::remove_dir_all(&unzip_temp_dir);
    tracing::info!(
        "解压: {} -> {}",
        mgr_package.display(),
        unzip_temp_dir.display()
    );
    zip::extract_zip(mgr_package, &unzip_temp_dir).map_err(|e| e.to_string())?;
    tracing::info!(
        "解压: {} -> {}",
        et_package.display(),
        unzip_temp_dir.display()
    );
    zip::extract_zip(et_package, &unzip_temp_dir).map_err(|e| e.to_string())?;
    tracing::info!(
        "移动: {}/easytier-windows-x86_64  ->  {}/resource",
        unzip_temp_dir.display(),
        unzip_temp_dir.display()
    );
    copy_tree(
        &unzip_temp_dir.join("easytier-windows-x86_64"),
        &unzip_temp_dir.join("resource"),
    )?;
    if !profile.is_empty() {
        tracing::info!("内置配置文件：{profile}");
        let cfg = ConfigService::new(layout);
        let tmp_copy = cfg.share_config_path(profile).map_err(|e| e.to_string())?;
        let target = unzip_temp_dir.join("config").join(profile);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        tracing::info!("复制: {}  ->  {}", tmp_copy.display(), target.display());
        std::fs::copy(&tmp_copy, &target).map_err(|e| e.to_string())?;
    } else {
        tracing::info!("未指定profile，不内置配置文件");
    }
    tracing::info!("开始打包: {}", output_file.display());
    let entries = zip::collect_files(&unzip_temp_dir);
    zip::write_zip_deflated(output_file, &entries).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&unzip_temp_dir);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parse() {
        assert_eq!(find_semver("v2.6.4").as_deref(), Some("2.6.4"));
        assert_eq!(find_semver("release-1.2.3-beta").as_deref(), Some("1.2.3"));
        assert_eq!(find_semver("nope"), None);
    }
}
