//! Android App 下载信息（对齐 `backend/actions/et_app.py`）。

use eui_config::Layout;
use eui_et::EtFacade;
use eui_http::dispatcher::{ApiError, Lang};
use serde_json::{json, Value};
use std::sync::Arc;

use crate::download::apply_download_proxy_with_layout;
use crate::et_core::EtCoreService;
use crate::i18n::message;

pub struct EtAppService {
    layout: Layout,
    facade: Arc<EtFacade>,
}

impl EtAppService {
    pub fn new(layout: &Layout, facade: &Arc<EtFacade>) -> Self {
        Self {
            layout: layout.clone(),
            facade: facade.clone(),
        }
    }

    pub fn get_app_info(&self, lang: Lang) -> Value {
        let _ = lang;
        let core = EtCoreService::new(&self.layout, &self.facade);
        let info = core.get_release_info(&json!({ "refresh": "true" }));
        let mut release_ver = Value::String(String::new());
        let mut prerelease_ver = Value::String(String::new());
        let mut got_release = false;
        let mut got_prerelease = false;
        if let Some(versions) = info.get("versions").and_then(|v| v.as_array()) {
            for ver in versions {
                if got_prerelease && got_release {
                    break;
                }
                let is_pre = ver
                    .get("prerelease")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if !is_pre && !got_release {
                    release_ver = ver.get("version").cloned().unwrap_or(Value::Null);
                    got_release = true;
                    continue;
                }
                if is_pre && !got_prerelease {
                    prerelease_ver = ver.get("version").cloned().unwrap_or(Value::Null);
                    got_prerelease = true;
                    continue;
                }
            }
        }
        json!({
            "release": { "version": release_ver },
            "prerelease": { "version": prerelease_ver },
        })
    }

    pub fn get_download_url(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let arch = not_empty(params, "arch")
            .ok_or_else(|| ApiError::biz(message(lang, "validate.arch_required", &[])))?;
        let kind = not_empty(params, "type")
            .ok_or_else(|| ApiError::biz(message(lang, "validate.type_required", &[])))?;
        let used_proxy = bool_param(params, "used_proxy_url", false);
        let prerelease_str = not_empty(params, "prerelease")
            .ok_or_else(|| ApiError::biz(message(lang, "validate.prerelease_required", &[])))?;
        let prerelease = prerelease_str.eq_ignore_ascii_case("true");

        let core = EtCoreService::new(&self.layout, &self.facade);
        let info = core.get_release_info(&json!({}));
        let platform_arch = format!("{arch}-{kind}");
        let mut download_url = Value::String(String::new());
        if let Some(versions) = info.get("versions").and_then(|v| v.as_array()) {
            for ver in versions {
                let is_pre = ver
                    .get("prerelease")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if is_pre == prerelease {
                    download_url = ver
                        .get("assets")
                        .and_then(|a| a.get(&platform_arch))
                        .and_then(|a| a.get("download_url"))
                        .cloned()
                        .unwrap_or(Value::Null);
                    break;
                }
            }
        }
        if download_url.as_str().map(|s| s.is_empty()).unwrap_or(true) {
            return Err(ApiError::biz(message(
                lang,
                "download.platform_arch_not_found",
                &[("arch", &arch), ("type", &kind)],
            )));
        }
        if used_proxy {
            let url = download_url.as_str().unwrap_or("");
            Ok(Value::String(apply_download_proxy_with_layout(
                &self.layout,
                url,
            )))
        } else {
            Ok(download_url)
        }
    }
}

fn not_empty(params: &Value, key: &str) -> Option<String> {
    let v = params.get(key)?;
    match v {
        Value::String(s) if !s.trim().is_empty() => Some(s.clone()),
        Value::Bool(_) | Value::Number(_) => Some(match v {
            Value::String(s) => s.clone(),
            Value::Bool(b) => {
                if *b {
                    "true".into()
                } else {
                    "false".into()
                }
            }
            other => other.to_string(),
        }),
        Value::Array(a) if !a.is_empty() => Some(v.to_string()),
        _ => None,
    }
}

fn bool_param(params: &Value, key: &str, default: bool) -> bool {
    match params.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => default,
    }
}
