//! P0 action 路由（对齐 `backend/actions/*.py` + `backend/http_dispatcher/dispatcher.py`）。
//!
//! `ActionRouter` 实现 `eui_http::ApiHandler`，把 `{module}.{function}` 派发到
//! 业务服务层，统一处理参数校验、错误文案与响应头（`Set-Cookie` 等）。

use std::sync::Arc;

use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use eui_et::models::{LogLevel, LogQuery, PeerQuery};
use eui_et::EtFacade;
use eui_http::dispatcher::{ApiError, ApiHandler, ApiRequest, AuthState, Lang};
use eui_http::response::Response;
use serde_json::{json, Map, Value};

use crate::auth_service::{truthy, AuthService};
use crate::config::{ConfigService, ParseTomlError};
use crate::et_run_info;
use crate::i18n::message;
use crate::monitor::MonitorService;
use crate::service::InstanceService;
use crate::settings_service::SettingsService;

/// `settings.restart_web` 重启用回调类型。
type RestartHook = Arc<dyn Fn() + Send + Sync>;
/// 设置变更回调类型（key + params）。
type SettingsHook = Arc<dyn Fn(&str, &Value) + Send + Sync>;

pub struct ActionRouter {
    layout: Layout,
    facade: Arc<EtFacade>,
    auth: AuthService,
    restart_hook: Option<RestartHook>,
    settings_hook: Option<SettingsHook>,
}

impl ActionRouter {
    pub fn new(layout: Layout, facade: EtFacade) -> Self {
        Self::from_arc(layout, Arc::new(facade))
    }

    /// 共享已有 `EtFacade`（Android 单例 facade 场景）。
    pub fn from_arc(layout: Layout, facade: Arc<EtFacade>) -> Self {
        let auth = AuthService::new(layout.clone());
        Self {
            layout,
            facade,
            auth,
            restart_hook: None,
            settings_hook: None,
        }
    }

    /// 注入 `settings.restart_web` 后的重启回调（Android 同端口重建 HTTP/HTTPS 监听）。
    pub fn with_restart_hook(mut self, hook: RestartHook) -> Self {
        self.restart_hook = Some(hook);
        self
    }

    /// 注入设置变更回调（Android 同步 Kotlin log/WebView/SSL 配置）。
    pub fn with_settings_hook(mut self, hook: SettingsHook) -> Self {
        self.settings_hook = Some(hook);
        self
    }

    fn call_settings_hook(&self, key: &str, params: &Value) {
        if let Some(hook) = &self.settings_hook {
            hook(key, params);
        }
    }

    fn reconcile_openwrt(&self) {
        let svc = InstanceService::new(&self.layout, &self.facade);
        let outcome = crate::openwrt::reconcile_for_instances(&svc);
        if let Some(err) = outcome.error {
            tracing::warn!("OpenWrt 网络集成 reconcile 失败: {err}");
        }
    }
}

impl ApiHandler for ActionRouter {
    fn handle(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        match req.module.as_str() {
            "auth" => self.handle_auth(req),
            "configs" => self.handle_configs(req),
            "monitor" => self.handle_monitor(req),
            "services" => self.handle_services(req),
            "settings" => self.handle_settings(req),
            "et_core" => self.handle_et_core(req),
            "peers" => self.handle_peers(req),
            "et_app" => self.handle_et_app(req),
            "et_eui" => self.handle_et_eui(req),
            "windows" => self.handle_windows(req),
            "stun" => self.handle_stun(req),
            "openwrt" => self.handle_openwrt(req),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn auth_state(&self) -> AuthState {
        self.auth.auth_state()
    }

    fn verify_download_token(&self, token: &str) -> bool {
        self.auth.verify_download_token(token)
    }

    fn message(&self, lang: Lang, key: &str, args: &[(&str, &str)]) -> String {
        message(lang, key, args)
    }
}

impl ActionRouter {
    fn handle_auth(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        match req.function.as_str() {
            "login" => {
                let (data, headers) = self.auth.login(&req.params, &req.client_ip, req.lang)?;
                Ok(ok_with_headers(data, headers))
            }
            "set_password" => {
                let (data, headers) =
                    self.auth
                        .set_password_action(&req.params, &req.client_ip, req.lang)?;
                Ok(ok_with_headers(data, headers))
            }
            "set_local_access_auth" => {
                let data = self.auth.set_local_access_auth(&req.params, req.lang)?;
                Ok(ok(data))
            }
            "set_token_ttl" => {
                let data = self.auth.set_token_ttl(&req.params)?;
                Ok(ok(data))
            }
            "reset_password" => {
                let data = self.auth.reset_password(req.lang)?;
                Ok(ok(data))
            }
            "get_download_token" => {
                let token = self.auth.issue_download_token().map_err(server_error)?;
                Ok(ok(json!({ "token": token })))
            }
            "status" => Ok(ok(self.auth.status(&req.client_ip))),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_configs(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let cfg = ConfigService::new(&self.layout);
        let svc = InstanceService::new(&self.layout, &self.facade);
        match req.function.as_str() {
            "list_config_files" => {
                let entries = cfg.list_config_entries().map_err(server_error)?;
                Ok(ok(serde_json::to_value(entries).unwrap_or(Value::Null)))
            }
            "list_config_status" => {
                let entries = cfg.list_config_entries().map_err(server_error)?;
                let mut out = Vec::with_capacity(entries.len());
                for entry in entries {
                    let mut value =
                        serde_json::to_value(&entry).unwrap_or_else(|_| Value::Object(Map::new()));
                    if let Some(obj) = value.as_object_mut() {
                        obj.insert(
                            "running".to_string(),
                            Value::Bool(svc.status_by_profile(&entry.profile)),
                        );
                    }
                    out.push(value);
                }
                Ok(ok(Value::Array(out)))
            }
            "get" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let profile = check_profile(&self.layout, &profile, false, req.lang)?;
                let path = self.layout.et_config_file(&profile);
                if path.exists() {
                    let id = InstanceId::from_profile(&profile).map_err(server_error)?;
                    let value = cfg.get_value(&id).map_err(server_error)?;
                    Ok(ok(value))
                } else {
                    Ok(ok(json!({})))
                }
            }
            "get_toml" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let profile = check_profile(&self.layout, &profile, true, req.lang)?;
                let path = self.layout.et_config_file(&profile);
                let raw = std::fs::read_to_string(&path).map_err(server_error)?;
                Ok(ok(Value::String(normalize_universal_newlines(raw))))
            }
            "save" => self.configs_save(req),
            "save_toml" => self.configs_save_toml(req),
            "delete" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let profile = check_profile(&self.layout, &profile, true, req.lang)?;
                let id = InstanceId::from_profile(&profile).map_err(server_error)?;
                if svc.status_by_profile(&profile) {
                    tracing::info!("{profile} 配置运行中，停止服务...");
                    svc.stop(&id).map_err(server_error)?;
                }
                let autostart = et_run_info::get(&self.layout, &profile)
                    .map(|info| info.autostart)
                    .unwrap_or(false);
                if autostart {
                    svc.auto_start(&profile, false).map_err(server_error)?;
                }
                let path = self.layout.et_config_file(&profile);
                if path.exists() {
                    std::fs::remove_file(&path).map_err(server_error)?;
                }
                let rollback = crate::config::rollback_path(&path);
                if rollback.exists() {
                    let _ = std::fs::remove_file(&rollback);
                }
                et_run_info::remove(&self.layout, &profile);
                self.reconcile_openwrt();
                tracing::info!("已删除配置: {profile}");
                Ok(ok(Value::Null))
            }
            "rename" => {
                let old_raw = not_empty(req, "oldProfile", "config.old_profile_empty")?;
                let new_raw = not_empty(req, "newProfile", "config.new_profile_empty")?;
                let old_profile = check_profile(&self.layout, &old_raw, true, req.lang)?;
                let new_profile = check_profile(&self.layout, &new_raw, false, req.lang)?;
                if old_profile == new_profile {
                    tracing::warn!("新旧名称一致，跳过重命名: {old_profile}");
                    return Ok(ok(json!({
                        "name": new_profile.replace(".toml", ""),
                        "profile": new_profile,
                    })));
                }
                let new_path = self.layout.et_config_file(&new_profile);
                if new_path.exists() {
                    return Err(ApiError::biz(message(
                        req.lang,
                        "config.name_exists",
                        &[("name", &new_profile)],
                    )));
                }
                let old_id = InstanceId::from_profile(&old_profile).map_err(server_error)?;
                let new_id = InstanceId::from_profile(&new_profile).map_err(server_error)?;
                cfg.copy(&old_id, &new_id).map_err(server_error)?;
                match svc.rename_profile(&old_profile, &new_profile) {
                    Ok(()) => {
                        let old_path = self.layout.et_config_file(&old_profile);
                        if old_path.exists() {
                            let _ = std::fs::remove_file(&old_path);
                        }
                    }
                    Err(e) => {
                        let _ = std::fs::remove_file(&new_path);
                        return Err(server_error(e));
                    }
                }
                self.reconcile_openwrt();
                tracing::info!("重命名配置: {old_profile} -> {new_profile}");
                Ok(ok(json!({
                    "name": new_profile.replace(".toml", ""),
                    "profile": new_profile,
                })))
            }
            "list_lan_ips" => {
                let mut out: Vec<String> = Vec::new();
                for item in eui_platform::net::lan_ips() {
                    let parts: Vec<&str> = item.ip.split('.').collect();
                    if parts.len() == 4 {
                        out.push(format!("{}.{}.{}.1/32", parts[0], parts[1], parts[2]));
                        out.push(format!("{}.{}.{}.0/24", parts[0], parts[1], parts[2]));
                    }
                }
                Ok(ok(json!(out)))
            }
            "parse_toml" => {
                let raw = req
                    .params
                    .get("toml")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                match cfg.parse_toml_checked(raw) {
                    Ok(value) => Ok(ok(value)),
                    Err(ParseTomlError::Empty) => {
                        Err(ApiError::biz(message(req.lang, "config.toml_empty", &[])))
                    }
                    Err(ParseTomlError::NetworkNameRequired) => Err(ApiError::biz(message(
                        req.lang,
                        "config.network_name_required",
                        &[],
                    ))),
                    Err(ParseTomlError::Parse(error)) => Err(ApiError::biz(message(
                        req.lang,
                        "config.toml_parse_error",
                        &[("error", &error)],
                    ))),
                }
            }
            "download_share_config" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let profile = check_profile(&self.layout, &profile, true, req.lang)?;
                let path = cfg.share_config_path(&profile).map_err(server_error)?;
                Ok(Response::download(
                    path,
                    "config.toml",
                    "application/octet-stream",
                ))
            }
            "get_share_config_str" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let profile = check_profile(&self.layout, &profile, true, req.lang)?;
                let path = cfg.share_config_path(&profile).map_err(server_error)?;
                let raw = std::fs::read_to_string(&path).map_err(server_error)?;
                Ok(ok(Value::String(raw)))
            }
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn configs_save(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let mut obj = match req.params.as_object() {
            Some(map) => map.clone(),
            None => Map::new(),
        };
        let profile_raw = obj
            .remove("_profile")
            .and_then(|v| v.as_str().map(|s| s.to_string()))
            .unwrap_or_default();
        let mut profile = check_profile(&self.layout, &profile_raw, false, req.lang)?;
        let new_config = obj
            .remove("_new_config")
            .map(|v| truthy(&v))
            .unwrap_or(true);
        if new_config {
            let mut count = 0;
            let base = profile.replace(".toml", "");
            while self.layout.et_config_file(&profile).exists() {
                count += 1;
                profile = format!("{base}-{count}.toml");
                tracing::info!("存在同名配置，尝试使用配置名称: {profile}");
            }
        }
        let svc = InstanceService::new(&self.layout, &self.facade);
        let is_running = svc.status_by_profile(&profile);
        let cfg = ConfigService::new(&self.layout);
        cfg.save_config(&profile, &Value::Object(obj), new_config, is_running)
            .map_err(server_error)?;
        self.reconcile_openwrt();
        Ok(ok(json!({ "profile": profile })))
    }

    fn configs_save_toml(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let profile_raw = req
            .params
            .get("_profile")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if profile_raw.trim().is_empty() {
            return Err(ApiError::biz(message(
                req.lang,
                "config.profile_required_for_save",
                &[],
            )));
        }
        let profile = check_profile(&self.layout, profile_raw, false, req.lang)?;
        let raw = req
            .params
            .get("toml")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if let Err(error) = crate::config::parse_doc_raw(raw) {
            return Err(server_error(error));
        }
        let svc = InstanceService::new(&self.layout, &self.facade);
        let is_running = svc.status_by_profile(&profile);
        let cfg = ConfigService::new(&self.layout);
        cfg.save_toml_text(&profile, raw, is_running)
            .map_err(server_error)?;
        self.reconcile_openwrt();
        Ok(ok(Value::Null))
    }

    fn handle_monitor(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        match req.function.as_str() {
            "list" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let profile = check_profile(&self.layout, &profile, true, req.lang)?;
                let relay_path = bool_param(req, "relay_path", false);
                let proxy_info = bool_param(req, "proxy_info", true);
                let id = InstanceId::from_profile(&profile).map_err(server_error)?;
                let monitor = MonitorService::new(&self.facade);
                let peers = monitor
                    .list(
                        &id,
                        PeerQuery {
                            relay_path,
                            proxy_info,
                        },
                    )
                    .map_err(server_error)?;
                Ok(ok(serde_json::to_value(peers).unwrap_or(Value::Null)))
            }
            "get_logs" => self.monitor_get_logs(req),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn monitor_get_logs(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let lines = req.i64_param("lines").unwrap_or(20).clamp(0, 1000) as u32;
        let offset = req.i64_param("offset").unwrap_or(0).max(0) as u64;
        let monitor = MonitorService::new(&self.facade);
        let page = monitor
            .get_logs(LogQuery { lines, offset })
            .map_err(server_error)?;
        Ok(ok(serde_json::to_value(page).unwrap_or(Value::Null)))
    }

    fn handle_services(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let svc = InstanceService::new(&self.layout, &self.facade);
        match req.function.as_str() {
            "status" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                Ok(ok(Value::Bool(svc.status_by_profile(&profile))))
            }
            "stop" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let id = instance_id(&profile, req.lang)?;
                if let Err(e) = svc.stop(&id) {
                    tracing::error!("停止服务失败: profile={profile}: {e}");
                    return Err(server_error(e));
                }
                self.reconcile_openwrt();
                tracing::info!("服务已停止: profile={profile}");
                Ok(ok(Value::Null))
            }
            "start" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let id = instance_id(&profile, req.lang)?;
                match svc.start(&id) {
                    Ok(()) => {
                        self.reconcile_openwrt();
                        tracing::info!("服务已启动: profile={profile}");
                        Ok(ok(Value::Null))
                    }
                    Err(CoreError::ProfileNotFound(_)) => {
                        tracing::warn!("启动服务失败，配置不存在: profile={profile}");
                        Err(ApiError::biz(message(
                            req.lang,
                            "service.config_not_found",
                            &[],
                        )))
                    }
                    Err(e) => {
                        tracing::error!("启动服务失败: profile={profile}: {e}");
                        Err(server_error(e))
                    }
                }
            }
            "restart" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let msg = message(req.lang, "service.config_not_found", &[]);
                let outcome = svc.restart_with_rollback(&profile, &msg);
                self.reconcile_openwrt();
                if outcome.success {
                    tracing::info!("服务已重启: profile={profile}");
                } else {
                    tracing::warn!(
                        "服务重启失败: profile={profile} rollback={} error={:?}",
                        outcome.rollback,
                        outcome.error
                    );
                }
                Ok(ok(json!({
                    "success": outcome.success,
                    "rollback": outcome.rollback,
                    "error": outcome.error,
                })))
            }
            "auto_start" => {
                let profile = not_empty(req, "profile", "validate.profile_required")?;
                let profile = check_profile(&self.layout, &profile, true, req.lang)?;
                let enabled = bool_param(req, "enabled", false);
                svc.auto_start(&profile, enabled).map_err(server_error)?;
                self.reconcile_openwrt();
                Ok(ok(Value::Null))
            }
            "start_all" => {
                let started = svc.start_all().map_err(server_error)?;
                self.reconcile_openwrt();
                Ok(ok(json!(started)))
            }
            "stop_all" => {
                let result = svc.stop_all();
                crate::stun::StunService::new(&self.layout).stop_all();
                self.reconcile_openwrt();
                let stopped = result.map_err(server_error)?;
                Ok(ok(json!(stopped)))
            }
            "rename_profile" => {
                let old_profile = req
                    .string_param("old_profile")
                    .or_else(|| req.string_param("oldProfile"))
                    .unwrap_or_default();
                let new_profile = req
                    .string_param("new_profile")
                    .or_else(|| req.string_param("newProfile"))
                    .unwrap_or_default();
                svc.rename_profile(&old_profile, &new_profile)
                    .map_err(server_error)?;
                self.reconcile_openwrt();
                Ok(ok(Value::Null))
            }
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_settings(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let settings = SettingsService::new(&self.layout, &self.facade, &self.auth);
        match req.function.as_str() {
            "sys_info" => Ok(ok(settings.sys_info(&req.params, &req.client_ip))),
            "github_mirrors" => {
                let data = settings.github_mirrors(&req.params, req.lang)?;
                Ok(ok(data))
            }
            "release_eui_config" => {
                let data = settings.release_eui_config(req.lang)?;
                Ok(ok(data))
            }
            "delete_cache" => {
                let data = settings.delete_cache(req.lang)?;
                Ok(ok(data))
            }
            "delete_log" => {
                let data = settings.delete_log(req.lang)?;
                Ok(ok(data))
            }
            "download_log" => settings.download_log(req.lang),
            "get_log_level" => Ok(ok(Value::String(settings.get_log_level()))),
            "set_log_level" => {
                let data = settings.set_log_level(&req.params)?;
                self.call_settings_hook("set_log_level", &req.params);
                Ok(ok(data))
            }
            "get_logs" => self.monitor_get_logs(req),
            "set_webview_debug" => {
                let data = settings.set_bool_setting(&req.params, "webview_debug", false)?;
                self.call_settings_hook("set_webview_debug", &req.params);
                Ok(ok(data))
            }
            "set_ignore_ssl_errors" => {
                let data = settings.set_bool_setting(&req.params, "ignore_ssl_errors", false)?;
                self.call_settings_hook("set_ignore_ssl_errors", &req.params);
                Ok(ok(data))
            }
            "set_https_enabled" => {
                let data = settings.set_https_enabled(&req.params, req.lang)?;
                Ok(ok(data))
            }
            "set_system_tray_enabled" => {
                let data = settings.set_bool_setting(&req.params, "system_tray_enabled", true)?;
                Ok(ok(data))
            }
            "set_update_notify_kernel" => {
                let data = settings.set_bool_setting(&req.params, "update_notify_kernel", true)?;
                Ok(ok(data))
            }
            "set_update_notify_app_level" => {
                let data = settings.set_update_notify_app_level(&req.params)?;
                Ok(ok(data))
            }
            "restart_web" => {
                let data = settings.restart_web(req.lang);
                if let Some(hook) = self.restart_hook.as_ref() {
                    let hook = Arc::clone(hook);
                    std::thread::spawn(move || {
                        // 先让重启响应返回给浏览器，再切换监听。
                        std::thread::sleep(std::time::Duration::from_millis(350));
                        hook();
                    });
                }
                Ok(ok(data))
            }
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_et_core(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        match req.function.as_str() {
            "set_log_level" => {
                let level = req
                    .string_param("level")
                    .unwrap_or_else(|| "error".to_string());
                et_run_info::set_log_level(&self.layout, &level);
                let parsed = LogLevel::parse(&level).unwrap_or(LogLevel::Error);
                tracing::info!("设置内核日志级别: {level}");
                self.facade.change_log_level(parsed).map_err(server_error)?;
                Ok(ok(Value::Null))
            }
            "get_log_level" => Ok(ok(Value::String(et_run_info::get_log_level(&self.layout)))),
            "get_release_info" => Ok(ok(crate::et_core::EtCoreService::new(
                &self.layout,
                &self.facade,
            )
            .get_release_info(&req.params))),
            "version_list" => Ok(ok(crate::et_core::EtCoreService::new(
                &self.layout,
                &self.facade,
            )
            .version_list(&req.params))),
            "version_changelog" => Ok(ok(crate::et_core::EtCoreService::new(
                &self.layout,
                &self.facade,
            )
            .version_changelog(&req.params, req.lang)?)),
            "install" => Ok(ok(crate::et_core::EtCoreService::new(
                &self.layout,
                &self.facade,
            )
            .install(&req.params, req.lang)?)),
            "get_install_progress" => Ok(ok(crate::et_core::EtCoreService::new(
                &self.layout,
                &self.facade,
            )
            .get_install_progress(&req.params, req.lang)?)),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_peers(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let svc = crate::peers::PeersService::new(&self.layout, &self.facade);
        match req.function.as_str() {
            "check_peers" => svc.check_peers(&req.params, req.lang),
            "public_peers" => {
                let profile = req.str_param("profile");
                let refresh = match req.params.get("refresh") {
                    Some(Value::Bool(b)) => *b,
                    Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
                    _ => false,
                };
                let list = svc.public_peers(profile, refresh, req.lang)?;
                Ok(ok(Value::Array(list)))
            }
            "set_eui_peer_source" => svc.set_eui_peer_source(&req.params, req.lang),
            "get_eui_peer_source" => Ok(ok(svc.get_eui_peer_source())),
            "get_peer_source" => Ok(ok(svc.get_peer_source())),
            "set_peer_source" => svc.set_peer_source(&req.params, req.lang),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_et_app(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let svc = crate::et_app::EtAppService::new(&self.layout, &self.facade);
        match req.function.as_str() {
            "get_app_info" => Ok(ok(svc.get_app_info(req.lang))),
            "get_download_url" => Ok(ok(svc.get_download_url(&req.params, req.lang)?)),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_et_eui(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let svc = crate::et_eui::EtEuiService::new(&self.layout);
        match req.function.as_str() {
            "get_release_info" => Ok(ok(svc.get_release_info(&req.params))),
            "get_repo_stars" => Ok(ok(svc.get_repo_stars(&req.params))),
            "update" => {
                let request_uri = req.env.get("REQUEST_URI").map(String::as_str).unwrap_or("");
                Ok(ok(svc.update(&req.params, request_uri, req.lang)?))
            }
            "get_update_progress" => Ok(ok(svc.get_update_progress(&req.params, req.lang)?)),
            "download_easytier_eui" => Ok(ok(svc.download_easytier_eui(&req.params, req.lang)?)),
            "get_download_progress" => Ok(ok(svc.get_download_progress(&req.params, req.lang)?)),
            "download_result" => svc.download_result(&req.params, req.lang),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_windows(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let svc = crate::windows::WindowsService::new(&self.layout);
        match req.function.as_str() {
            "download_mgr_pro" => Ok(ok(svc.download_mgr_pro(&req.params, req.lang)?)),
            "get_download_mgr_pro_progress" => {
                Ok(ok(svc.get_download_mgr_pro_progress(&req.params, req.lang)?))
            }
            "download_mgr_pro_result" => svc.download_mgr_pro_result(&req.params, req.lang),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_stun(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let svc = crate::stun::StunService::new(&self.layout);
        match req.function.as_str() {
            "list_stun" => Ok(ok(svc.list_stun())),
            "save_stun" => Ok(ok(svc.save_stun(&req.params, req.lang)?)),
            "delete_stun" => Ok(ok(svc.delete_stun(&req.params, req.lang)?)),
            "start_stun" => Ok(ok(svc.start_stun(&req.params, req.lang)?)),
            "stop_stun" => Ok(ok(svc.stop_stun(&req.params, req.lang)?)),
            "start_enable" => {
                svc.start_enable();
                Ok(ok(Value::Null))
            }
            "stop_all" => {
                svc.stop_all();
                Ok(ok(Value::Null))
            }
            "natmap_version" => Ok(ok(svc.natmap_version())),
            "natmap_install" => Ok(ok(svc.natmap_install(req.lang)?)),
            "nat_check" => Ok(ok(svc.nat_check())),
            "get_boot_autostart" => Ok(ok(crate::boot_autostart::get_status(&self.layout))),
            "set_boot_autostart" => Ok(ok(crate::boot_autostart::set_boot_autostart(
                &self.layout,
                &req.params,
                req.lang,
            )?)),
            _ => Err(api_not_found(req.lang)),
        }
    }

    fn handle_openwrt(&self, req: &ApiRequest) -> Result<Response, ApiError> {
        let svc = InstanceService::new(&self.layout, &self.facade);
        match req.function.as_str() {
            "get_status" => {
                let running = svc.running_profiles();
                Ok(ok(crate::openwrt::get_status(&self.layout, &running)))
            }
            "set_enabled" => {
                if !crate::openwrt::is_supported() {
                    return Err(ApiError::biz(message(req.lang, "openwrt.unsupported", &[])));
                }
                let enabled = match req.params.get("enabled") {
                    Some(Value::Bool(v)) => *v,
                    Some(Value::String(s)) if s.eq_ignore_ascii_case("true") => true,
                    Some(Value::String(s)) if s.eq_ignore_ascii_case("false") => false,
                    _ => {
                        return Err(ApiError::biz(message(
                            req.lang,
                            "openwrt.invalid_param",
                            &[],
                        )))
                    }
                };
                let running = svc.running_profiles();
                let data = crate::openwrt::set_enabled(&self.layout, enabled, &running)
                    .map_err(|error| openwrt_error(req.lang, &error))?;
                Ok(ok(data))
            }
            "set_profile" => {
                if !crate::openwrt::is_supported() {
                    return Err(ApiError::biz(message(req.lang, "openwrt.unsupported", &[])));
                }
                let profile_raw = not_empty(req, "profile", "validate.profile_required")?;
                let profile = check_profile(&self.layout, &profile_raw, true, req.lang)?;
                let Some(access_value) = req.params.get("access") else {
                    return Err(ApiError::biz(message(
                        req.lang,
                        "openwrt.invalid_param",
                        &[],
                    )));
                };
                let Some(access) = crate::openwrt::AccessControl::from_value(access_value) else {
                    return Err(ApiError::biz(message(
                        req.lang,
                        "openwrt.invalid_param",
                        &[],
                    )));
                };
                let running = svc.running_profiles();
                let data = crate::openwrt::set_profile(&self.layout, &profile, access, &running)
                    .map_err(|error| openwrt_error(req.lang, &error))?;
                Ok(ok(data))
            }
            _ => Err(api_not_found(req.lang)),
        }
    }
}

fn openwrt_error(lang: Lang, error: &str) -> ApiError {
    ApiError::biz(message(lang, "openwrt.failed", &[("error", error)]))
}

fn ok(data: Value) -> Response {
    Response::json(0, data)
}

fn ok_with_headers(data: Value, headers: Vec<(String, String)>) -> Response {
    let mut resp = Response::json(0, data);
    for (k, v) in headers {
        resp.headers.insert(k, v);
    }
    resp
}

fn api_not_found(lang: Lang) -> ApiError {
    ApiError::new(404, message(lang, "error.api_not_found", &[]))
}

fn server_error(err: impl std::fmt::Display) -> ApiError {
    let text = err.to_string();
    let message = if text.is_empty() {
        "服务器内部错误，请稍后重试".to_string()
    } else {
        text
    };
    ApiError::new(500, message)
}

fn not_empty(req: &ApiRequest, key: &str, msg_key: &str) -> Result<String, ApiError> {
    match req.string_param(key) {
        Some(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(ApiError::biz(message(req.lang, msg_key, &[]))),
    }
}

fn check_profile(
    layout: &Layout,
    profile: &str,
    check_exists: bool,
    lang: Lang,
) -> Result<String, ApiError> {
    if profile.is_empty() {
        return Err(ApiError::biz(message(
            lang,
            "validate.unknown_profile",
            &[],
        )));
    }
    let normalized = eui_domain::validate_profile(profile).map_err(|_| {
        tracing::warn!("配置名称无效: profile={profile}");
        ApiError::biz(message(
            lang,
            "config.invalid_name",
            &[("profile", profile)],
        ))
    })?;
    if check_exists && !layout.et_config_file(&normalized).exists() {
        return Err(ApiError::biz(message(
            lang,
            "validate.config_not_found",
            &[("profile", &normalized)],
        )));
    }
    Ok(normalized)
}

fn instance_id(profile: &str, lang: Lang) -> Result<InstanceId, ApiError> {
    InstanceId::from_profile(profile).map_err(|_| {
        ApiError::biz(message(
            lang,
            "config.invalid_name",
            &[("profile", profile)],
        ))
    })
}

/// 对齐 Python `params.get(key, default)` 的 `lower() == 'true'` 语义（兼容 JSON bool）。
fn bool_param(req: &ApiRequest, key: &str, default: bool) -> bool {
    match req.params.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        Some(Value::Number(n)) => n.as_i64().map(|v| v != 0).unwrap_or(default),
        _ => default,
    }
}

/// 与 Python 文本模式 `open(..., "r")` 的通用换行转换一致：`\r\n`/`\r` 统一为 `\n`。
fn normalize_universal_newlines(text: String) -> String {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_error_fallback_text() {
        let err = server_error("");
        assert_eq!(err.status, 500);
        assert_eq!(err.message, "服务器内部错误，请稍后重试");
        let err2 = server_error("boom");
        assert_eq!(err2.message, "boom");
    }

    #[test]
    fn api_manifest_routes_are_covered() {
        let manifest: Value =
            serde_json::from_str(include_str!("../tests/fixtures/api_endpoints.json")).unwrap();
        let endpoints = manifest["endpoints"].as_array().unwrap();
        assert_eq!(
            manifest["count"].as_u64().unwrap() as usize,
            endpoints.len()
        );
        assert!(endpoints.len() >= 70, "api.js 端点清单异常: {endpoints:?}");
        let source = include_str!("actions.rs");
        // api.js 中存在但 Python 参考后端与前端视图均未使用/未实现的遗留包装
        let known_dead = ["services.system_service", "stun.test_push_txt"];
        let mut skipped = Vec::new();
        let mut missing = Vec::new();
        for item in endpoints {
            let path = item["path"].as_str().unwrap();
            let mut parts = path.trim_start_matches('/').split('/');
            let module = parts.next().unwrap();
            let function = parts.next().unwrap();
            let name = format!("{module}.{function}");
            if known_dead.contains(&name.as_str()) {
                skipped.push(name);
                continue;
            }
            let marker = format!("fn handle_{module}(&self");
            let start = source
                .find(&marker)
                .unwrap_or_else(|| panic!("actions.rs 缺少模块处理器 {module}"));
            let rest = &source[start + marker.len()..];
            let end = rest.find("\n    fn ").unwrap_or(rest.len());
            let section = &rest[..end];
            if !section.contains(&format!("\"{function}\" =>")) {
                missing.push(name);
            }
        }
        skipped.sort();
        assert_eq!(skipped, known_dead);
        assert!(missing.is_empty(), "API 路由未覆盖: {missing:?}");
    }

    #[test]
    fn normalize_universal_newlines_matches_python_text_mode() {
        assert_eq!(
            normalize_universal_newlines("a\r\nb\rc\n".into()),
            "a\nb\nc\n"
        );
        assert_eq!(normalize_universal_newlines("a\nb\n".into()), "a\nb\n");
    }

    #[test]
    fn check_profile_rules() {
        let layout = Layout::new(
            std::env::temp_dir().join(format!("eui-actions-test-{}", std::process::id())),
        );
        let err = check_profile(&layout, "", false, Lang::ZhCn).unwrap_err();
        assert_eq!(
            err.message,
            message(Lang::ZhCn, "validate.unknown_profile", &[])
        );
        let err = check_profile(&layout, "a/b", false, Lang::ZhCn).unwrap_err();
        assert_eq!(
            err.message,
            message(Lang::ZhCn, "config.invalid_name", &[("profile", "a/b")])
        );
        assert_eq!(
            check_profile(&layout, "demo", false, Lang::ZhCn).unwrap(),
            "demo.toml"
        );
    }
}
