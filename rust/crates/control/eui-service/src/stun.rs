//! STUN / natmap config and process management (aligned with `backend/actions/stun.py`).
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use eui_config::Layout;
use eui_http::dispatcher::{ApiError, Lang};
use serde::Serialize;
use serde_json::{json, Map, Value};

use crate::download::download_release_file_with_layout;
use crate::i18n::message;

static NATMAP_INSTALL_LOCK: Mutex<()> = Mutex::new(());

pub struct StunService {
    layout: Layout,
}

impl StunService {
    pub fn new(layout: &Layout) -> Self {
        Self {
            layout: layout.clone(),
        }
    }

    pub fn list_stun(&self) -> Value {
        let stun_configs = self.load_stun();
        let mut list = Vec::new();
        if let Some(obj) = stun_configs.as_object() {
            for (_id, cfg) in obj {
                let mut cfg = cfg.clone();
                let running_dir = self.running_dir(&cfg_id(&cfg));
                let running = process_status(&running_dir.join("pid.txt"));
                if let Some(m) = cfg.as_object_mut() {
                    m.insert("running".into(), json!(running));
                    if running {
                        let mapping_file = running_dir.join("mapping.json");
                        if mapping_file.exists() {
                            if let Ok(text) = std::fs::read_to_string(&mapping_file) {
                                if let Ok(val) = serde_json::from_str::<Value>(&text) {
                                    m.insert("mapping".into(), val);
                                }
                            }
                        }
                        let has_dns = m.get("mapping").and_then(|v| v.get("dns_record")).is_some();
                        if !has_dns {
                            if let Ok(text) = std::fs::read_to_string(running_dir.join("error.txt"))
                            {
                                let content = text.trim();
                                if !content.is_empty() {
                                    m.insert("error_msg".into(), json!(content));
                                }
                            }
                        }
                    }
                }
                list.push(cfg);
            }
        }
        Value::Array(list)
    }

    pub fn save_stun(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let config = params.get("config").cloned().unwrap_or(Value::Null);
        let is_empty_cfg = match &config {
            Value::Null => true,
            Value::String(s) => s.trim().is_empty(),
            Value::Object(m) => m.is_empty(),
            Value::Array(a) => a.is_empty(),
            _ => false,
        };
        if is_empty_cfg || !config.is_object() {
            return Err(ApiError::biz(message(lang, "stun.configRequired", &[])));
        }
        let mut config = config;
        let exists_id = params
            .get("id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let config_id = exists_id
            .clone()
            .unwrap_or_else(|| crate::download::random_id(8));

        if let Some(obj) = config.as_object_mut() {
            obj.insert("id".into(), json!(config_id));
        }
        let mut sc = config
            .get("stunConfig")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        let listen_protocol = sc
            .get("listenProtocol")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        let protocol = match listen_protocol {
            "tcp" | "ws" | "wss" => "tcp",
            "udp" | "wg" | "quic" | "faketcp" => "udp",
            _ => "",
        };
        let listen_port = scalar_str(sc.get("listenPort"));
        if listen_port.is_empty() {
            return Err(ApiError::biz(message(lang, "stun.listenPortRequired", &[])));
        }
        let bind_port = scalar_str(sc.get("bindPort"));
        sc.insert("protocol".into(), json!(protocol));
        if let Some(obj) = config.as_object_mut() {
            obj.insert("stunConfig".into(), Value::Object(sc));
        }

        let mut stun_configs = self.load_stun();
        if let Some(map) = stun_configs.as_object() {
            for (existing_id, existing) in map {
                if existing_id == &config_id {
                    continue;
                }
                let esc = existing.get("stunConfig");
                let existing_listen = scalar_str(esc.and_then(|s| s.get("listenPort")));
                let existing_proto = esc
                    .and_then(|s| s.get("protocol"))
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if existing_listen == listen_port && existing_proto == protocol {
                    return Err(ApiError::biz(message(
                        lang,
                        "stun.duplicateProtocolBindPort",
                        &[],
                    )));
                }
                if !bind_port.is_empty()
                    && bind_port != "0"
                    && (bind_port == listen_port
                        || scalar_str(esc.and_then(|s| s.get("bindPort"))) == bind_port
                        || existing_listen == bind_port)
                {
                    return Err(ApiError::biz(message(lang, "stun.duplicateBindPort", &[])));
                }
            }
        }
        if let Some(obj) = config.as_object_mut() {
            obj.remove("running");
            obj.remove("mapping");
            obj.remove("error_msg");
        }
        if let Some(map) = stun_configs.as_object_mut() {
            map.insert(config_id.clone(), config);
        }

        if exists_id.is_some() {
            let _ = self.stop_stun(&json!({ "id": config_id }), lang);
        }
        self.save_stun_configs(&stun_configs)
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        Ok(json!({ "id": config_id }))
    }

    pub fn delete_stun(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let config_id = required_id(params, lang)?;
        let mut stun_configs = self.load_stun();
        let found = stun_configs
            .as_object_mut()
            .and_then(|m| m.remove(&config_id))
            .is_some();
        if !found {
            return Err(ApiError::biz(message(lang, "stun.configNotFound", &[])));
        }
        self.save_stun_configs(&stun_configs)
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        self.cleanup_running_dir(&config_id);
        Ok(json!({ "success": true }))
    }

    pub fn start_stun(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let config_id = required_id(params, lang)?;
        let mut stun_configs = self.load_stun();
        let config = stun_configs
            .get(&config_id)
            .cloned()
            .unwrap_or(Value::Object(Map::new()));
        if config.as_object().map(|m| m.is_empty()).unwrap_or(true) {
            return Err(ApiError::biz(message(lang, "stun.configNotFound", &[])));
        }
        let stun_config = config
            .get("stunConfig")
            .cloned()
            .unwrap_or(Value::Object(Map::new()));
        let listen_port = scalar_str(stun_config.get("listenPort"));
        if listen_port.is_empty() {
            return Err(ApiError::biz(message(lang, "stun.listenPortRequired", &[])));
        }
        let mut default_http_server = "www.baidu.com".to_string();
        let mut default_stun_server = "turn.cloud-rtc.com:80".to_string();
        let is_udp_mode = stun_config
            .get("protocol")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .eq_ignore_ascii_case("udp");
        let natmap_bin = self
            .natmap_binary()
            .ok_or_else(|| ApiError::biz(message(lang, "stun.natmapBinaryNotFound", &[])))?;

        let mut cmd_list: Vec<String> = vec![natmap_bin.to_string_lossy().to_string(), "-4".into()];
        if is_udp_mode {
            cmd_list.push("-u".into());
            default_http_server = "119.29.29.29".into();
            default_stun_server = "stun.miwifi.com".into();
        }
        let bind_port = scalar_str(stun_config.get("bindPort"));
        if stun_config.get("bindPort").map(truthy).unwrap_or(false) {
            cmd_list.push("-t".into());
            cmd_list.push("127.0.0.1".into());
            cmd_list.push("-p".into());
            cmd_list.push(listen_port.clone());
            cmd_list.push("-b".into());
            cmd_list.push(bind_port);
        } else {
            cmd_list.push("-b".into());
            cmd_list.push(listen_port.clone());
        }

        let interface = scalar_str(stun_config.get("interface"));
        if !interface.is_empty() {
            cmd_list.push("-i".into());
            cmd_list.push(interface);
        }
        let check_cycle = scalar_str(stun_config.get("checkCycle"));
        if !check_cycle.is_empty() && stun_config.get("checkCycle") != Some(&json!(0)) {
            cmd_list.push("-c".into());
            cmd_list.push(check_cycle);
        }
        let keepalive = match stun_config.get("keepaliveInterval") {
            Some(v) if truthy(v) => scalar_str(Some(v)),
            _ => "20".to_string(),
        };
        cmd_list.push("-k".into());
        cmd_list.push(keepalive);
        if is_udp_mode {
            cmd_list.push("-c".into());
            cmd_list.push(match stun_config.get("keepaliveInterval") {
                Some(v) if truthy(v) => scalar_str(Some(v)),
                _ => "2".to_string(),
            });
        }
        cmd_list.push("-s".into());
        let stun_server = scalar_str(stun_config.get("stunServer"));
        cmd_list.push(if stun_server.is_empty() {
            default_stun_server
        } else {
            stun_server
        });
        if !is_udp_mode {
            cmd_list.push("-h".into());
            let http_server = scalar_str(stun_config.get("httpServer"));
            cmd_list.push(if http_server.is_empty() {
                default_http_server
            } else {
                http_server
            });
        }

        self.cleanup_running_dir(&config_id);
        let running_dir = self.running_dir(&config_id);
        std::fs::create_dir_all(&running_dir).map_err(|e| ApiError::new(500, e.to_string()))?;
        if let Some(map) = stun_configs.as_object_mut() {
            if let Some(c) = map.get_mut(&config_id).and_then(|v| v.as_object_mut()) {
                c.insert("status".into(), json!(1));
            }
        }
        self.save_stun_configs(&stun_configs)
            .map_err(|e| ApiError::new(500, e.to_string()))?;

        let mut cfg_for_cb = config.clone();
        if let Some(obj) = cfg_for_cb.as_object_mut() {
            obj.insert("id".into(), json!(config_id));
        }
        let callback_script = self
            .build_callback_script(&cfg_for_cb, lang)
            .map_err(|e| ApiError::new(500, e))?;
        cmd_list.push("-e".into());
        cmd_list.push(callback_script.to_string_lossy().to_string());

        let launcher = self
            .build_launcher_script(&config_id, &cmd_list)
            .map_err(|e| ApiError::new(500, e))?;
        let config_display = serde_json::to_string(&config).unwrap_or_default();
        tracing::info!("开启 stun 配置: {config_display}");
        let pid_file = running_dir.join("pid.txt");
        let start_args: Vec<String> = if cfg!(windows) {
            vec![
                "cmd.exe".into(),
                "/c".into(),
                launcher.to_string_lossy().to_string(),
            ]
        } else {
            vec!["sh".into(), launcher.to_string_lossy().to_string()]
        };
        if let Err(e) = start_managed(&pid_file, &start_args) {
            tracing::error!("开启 stun 配置失败: {e}");
            return Err(ApiError::new(500, e));
        }
        tracing::info!("stun 启动器: {}", launcher.display());
        Ok(Value::Null)
    }

    pub fn stop_stun(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let config_id = required_id(params, lang)?;
        let mut stun_configs = self.load_stun();
        let exists = stun_configs
            .get(&config_id)
            .and_then(|v| v.as_object())
            .map(|m| !m.is_empty())
            .unwrap_or(false);
        if !exists {
            return Err(ApiError::biz(message(lang, "stun.configNotFound", &[])));
        }
        let running_dir = self.running_dir(&config_id);
        let pid_file = running_dir.join("pid.txt");
        let config_display = stun_configs
            .get(&config_id)
            .map(|v| v.to_string())
            .unwrap_or_default();
        tracing::info!("停止 stun 配置: {config_display}");
        stop_by_pid_file(&pid_file);
        self.cleanup_running_dir(&config_id);
        if let Some(map) = stun_configs.as_object_mut() {
            if let Some(c) = map.get_mut(&config_id).and_then(|v| v.as_object_mut()) {
                c.insert("status".into(), json!(0));
            }
        }
        self.save_stun_configs(&stun_configs)
            .map_err(|e| ApiError::new(500, e.to_string()))?;
        Ok(Value::Null)
    }

    pub fn start_enable(&self) {
        let list = self.list_stun();
        if let Some(arr) = list.as_array() {
            for item in arr {
                let status_on = match item.get("status") {
                    Some(Value::Number(n)) => n.as_i64() == Some(1),
                    Some(Value::String(s)) => s == "1",
                    _ => false,
                };
                let running = item
                    .get("running")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);
                if status_on && !running {
                    let id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
                    let _ = self.start_stun(&json!({ "id": id }), Lang::ZhCn);
                }
            }
        }
    }

    pub fn stop_all(&self) {
        // 停止所有 STUN 进程，但保留每条配置原本的 status（enabled 下次仍可被 start_enable 恢复）。
        // 不能只按 status=1 过滤：配置可能被写成 status=0 但旧进程仍存活；也不能调用
        // stop_stun() 后再回写旧快照，否则会覆盖其他配置的最新状态。
        let mut ids = BTreeSet::new();
        if let Some(map) = self.load_stun().as_object() {
            ids.extend(map.keys().cloned());
        }
        let running_root = self.layout.stun_dir().join("running");
        if let Ok(entries) = std::fs::read_dir(&running_root) {
            for entry in entries.flatten() {
                if entry.path().is_dir() {
                    if let Some(name) = entry.file_name().to_str() {
                        ids.insert(name.to_string());
                    }
                }
            }
        }
        for id in ids {
            let running_dir = self.running_dir(&id);
            stop_by_pid_file(&running_dir.join("pid.txt"));
            self.cleanup_running_dir(&id);
        }
    }

    pub fn natmap_version(&self) -> Value {
        let bin = self.natmap_binary();
        let current_version = bin.as_ref().and_then(|b| natmap_version_of(b));
        json!({
            "exists_natmap": bin.is_some(),
            "current_version": current_version.map(Value::String).unwrap_or(Value::Null),
        })
    }

    pub fn natmap_install(&self, lang: Lang) -> Result<Value, ApiError> {
        let _guard = NATMAP_INSTALL_LOCK
            .try_lock()
            .map_err(|_| ApiError::biz(message(lang, "stun.natmapInstallInProgress", &[])))?;
        let machine = std::env::consts::ARCH.to_lowercase();
        let arch = match machine.as_str() {
            "x86_64" | "amd64" => "x86_64",
            "arm64" | "aarch64" => "arm64",
            "armv7l" | "arm" => "arm32",
            other => other,
        };
        let filename = if cfg!(windows) {
            let win_arch = match machine.as_str() {
                "x86_64" | "amd64" => "x64",
                "arm64" | "aarch64" => "arm64",
                _ => "x86",
            };
            format!("natmap-win-{win_arch}.exe")
        } else if cfg!(target_os = "macos") {
            format!("natmap-darwin-{arch}")
        } else {
            format!("natmap-linux-{arch}")
        };
        let url = format!("https://github.com/heiher/natmap/releases/latest/download/{filename}");
        tracing::info!("下载 natmap: {url}");

        let result = (|| -> Result<Value, String> {
            let tmp_dir = self.layout.data_dir().join("download").join("natmap");
            if tmp_dir.exists() {
                let _ = std::fs::remove_dir_all(&tmp_dir);
            }
            std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
            let download_path = tmp_dir.join(&filename);
            download_release_file_with_layout(
                &self.layout,
                &url,
                &download_path,
                &filename,
                |_, _| {},
            )?;

            let binary_path = self.layout.natmap_bin();
            if let Some(parent) = binary_path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            if binary_path.exists() {
                std::fs::remove_file(&binary_path).map_err(|e| e.to_string())?;
            }
            std::fs::rename(&download_path, &binary_path)
                .or_else(|_| std::fs::copy(&download_path, &binary_path).map(|_| ()))
                .map_err(|e| e.to_string())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&binary_path, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| e.to_string())?;
            }
            let _ = std::fs::remove_dir_all(&tmp_dir);
            let version = natmap_version_of(&binary_path);
            if let Some(ver) = &version {
                tracing::info!("natmap 安装成功，版本: {ver}");
            } else {
                tracing::info!("natmap 安装成功");
            }
            Ok(json!({ "success": true, "version": version }))
        })();

        result.map_err(|e| {
            tracing::error!("natmap 安装失败: {e}");
            ApiError::biz(message(lang, "stun.natmapInstallFailed", &[("error", &e)]))
        })
    }

    pub fn nat_check(&self) -> Value {
        crate::nat_check::default_nat_check_json()
    }

    /// 测试/离线注入版本：使用给定 STUN 配置探测。
    pub fn nat_check_with(&self, cfg: &crate::nat_check::NatCheckConfig) -> Value {
        let (tcp, udp) = crate::nat_check::check_nat(cfg);
        crate::nat_check::result_to_json(tcp, udp)
    }

    fn load_stun(&self) -> Value {
        let path = self.layout.stun_file();
        let mut out = Map::new();
        if let Ok(text) = std::fs::read_to_string(path) {
            if let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) {
                for (k, v) in map {
                    if let Value::String(s) = v {
                        out.insert(k, serde_json::from_str(&s).unwrap_or(Value::String(s)));
                    } else {
                        out.insert(k, v);
                    }
                }
            }
        }
        Value::Object(out)
    }

    fn save_stun_configs(&self, value: &Value) -> std::io::Result<()> {
        let path = self.layout.stun_file();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut buf = Vec::new();
        let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
        let mut ser = serde_json::Serializer::with_formatter(&mut buf, formatter);
        value.serialize(&mut ser).map_err(std::io::Error::other)?;
        std::fs::write(path, buf)
    }

    fn running_dir(&self, id: &str) -> PathBuf {
        self.layout.stun_running_dir(id)
    }

    fn cleanup_running_dir(&self, id: &str) {
        let dir = self.running_dir(id);
        if dir.exists() {
            tracing::info!("清理运行目录: {}", dir.display());
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    fn natmap_binary(&self) -> Option<PathBuf> {
        let path = self.layout.natmap_bin();
        if path.exists() {
            Some(path)
        } else {
            None
        }
    }

    fn build_callback_script(&self, config: &Value, lang: Lang) -> Result<PathBuf, String> {
        let config_id = cfg_id(config);
        let running_dir = self.running_dir(&config_id);
        std::fs::create_dir_all(&running_dir).map_err(|e| e.to_string())?;
        let mapping_file = running_dir.join("mapping.json");
        let error_file = running_dir.join("error.txt");
        let callback_log = self
            .layout
            .log_dir()
            .join("stun")
            .join(format!("stun-{config_id}.log"));
        let callback_log_dir = callback_log
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        std::fs::create_dir_all(&callback_log_dir).map_err(|e| e.to_string())?;
        let listen_protocol = config
            .get("stunConfig")
            .and_then(|s| s.get("listenProtocol"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if listen_protocol.is_empty() {
            return Err(message(lang, "stun.listenProtocolRequired", &[]));
        }

        let change = config.get("changeConfig");
        let mut callback_params: Vec<(String, String)> = Vec::new();
        let mut dns_script_dst: Option<PathBuf> = None;
        if change
            .and_then(|c| c.get("dnsProvider"))
            .and_then(|v| v.as_str())
            == Some("dynv6")
        {
            let domain = change
                .and_then(|c| c.get("domain"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let token = change
                .and_then(|c| c.get("httpToken"))
                .and_then(|v| v.as_str())
                .unwrap_or("");
            if !domain.is_empty() && !token.is_empty() {
                let parts: Vec<&str> = domain.split('.').collect();
                let zone = if parts.len() >= 3 {
                    parts[parts.len() - 3..].join(".")
                } else {
                    parts.join(".")
                };
                let record_name = domain
                    .strip_suffix(&zone)
                    .unwrap_or(domain)
                    .trim_end_matches('.')
                    .to_string();
                if !zone.is_empty() {
                    let script_name = format!(
                        "update_dns_dynv6.{}",
                        if cfg!(windows) { "bat" } else { "sh" }
                    );
                    let src = self.layout.assets_dir().join(&script_name);
                    let dst = self.layout.stun_dir().join(&script_name);
                    if src.exists() {
                        std::fs::copy(&src, &dst).map_err(|e| e.to_string())?;
                        #[cfg(windows)]
                        {
                            let raw = std::fs::read(&dst).map_err(|e| e.to_string())?;
                            if !raw.starts_with(b"\xef\xbb\xbf") {
                                let mut with_bom = b"\xef\xbb\xbf".to_vec();
                                with_bom.extend_from_slice(&raw);
                                std::fs::write(&dst, with_bom).map_err(|e| e.to_string())?;
                            }
                        }
                        set_executable(&dst);
                        dns_script_dst = Some(dst);
                        callback_params.push(("zone".into(), zone));
                        callback_params.push(("record_name".into(), record_name));
                        callback_params.push(("http_token".into(), token.to_string()));
                    }
                }
            }
        }

        let mapping_json = "{\"public_addr\":\"%1\",\"public_port\":\"%2\",\"ip4p\":\"%3\",\"private_port\":\"%4\",\"protocol\":\"%5\",\"private_addr\":\"%6\"}";
        let log_s = callback_log.to_string_lossy().to_string();
        let map_s = mapping_file.to_string_lossy().to_string();
        let err_s = error_file.to_string_lossy().to_string();

        let content = if cfg!(windows) {
            let mut s = format!(
                "@echo off\r\nchcp 65001 >nul\r\nsetlocal enabledelayedexpansion\r\nif not exist \"{}\" mkdir \"{}\"\r\nfor /f \"usebackq delims=\" %%I in (`powershell -NoProfile -Command \"(Get-Date).ToString('yyyy-MM-dd HH:mm:ss')\"`) do set \"TS=%%I\"\r\nset CHANGED=1\r\nif exist \"{map_s}\" (\r\n    powershell -NoProfile -Command \"$j = Get-Content '{map_s}' -Raw | ConvertFrom-Json; if ($j.public_addr -eq '%1' -and $j.public_port -eq '%2') {{ exit 0 }} else {{ exit 1 }}\"\r\n    if errorlevel 1 set CHANGED=0\r\n)\r\n>> \"{log_s}\" 2>&1 echo !TS! [natmap-callback] started: public_addr=%1 public_port=%2 ip4p=%3 private_port=%4 protocol=%5 private_addr=%6\r\n",
                callback_log_dir.to_string_lossy(),
                callback_log_dir.to_string_lossy()
            );
            if let Some(dns) = &dns_script_dst {
                let dns_s = dns.to_string_lossy().to_string();
                let mut cb_cmd =
                    format!("\"{dns_s}\" -protocol \"{listen_protocol}\" -ip \"%1\" -port \"%2\"");
                for (k, v) in &callback_params {
                    cb_cmd.push_str(&format!(" -{k} \"{v}\""));
                }
                s.push_str(&format!(
                    "if !CHANGED!==1 (\r\n    echo {mapping_json}> \"{map_s}\"\r\n    >> \"{log_s}\" 2>&1 echo !TS! [natmap-callback] triggering DNS update...\r\n    if exist \"{dns_s}\" (\r\n        set \"DNS_RESULT_FILE=%TEMP%\\dns_result_!RANDOM!.txt\"\r\n        call {cb_cmd} > \"!DNS_RESULT_FILE!\" 2>> \"{log_s}\"\r\n        set DNS_RC=!ERRORLEVEL!\r\n        >> \"{log_s}\" 2>&1 echo !TS! [natmap-callback] DNS update exit code=!DNS_RC!\r\n        if !DNS_RC!==0 (\r\n            if exist \"!DNS_RESULT_FILE!\" (\r\n                set /p DNS_RECORD=<\"!DNS_RESULT_FILE!\"\r\n                powershell -NoProfile -Command \"$j=Get-Content '{map_s}' -Raw|ConvertFrom-Json; $j|Add-Member -NotePropertyValue \\\"!DNS_RECORD!\\\" -NotePropertyName 'dns_record'; $j|ConvertTo-Json -Compress|Set-Content '{map_s}'\"\r\n                >> \"{log_s}\" 2>&1 echo !TS! [natmap-callback] DNS record updated: !DNS_RECORD!\r\n            )\r\n        ) else (\r\n            >> \"{err_s}\" echo !TS! [natmap-callback] DNS update failed with exit code !DNS_RC!\r\n        )\r\n        del \"!DNS_RESULT_FILE!\" 2>nul\r\n    ) else (\r\n        >> \"{log_s}\" 2>&1 echo !TS! [natmap-callback] DNS script not found: {dns_s}\r\n    )\r\n) else (\r\n    >> \"{log_s}\" 2>&1 echo !TS! [natmap-callback] public addr/port unchanged, skipping DNS update\r\n)\r\n"
                ));
            } else {
                s.push_str(&format!("echo {mapping_json}> \"{map_s}\"\r\n>> \"{log_s}\" 2>&1 echo !TS! [natmap-callback] DNS update skipped (no zone/token configured)\r\n"));
            }
            s.push_str(&format!(">> \"{log_s}\" 2>&1 echo !TS! [natmap-callback] completed\r\npowershell -NoProfile -Command \"Get-Content '{log_s}' | Select-Object -Last 1000 | Set-Content '{log_s}'\"\r\nif exist \"{err_s}\" powershell -NoProfile -Command \"Get-Content '{err_s}' | Select-Object -Last 10 | Set-Content '{err_s}'\"\r\n"));
            s
        } else {
            let mut s = format!(
                "#!/bin/sh\nmkdir -p \"$(dirname \"{log_s}\")\"\nts() {{ date '+%Y-%m-%d %H:%M:%S'; }}\n>> \"{log_s}\" echo \"$(ts) [natmap-callback] started: public_addr=$1 public_port=$2 ip4p=$3 private_port=$4 protocol=$5 private_addr=$6\"\nCHANGED=1\nif [ -f \"{map_s}\" ]; then\n    OLD_ADDR=$(sed -n 's/.*\"public_addr\":\"\\([^\"]*\\)\".*/\\1/p' \"{map_s}\" 2>/dev/null)\n    OLD_PORT=$(sed -n 's/.*\"public_port\":\"\\([^\"]*\\)\".*/\\1/p' \"{map_s}\" 2>/dev/null)\n    if [ \"$OLD_ADDR\" = \"$1\" ] && [ \"$OLD_PORT\" = \"$2\" ]; then\n        CHANGED=0\n    fi\nfi\n"
            );
            let json_line = format!("echo '{{\"public_addr\":\"'$1'\",\"public_port\":\"'$2'\",\"ip4p\":\"'$3'\",\"private_port\":\"'$4'\",\"protocol\":\"'$5'\",\"private_addr\":\"'$6'\"}}' > \"{map_s}\"");
            if let Some(dns) = &dns_script_dst {
                let dns_s = dns.to_string_lossy().to_string();
                let mut cb_cmd =
                    format!("\"{dns_s}\" -protocol \"{listen_protocol}\" -ip \"$1\" -port \"$2\"");
                for (k, v) in &callback_params {
                    cb_cmd.push_str(&format!(" -{k} \"{v}\""));
                }
                s.push_str(&format!("if [ $CHANGED -eq 1 ]; then\n    {json_line}\n    >> \"{log_s}\" echo \"$(ts) [natmap-callback] triggering DNS update...\"\n    if [ -f \"{dns_s}\" ]; then\n        DNS_RECORD=$({cb_cmd} 2>> \"{log_s}\")\n        RC=$?\n        >> \"{log_s}\" echo \"$(ts) [natmap-callback] DNS update exit code=$RC\"\n        if [ $RC -eq 0 ]; then\n            if [ -n \"$DNS_RECORD\" ]; then\n                sed -i \"s|}}$|,\\\"dns_record\\\":\\\"${{DNS_RECORD}}\\\"}}|\" \"{map_s}\"\n                >> \"{log_s}\" echo \"$(ts) [natmap-callback] DNS record updated: $DNS_RECORD\"\n            fi\n        else\n            echo \"$(ts) [natmap-callback] DNS update failed with exit code $RC\" >> \"{err_s}\"\n        fi\n    else\n        >> \"{log_s}\" echo \"$(ts) [natmap-callback] DNS script not found: {dns_s}\"\n    fi\nelse\n    >> \"{log_s}\" echo \"$(ts) [natmap-callback] public addr/port unchanged, skipping DNS update\"\nfi\n"));
            } else {
                s.push_str(&format!("{json_line}\n>> \"{log_s}\" echo \"$(ts) [natmap-callback] DNS update skipped (no zone/token configured)\"\n"));
            }
            s.push_str(&format!(">> \"{log_s}\" echo \"$(ts) [natmap-callback] completed\"\ntail -n 1000 \"{log_s}\" > \"{log_s}.tmp\" && mv \"{log_s}.tmp\" \"{log_s}\"\n[ -f \"{err_s}\" ] && tail -n 10 \"{err_s}\" > \"{err_s}.tmp\" && mv \"{err_s}.tmp\" \"{err_s}\"\n"));
            s
        };

        let path = running_dir.join(if cfg!(windows) {
            "callback.bat"
        } else {
            "callback.sh"
        });
        write_script(&path, &content)?;
        tracing::info!("生成 natmap 回调脚本: {}", path.display());
        Ok(path)
    }

    fn build_launcher_script(&self, id: &str, natmap_cmd: &[String]) -> Result<PathBuf, String> {
        let running_dir = self.running_dir(id);
        std::fs::create_dir_all(&running_dir).map_err(|e| e.to_string())?;
        let error_file = running_dir.join("error.txt");
        let cmd_str: Vec<String> = natmap_cmd
            .iter()
            .map(|x| {
                if x.contains(' ') {
                    format!("\"{x}\"")
                } else {
                    x.clone()
                }
            })
            .collect();
        let cmd_joined = cmd_str.join(" ");
        let ef = error_file.to_string_lossy();

        let content = if cfg!(windows) {
            format!("@echo off\r\nchcp 65001 >nul\r\nset \"EF={ef}\"\r\n:loop\r\n{cmd_joined} 2>&1 1>NUL | powershell -NoProfile -Command \"$ring=@(); $ef=$env:EF; while(($line=[Console]::In.ReadLine()) -ne $null){{ $ts=Get-Date -Format 'yyyy-MM-dd HH:mm:ss'; $ring+=($ts+' '+$line); if($ring.Count -gt 4){{$ring=$ring[-4..-1]}}; $utf8=[System.Text.UTF8Encoding]::new($false); [IO.File]::WriteAllLines($ef, $ring, $utf8) }}\"\r\nping -n 61 127.0.0.1 >nul\r\ngoto loop\r\n")
        } else {
            format!("#!/bin/sh\n> \"{ef}\"\n{cmd_joined} 2>&1 >/dev/null | while IFS= read -r line; do\n    echo \"$(date '+%Y-%m-%d %H:%M:%S') $line\" >> \"{ef}\"\n    tail -n 4 \"{ef}\" > \"{ef}.tmp\" && mv \"{ef}.tmp\" \"{ef}\"\ndone\n")
        };
        let path = running_dir.join(if cfg!(windows) {
            "launcher.bat"
        } else {
            "launcher.sh"
        });
        write_script(&path, &content)?;
        tracing::info!("生成 natmap 启动器脚本: {}", path.display());
        Ok(path)
    }
}

fn write_script(path: &Path, content: &str) -> Result<(), String> {
    let mut bytes = Vec::new();
    if cfg!(windows) {
        bytes.extend_from_slice(b"\xef\xbb\xbf");
    }
    bytes.extend_from_slice(content.as_bytes());
    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    set_executable(path);
    Ok(())
}

fn set_executable(_path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(_path, std::fs::Permissions::from_mode(0o755));
    }
}

fn natmap_version_of(bin: &Path) -> Option<String> {
    // 隐藏控制台窗口：Windows 桌面壳无控制台，直接派生 natmap.exe 会闪黑窗
    let out = eui_process::command::hidden_command(bin)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .output()
        .ok()?;
    let stderr = String::from_utf8_lossy(&out.stderr);
    let last_line = stderr
        .trim()
        .lines()
        .last()
        .unwrap_or("")
        .trim()
        .to_string();
    let idx = last_line.find("Version:")?;
    let rest = last_line[idx + "Version:".len()..].trim_start();
    let token: String = rest.chars().take_while(|c| !c.is_whitespace()).collect();
    if token.is_empty() {
        None
    } else {
        Some(token)
    }
}

fn process_status(pid_file: &Path) -> bool {
    if let Ok(text) = std::fs::read_to_string(pid_file) {
        if let Some(first) = text.split_whitespace().next() {
            if let Ok(pid) = first.parse::<u32>() {
                if eui_process::pid::is_alive(pid) {
                    return true;
                }
            }
        }
        let _ = std::fs::remove_file(pid_file);
    }
    false
}

fn stop_by_pid_file(pid_file: &Path) {
    if let Ok(text) = std::fs::read_to_string(pid_file) {
        if let Some(first) = text.split_whitespace().next() {
            if let Ok(pid) = first.parse::<u32>() {
                let _ = eui_process::stop::stop_process(pid);
            }
        }
    }
    let _ = std::fs::remove_file(pid_file);
}

fn start_managed(pid_file: &Path, argv: &[String]) -> Result<(), String> {
    if process_status(pid_file) {
        return Ok(());
    }
    let refs: Vec<&str> = argv.iter().map(|s| s.as_str()).collect();
    let child_pid =
        eui_process::spawn::spawn_detached(refs[0], &refs[1..]).map_err(|e| e.to_string())?;
    eui_process::pid::write_pid_file(pid_file, child_pid).map_err(|e| e.to_string())?;
    std::thread::sleep(Duration::from_secs(2));
    if !eui_process::pid::is_alive(child_pid) {
        let _ = std::fs::remove_file(pid_file);
        return Err("Failed to start".to_string());
    }
    Ok(())
}

fn required_id(params: &Value, lang: Lang) -> Result<String, ApiError> {
    let id = params.get("id").map(scalar_from_val).unwrap_or_default();
    if id.trim().is_empty() {
        Err(ApiError::biz(message(lang, "stun.idRequired", &[])))
    } else {
        Ok(id)
    }
}

fn cfg_id(config: &Value) -> String {
    config
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string()
}

fn scalar_str(v: Option<&Value>) -> String {
    v.map(scalar_from_val).unwrap_or_default()
}

fn scalar_from_val(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        _ => String::new(),
    }
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stun_crud_and_conflict_checks() {
        let base =
            std::env::temp_dir().join(format!("eui-stun-test-{}", crate::download::random_id(8)));
        let _ = std::fs::remove_dir_all(&base);
        let layout = Layout::new(&base);
        let svc = StunService::new(&layout);
        // 离线配置探测返回 unknown/unknown 且不触网。
        assert_eq!(
            svc.nat_check_with(&crate::nat_check::NatCheckConfig::offline()),
            json!({"tcp": "unknown", "udp": "unknown"})
        );

        let cfg = json!({
            "stunConfig": { "listenProtocol": "ws", "listenPort": 18080 }
        });
        let saved = svc
            .save_stun(&json!({ "config": cfg }), Lang::ZhCn)
            .unwrap();
        let id = saved["id"].as_str().unwrap().to_string();
        assert_eq!(id.len(), 8);

        // 字符串形式的 value 也应兼容解析
        let raw = std::fs::read_to_string(layout.stun_file()).unwrap();
        assert!(raw.contains("    \"stunConfig\""));

        // Same mapped listen protocol + port conflict
        let dup = json!({ "stunConfig": { "listenProtocol": "tcp", "listenPort": 18080 } });
        let err = svc
            .save_stun(&json!({ "config": dup }), Lang::ZhCn)
            .unwrap_err();
        assert_eq!(err.status, 200);

        // tcp/ws conflict with tcp, udp does not
        let udp = json!({ "stunConfig": { "listenProtocol": "udp", "listenPort": 18080 } });
        let saved2 = svc
            .save_stun(&json!({ "config": udp }), Lang::ZhCn)
            .unwrap();
        let id2 = saved2["id"].as_str().unwrap().to_string();
        assert_ne!(id, id2);

        let list = svc.list_stun();
        assert_eq!(list.as_array().unwrap().len(), 2);
        assert_eq!(list[0]["running"], json!(false));

        svc.delete_stun(&json!({ "id": id }), Lang::ZhCn).unwrap();
        assert_eq!(svc.list_stun().as_array().unwrap().len(), 1);
        assert_eq!(
            svc.delete_stun(&json!({ "id": "missing" }), Lang::ZhCn)
                .unwrap_err()
                .status,
            200
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn stop_all_stops_running_disabled_config_and_preserves_status() {
        let base = std::env::temp_dir().join(format!(
            "eui-stun-stopall-{}",
            crate::download::random_id(8)
        ));
        let _ = std::fs::remove_dir_all(&base);
        let layout = Layout::new(&base);
        let svc = StunService::new(&layout);
        let configs = json!({
            "disabled": {
                "id": "disabled",
                "status": 0,
                "stunConfig": { "listenProtocol": "ws", "listenPort": 18080 }
            },
            "enabled": {
                "id": "enabled",
                "status": 1,
                "stunConfig": { "listenProtocol": "udp", "listenPort": 18081 }
            }
        });
        svc.save_stun_configs(&configs).unwrap();

        let running_dir = layout.stun_running_dir("disabled");
        std::fs::create_dir_all(&running_dir).unwrap();
        let (program, args) = if cfg!(windows) {
            ("ping", vec!["-n", "30", "127.0.0.1"])
        } else {
            ("sleep", vec!["30"])
        };
        let pid = eui_process::spawn::spawn_detached(program, &args).unwrap();
        eui_process::pid::write_pid_file(&running_dir.join("pid.txt"), pid).unwrap();
        assert!(eui_process::pid::is_alive(pid));

        svc.stop_all();

        assert!(!eui_process::pid::is_alive(pid));
        assert!(!running_dir.exists());
        let after = svc.load_stun();
        assert_eq!(after["disabled"]["status"], json!(0));
        assert_eq!(after["enabled"]["status"], json!(1));

        let _ = std::fs::remove_dir_all(&base);
    }
}
