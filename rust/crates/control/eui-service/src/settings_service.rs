//! 设置服务（对齐 `backend/actions/settings.py`）。

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use eui_config::settings::AppSettings;
use eui_config::Layout;
use eui_domain::CoreError;
use eui_et::EtFacade;
use eui_http::dispatcher::{ApiError, Lang};
use eui_http::response::Response;
use serde_json::{json, Value};

use crate::auth_service::{truthy, AuthService};
use crate::et_run_info;
use crate::i18n::message;
use crate::zip;

/// 未经打包脚本注入时的回退版本；打包脚本会用统一版本配置生成的完整版本号覆盖。
/// 保持与 `run_configs.BUILD_VERSION` 一致；Android/CI 打包可由 `EUI_BUILD_VERSION` 构建期覆盖。
pub const BUILD_VERSION: &str = "3.0.020701";

/// 当前构建版本号（优先打包脚本注入的 `EUI_BUILD_VERSION`）。
pub fn build_version() -> &'static str {
    match option_env!("EUI_BUILD_VERSION") {
        Some(value) if !value.trim().is_empty() => value.trim(),
        _ => BUILD_VERSION,
    }
}
const DEFAULT_TRIM_APPNAME: &str = "EasyTier-EUI";
const APP_NOTIFY_LEVELS: [&str; 3] = ["off", "stable", "prerelease"];
const DEFAULT_APP_NOTIFY_LEVEL: &str = "prerelease";
const LOG_KEEP_NAMES: [&str; 5] = [
    "app.log",
    "app_kt.log",
    "easytier_py.log",
    "easytier_py_crash.log",
    "easytier_py_stderr.log",
];

/// 进程级 HTTPS 能力开关。桌面壳等纯 HTTP 宿主可关闭，避免 `sys_info` 上报与实际不符。
static HTTPS_RUNTIME_SUPPORTED: AtomicBool = AtomicBool::new(true);

pub fn set_https_runtime_supported(supported: bool) {
    HTTPS_RUNTIME_SUPPORTED.store(supported, Ordering::SeqCst);
}

/// 当前进程/平台是否支持由 EUI 自身提供 HTTPS（桌面纯 HTTP 宿主、飞牛、OpenWrt 均不支持）。
pub fn https_supported_now() -> bool {
    HTTPS_RUNTIME_SUPPORTED.load(Ordering::SeqCst)
        && https_supported(
            eui_platform::env::is_fn_system(),
            eui_platform::env::is_openwrt(),
        )
}

pub struct SettingsService<'a> {
    layout: &'a Layout,
    facade: &'a EtFacade,
    auth: &'a AuthService,
}

impl<'a> SettingsService<'a> {
    pub fn new(layout: &'a Layout, facade: &'a EtFacade, auth: &'a AuthService) -> Self {
        Self {
            layout,
            facade,
            auth,
        }
    }

    fn load_settings(&self) -> AppSettings {
        AppSettings::load(&self.layout.setting_file()).unwrap_or_default()
    }

    fn update_settings<F: FnOnce(&mut AppSettings)>(&self, f: F) -> Result<(), CoreError> {
        let mut settings = self.load_settings();
        f(&mut settings);
        if let Some(parent) = self.layout.setting_file().parent() {
            std::fs::create_dir_all(parent)?;
        }
        settings.save(&self.layout.setting_file())?;
        Ok(())
    }

    /// 对齐 `settings.sys_info`。
    pub fn sys_info(&self, params: &Value, client_ip: &str) -> Value {
        let keys: Option<Vec<String>> = params
            .get("keys")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(|s| {
                s.split(',')
                    .map(|k| k.trim().to_string())
                    .filter(|k| !k.is_empty())
                    .collect()
            });
        let refresh = crate::et_core::refresh_mode(params);

        let settings = self.load_settings();
        let fn_system = eui_platform::env::is_fn_system();
        let https_supported = https_supported_now();

        let mut all = serde_json::Map::new();
        let mut insert = |k: &str, v: Value| {
            all.insert(k.to_string(), v);
        };

        insert("build_version", json!(build_version()));
        insert("install_path", json!(install_path(self.layout)));
        insert("platform", json!(platform_name()));
        insert(
            "for_user",
            json!(
                fn_system
                    && std::env::var("TRIM_APPNAME")
                        .unwrap_or_else(|_| DEFAULT_TRIM_APPNAME.to_string())
                        == "EasyTier-EUI.User"
            ),
        );
        insert("is_docker", json!(eui_platform::env::is_docker()));
        insert(
            "log_level",
            json!(settings
                .log_level
                .clone()
                .unwrap_or_else(|| "warn".to_string())),
        );
        insert("et_version", json!(self.et_version(&settings)));
        insert(
            "et_log_level",
            json!(et_run_info::get_log_level(self.layout)),
        );
        insert(
            "peer_source_list",
            json!(settings
                .peer_source
                .clone()
                .unwrap_or_else(|| vec!["_eui".to_string()])),
        );
        insert(
            "webview_debug",
            json!(settings.webview_debug.unwrap_or(false)),
        );
        insert(
            "ignore_ssl_errors",
            json!(settings.ignore_ssl_errors.unwrap_or(false)),
        );
        insert(
            "system_tray_enabled",
            json!(settings.system_tray_enabled.unwrap_or(true)),
        );
        insert(
            "update_notify_kernel",
            json!(settings.update_notify_kernel.unwrap_or(true)),
        );
        insert(
            "update_notify_app_level",
            json!(app_notify_level(&settings)),
        );
        insert("access_password_enabled", json!(self.auth.is_enabled()));
        insert(
            "local_access_auth",
            json!(self.auth.is_local_auth_enabled()),
        );
        insert("access_token_ttl", json!(self.auth.get_token_ttl()));
        insert("is_local", json!(eui_http::auth::is_local_ip(client_ip)));
        insert("https_available", json!(https_supported));
        insert(
            "https_enabled",
            json!(https_supported && settings.https_enabled.unwrap_or(false)),
        );

        match keys {
            None => Value::Object(all),
            Some(list) => {
                let mut out = serde_json::Map::new();
                for key in list {
                    if key == "release_info" {
                        out.insert(
                            key,
                            crate::et_eui::cached_release_info(self.layout, refresh),
                        );
                    } else if key == "repo_stars" {
                        out.insert(key, crate::et_eui::cached_repo_stars(self.layout, refresh));
                    } else if let Some(v) = all.get(&key) {
                        out.insert(key, v.clone());
                    }
                }
                Value::Object(out)
            }
        }
    }

    fn et_version(&self, settings: &AppSettings) -> String {
        // 对齐 IEasyTierAdapter.get_version：`setting.json.et_version`（Nightly/安装标记）优先，
        // 其次才回退具体 adapter 版本（Process 二进制 / FFI）。FFI 安装成功也会写该字段。
        let ver = settings
            .et_version
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| match self.facade.get_version() {
                Ok(ver) => Some(ver),
                Err(e) => {
                    tracing::error!("获取内核版本失败: {e}");
                    None
                }
            })
            .unwrap_or_default();
        match ver.find('-') {
            Some(idx) if idx > 0 => ver[..idx].to_string(),
            _ => ver,
        }
    }

    pub fn get_log_level(&self) -> String {
        self.load_settings()
            .log_level
            .unwrap_or_else(|| "warn".to_string())
    }

    /// 对齐 `settings.set_log_level`：保存 EUI 应用日志级别（小写）。
    pub fn set_log_level(&self, params: &Value) -> Result<Value, ApiError> {
        let raw = params
            .get("log_level")
            .and_then(|v| v.as_str())
            .unwrap_or("info");
        let upper = raw.to_uppercase();
        let lower = upper.to_lowercase();
        // 运行时热重载 tracing EnvFilter（对齐 log_util.set_log_level），未初始化时静默忽略。
        let reloaded = eui_platform::logging::set_log_level(&lower);
        self.update_settings(|s| s.log_level = Some(lower.clone()))
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        if reloaded {
            tracing::info!("易组网日志级别已设置为 {lower}");
        } else {
            tracing::warn!("易组网日志级别已保存为 {lower}，但当前进程热重载未生效");
        }
        Ok(Value::Null)
    }

    pub fn delete_log(&self, lang: Lang) -> Result<Value, ApiError> {
        let log_path = self.layout.log_dir();
        let mut total_bytes: u64 = 0;
        if log_path.exists() {
            if let Ok(entries) = std::fs::read_dir(&log_path) {
                for entry in entries.flatten() {
                    let path = entry.path();
                    let name = entry.file_name().to_string_lossy().to_string();
                    let Ok(meta) = entry.metadata() else {
                        continue;
                    };
                    if meta.is_dir() {
                        total_bytes += delete_dir_count(&path);
                    } else if meta.is_file() {
                        total_bytes += meta.len();
                        if LOG_KEEP_NAMES.contains(&name.as_str()) {
                            let _ = std::fs::write(&path, "");
                        } else {
                            let _ = std::fs::remove_file(&path);
                        }
                    }
                }
            }
        }
        let msg = if total_bytes == 0 {
            message(lang, "settings.logDeleted", &[])
        } else {
            let size = format_size(total_bytes);
            message(lang, "settings.log_deleted", &[("size", &size)])
        };
        tracing::info!("清理日志完成，共 {total_bytes} 字节");
        Ok(Value::String(msg))
    }

    pub fn download_log(&self, lang: Lang) -> Result<Response, ApiError> {
        let log_path = self.layout.log_dir();
        if !log_path.exists() {
            return Err(ApiError::biz(message(lang, "settings.log_not_found", &[])));
        }
        let download_dir = self.layout.data_dir().join("download");
        if let Err(e) = std::fs::create_dir_all(&download_dir) {
            return Err(ApiError::new(500, e.to_string()));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let zip_name = format!("easytier_eui_logs_{}.zip", format_timestamp(now));
        let zip_path = download_dir.join(&zip_name);
        let entries = zip::collect_files(&log_path);
        if let Err(e) = zip::write_zip_stored(&zip_path, &entries) {
            tracing::warn!("打包日志文件失败: {e}");
            let _ = std::fs::remove_file(&zip_path);
            return Err(ApiError::biz(message(
                lang,
                "settings.log_zip_failed",
                &[("error", &e.to_string())],
            )));
        }
        tracing::info!("已打包日志文件: {}", zip_path.display());
        Ok(Response::download(zip_path, zip_name, "application/zip"))
    }

    pub fn delete_cache(&self, lang: Lang) -> Result<Value, ApiError> {
        let mut total_bytes = delete_dir_count(&self.layout.data_dir().join("download"));
        total_bytes += delete_dir_count(&self.layout.data_dir().join("tasks"));
        let msg = if total_bytes == 0 {
            message(lang, "settings.cache_cleared", &[])
        } else {
            let size = format_size(total_bytes);
            message(lang, "settings.cache_deleted", &[("size", &size)])
        };
        tracing::info!("清理缓存完成，共 {total_bytes} 字节");
        Ok(Value::String(msg))
    }

    pub fn release_eui_config(&self, lang: Lang) -> Result<Value, ApiError> {
        if !eui_config_release_supported(
            eui_platform::env::is_fn_system(),
            eui_platform::env::is_openwrt(),
        ) {
            return Err(ApiError::biz(message(
                lang,
                "settings.current_system_not_support",
                &[],
            )));
        }
        let path = self.layout.base().join("eui.toml");
        let path_str = path.to_string_lossy().to_string();
        if path.exists() {
            tracing::info!("释放 eui.toml 配置跳过（文件已存在）: {path_str}");
            return Ok(Value::String(message(
                lang,
                "settings.eui_config_file_exists",
                &[("path", &path_str)],
            )));
        }
        let content = "[server]\nhost = \"0.0.0.0\"\nport = 5666\n";
        if let Err(e) = std::fs::write(&path, content) {
            return Err(ApiError::new(500, e.to_string()));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o666));
        }
        tracing::info!("已释放 eui.toml 配置: {path_str}");
        Ok(Value::String(message(
            lang,
            "settings.eui_config_released",
            &[("path", &path_str)],
        )))
    }

    pub fn github_mirrors(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let refresh = match params.get("refresh") {
            Some(Value::Bool(b)) => *b,
            Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
            _ => false,
        };
        let mut sources = crate::github_mirror::get_proxy_urls(self.layout, refresh);
        for item in &mut sources {
            let url = item
                .get("url")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if let Some(obj) = item.as_object_mut() {
                obj.insert(
                    "label".to_string(),
                    Value::String(url.replace("https://", "").replace("http://", "")),
                );
            }
        }
        let _ = lang;
        Ok(Value::Array(sources))
    }

    pub fn set_bool_setting(
        &self,
        params: &Value,
        key: &str,
        default: bool,
    ) -> Result<Value, ApiError> {
        let enabled = match params.get("enabled") {
            Some(v) => truthy(v),
            None => default,
        };
        self.update_settings(|s| match key {
            "webview_debug" => s.webview_debug = Some(enabled),
            "ignore_ssl_errors" => s.ignore_ssl_errors = Some(enabled),
            "system_tray_enabled" => s.system_tray_enabled = Some(enabled),
            "update_notify_kernel" => s.update_notify_kernel = Some(enabled),
            _ => {}
        })
        .map_err(|e| ApiError::new(500, e.to_string()))?;
        tracing::info!("更新设置: {key}={enabled}");
        Ok(Value::Null)
    }

    pub fn set_update_notify_app_level(&self, params: &Value) -> Result<Value, ApiError> {
        let raw = match params.get("level") {
            Some(Value::String(s)) => s.to_lowercase(),
            Some(Value::Null) | None => DEFAULT_APP_NOTIFY_LEVEL.to_string(),
            Some(other) => other.to_string().to_lowercase(),
        };
        let level = if APP_NOTIFY_LEVELS.contains(&raw.as_str()) {
            raw
        } else {
            DEFAULT_APP_NOTIFY_LEVEL.to_string()
        };
        self.update_settings(|s| s.update_notify_app_level = Some(level.clone()))
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        tracing::info!("更新应用更新通知级别: {level}");
        Ok(Value::Null)
    }

    pub fn set_https_enabled(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let enabled = match params.get("enabled") {
            Some(v) => truthy(v),
            None => false,
        };
        if !https_supported_now() {
            tracing::warn!("当前平台不支持 HTTPS");
            return Err(ApiError::biz(message(
                lang,
                "settings.current_system_not_support",
                &[],
            )));
        }
        // 先尝试生成证书，成功后再持久化开关，避免生成失败时留下不一致状态（对齐 Python）。
        if enabled {
            let opts = https_cert_options();
            if let Err(error) = eui_http::https_cert::ensure_cert(
                &self.layout.https_cert_file(),
                &self.layout.https_key_file(),
                &opts,
                true,
            ) {
                tracing::error!("生成 HTTPS 自签证书失败: {error}");
                return Err(ApiError::biz(message(
                    lang,
                    "settings.https_cert_failed",
                    &[("error", &error)],
                )));
            }
        }
        self.update_settings(|s| s.https_enabled = Some(enabled))
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        tracing::info!("更新 HTTPS 设置: enabled={enabled}");
        Ok(json!({ "enabled": enabled }))
    }

    pub fn shutdown(&self, lang: Lang) -> Value {
        tracing::info!("收到应用关闭请求");
        json!({
            "status": "success",
            "message": message(lang, "settings.shutting_down", &[]),
        })
    }

    pub fn restart_web(&self, lang: Lang) -> Value {
        tracing::info!("收到重启 Web 服务请求");
        json!({
            "status": "success",
            "message": message(lang, "settings.restarting", &[]),
        })
    }
}

/// 收集 HTTPS 自签证书参数（对齐 Python `https_cert._collect_domains/_collect_ips`）。
pub fn https_cert_options() -> eui_http::https_cert::CertOptions {
    let mut opts = eui_http::https_cert::CertOptions::default();
    if eui_platform::env::is_fn_system() || eui_platform::env::is_docker() {
        for domain in ["*.fnos.net", "*.5ddd.com", "office.app.5ddd.com"] {
            opts.domains.push(domain.to_string());
        }
    }
    let mut ips: Vec<[u8; 4]> = vec![[127, 0, 0, 1]];
    for item in eui_platform::net::lan_ips() {
        if let Ok(v4) = item.ip.parse::<std::net::Ipv4Addr>() {
            let octets = v4.octets();
            if !ips.contains(&octets) {
                ips.push(octets);
            }
        }
    }
    ips.sort();
    opts.ips = ips;
    opts
}

fn app_notify_level(settings: &AppSettings) -> String {
    if let Some(level) = settings.update_notify_app_level.as_deref() {
        if APP_NOTIFY_LEVELS.contains(&level) {
            return level.to_string();
        }
    }
    if !settings.update_notify_stable.unwrap_or(true) {
        return "off".to_string();
    }
    if settings.update_notify_prerelease.unwrap_or(true) {
        "prerelease".to_string()
    } else {
        "stable".to_string()
    }
}

fn platform_name() -> &'static str {
    platform_name_for(
        eui_platform::env::is_fn_system(),
        eui_platform::env::is_android(),
        eui_platform::env::is_openwrt(),
    )
}

fn platform_name_for(fn_system: bool, android: bool, openwrt: bool) -> &'static str {
    if fn_system {
        "trim"
    } else if android {
        "android"
    } else if openwrt {
        "openwrt"
    } else if cfg!(target_os = "windows") {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else if cfg!(target_os = "linux") {
        "linux"
    } else {
        std::env::consts::OS
    }
}

fn https_supported(fn_system: bool, openwrt: bool) -> bool {
    !fn_system && !openwrt
}

fn eui_config_release_supported(fn_system: bool, openwrt: bool) -> bool {
    !fn_system && !openwrt
}

fn install_path(layout: &Layout) -> String {
    let log_dir = layout.log_dir();
    let parent = log_dir.parent().unwrap_or_else(|| Path::new("."));
    std::path::absolute(parent)
        .or_else(|_| std::fs::canonicalize(parent))
        .unwrap_or_else(|_| parent.to_path_buf())
        .to_string_lossy()
        .to_string()
}

fn format_size(bytes: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut idx = 0;
    while value >= 1024.0 && idx < units.len() - 1 {
        value /= 1024.0;
        idx += 1;
    }
    format!("{value:.2} {}", units[idx])
}

/// 递归统计普通文件字节数后删除目录（对齐 `_delete_dir`）。
fn delete_dir_count(path: &Path) -> u64 {
    let mut total = 0;
    if path.exists() {
        total = dir_file_bytes(path);
        let _ = std::fs::remove_dir_all(path);
    }
    total
}

fn dir_file_bytes(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0;
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            total += dir_file_bytes(&entry.path());
        } else if meta.is_file() {
            total += meta.len();
        }
    }
    total
}

/// Unix 秒 → `YYYYmmdd_HHMMSS`（UTC，供日志压缩包命名）。
fn format_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3600;
    let minute = (rem % 3600) / 60;
    let second = rem % 60;

    // Howard Hinnant civil_from_days 算法。
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}{month:02}{d:02}_{hour:02}{minute:02}{second:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamp_format() {
        assert_eq!(format_timestamp(0), "19700101_000000");
        assert_eq!(format_timestamp(1_700_000_000), "20231114_221320");
    }

    #[test]
    fn size_format() {
        assert_eq!(format_size(0), "0.00 B");
        assert_eq!(format_size(1024), "1.00 KB");
        assert_eq!(format_size(1536), "1.50 KB");
    }

    #[test]
    fn app_notify_level_compat() {
        let mut s = AppSettings::default();
        assert_eq!(app_notify_level(&s), "prerelease");
        s.update_notify_stable = Some(false);
        assert_eq!(app_notify_level(&s), "off");
        s.update_notify_stable = Some(true);
        s.update_notify_prerelease = Some(false);
        assert_eq!(app_notify_level(&s), "stable");
        s.update_notify_app_level = Some("bogus".into());
        assert_eq!(app_notify_level(&s), "stable");
        s.update_notify_app_level = Some("stable".into());
        assert_eq!(app_notify_level(&s), "stable");
    }

    #[test]
    fn platform_name_precedence() {
        assert_eq!(platform_name_for(true, true, true), "trim");
        assert_eq!(platform_name_for(false, true, true), "android");
        assert_eq!(platform_name_for(false, false, true), "openwrt");
        let expected_os = if cfg!(target_os = "windows") {
            "win32"
        } else if cfg!(target_os = "macos") {
            "darwin"
        } else if cfg!(target_os = "linux") {
            "linux"
        } else {
            std::env::consts::OS
        };
        assert_eq!(platform_name_for(false, false, false), expected_os);
    }

    #[test]
    fn capability_matrix_matches_platform_policy() {
        assert!(!https_supported(true, false));
        assert!(!https_supported(false, true));
        assert!(https_supported(false, false));

        assert!(!eui_config_release_supported(true, false));
        assert!(!eui_config_release_supported(false, true));
        assert!(eui_config_release_supported(false, false));
    }
}
