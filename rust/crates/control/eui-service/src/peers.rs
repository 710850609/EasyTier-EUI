//! 公共节点与节点测速（对齐 `backend/actions/peers.py`）。

use std::collections::HashSet;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eui_config::settings::AppSettings;
use eui_config::Layout;
use eui_et::EtFacade;
use eui_http::dispatcher::{ApiError, Lang};
use eui_http::response::Response;
use serde_json::{json, Map, Value};

use crate::i18n::message;

const PEER_CACHE_TTL_MS: i64 = 60_000;
const EUI_PEER_META_URL: &str =
    "https://raw.githubusercontent.com/710850609/EasyTier-EUI/refs/heads/main/configs/peers.json";

pub struct PeersService<'a> {
    layout: &'a Layout,
    facade: &'a EtFacade,
}

impl<'a> PeersService<'a> {
    pub fn new(layout: &'a Layout, facade: &'a EtFacade) -> Self {
        Self { layout, facade }
    }

    pub fn check_peers(&self, params: &Value, lang: Lang) -> Result<Response, ApiError> {
        let profile = str_param(params, "profile").unwrap_or_default();
        let mut peer_list = self.public_peers(Some(profile), false, lang)?;
        if peer_list.is_empty() {
            peer_list = self.public_peers(Some(profile), true, lang)?;
        }
        let uris: Vec<String> = peer_list
            .iter()
            .filter_map(|p| p.get("uri").and_then(|u| u.as_str()).map(str::to_string))
            .collect();
        let result = self
            .facade
            .check_peers(uris, Duration::from_secs(8))
            .map_err(server_error)?;
        tracing::debug!(
            "节点检测结果: success={} fail={}",
            result.success.len(),
            result.fail.len()
        );

        for peer in &mut peer_list {
            let uri = peer
                .get("uri")
                .and_then(|u| u.as_str())
                .unwrap_or("")
                .to_string();
            if let Some(reach) = result.success.get(&uri) {
                if let Some(obj) = peer.as_object_mut() {
                    obj.insert("status".into(), json!(1));
                    obj.insert("relay".into(), json!(reach.relay));
                    obj.insert("latency".into(), json!(reach.latency));
                    obj.insert("hostname".into(), json!(reach.hostname));
                }
            } else if let Some(obj) = peer.as_object_mut() {
                obj.insert("status".into(), json!(0));
                obj.insert("relay".into(), json!(-1));
                obj.insert("latency".into(), json!(-1));
            }
        }
        let saved = save_peer_check_result(&self.layout.peer_check_result_file(), peer_list, true)
            .map_err(server_error)?;
        Ok(Response::json(0, Value::Array(saved)))
    }

    pub fn public_peers(
        &self,
        profile: Option<&str>,
        refresh: bool,
        lang: Lang,
    ) -> Result<Vec<Value>, ApiError> {
        let mut peers = self.get_public_peers(refresh, lang)?;
        let mut uri_set: HashSet<String> = peers
            .iter()
            .filter_map(|p| p.get("uri").and_then(|u| u.as_str()).map(str::to_string))
            .collect();

        let file_name = match profile {
            Some(p) if !p.is_empty() => p.to_string(),
            _ => "default.toml".to_string(),
        };
        let config_file = self.layout.et_config_file(&file_name);
        if Path::new(&config_file).exists() {
            match std::fs::read_to_string(&config_file) {
                Ok(text) => match text.parse::<toml_edit::DocumentMut>() {
                    Ok(doc) => {
                        if let Some(arr) = doc.get("peer").and_then(|i| i.as_array_of_tables()) {
                            for table in arr {
                                let Some(uri) = table
                                    .get("uri")
                                    .and_then(|v| v.as_str())
                                    .map(str::to_string)
                                else {
                                    continue;
                                };
                                if !uri_set.contains(&uri) {
                                    uri_set.insert(uri.clone());
                                    peers.insert(
                                        0,
                                        json!({
                                            "uri": uri,
                                            "src_uri": uri,
                                            "relay": -1,
                                            "latency": -1,
                                            "status": -1,
                                            "owner": "",
                                        }),
                                    );
                                }
                            }
                        }
                    }
                    Err(e) => tracing::error!("解析配置文件失败: {e}"),
                },
                Err(e) => tracing::error!("解析配置文件失败: {e}"),
            }
        }
        Ok(peers)
    }

    pub fn set_eui_peer_source(&self, params: &Value, lang: Lang) -> Result<Response, ApiError> {
        let source = str_param(params, "source")
            .unwrap_or_default()
            .to_lowercase();
        let mark = self.layout.test_peer_source_file();
        if source == "test" {
            if let Some(parent) = mark.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let _ = std::fs::write(&mark, "");
            tracing::info!("启用测试节点源");
        } else {
            if mark.exists() {
                let _ = std::fs::remove_file(&mark);
            }
            tracing::info!("禁用测试节点源");
        }
        let _ = std::fs::remove_file(self.layout.peer_check_result_file());
        let _ = std::fs::remove_file(self.layout.peer_meta_file());
        let _ = self.get_public_peers(true, lang)?;
        Ok(Response::json(0, Value::Null))
    }

    pub fn get_eui_peer_source(&self) -> Value {
        let source = if self.layout.test_peer_source_file().exists() {
            "test"
        } else {
            ""
        };
        json!({ "source": source })
    }

    pub fn get_peer_source(&self) -> Value {
        let settings = self.load_settings();
        let list = settings
            .peer_source
            .unwrap_or_else(|| vec!["_eui".to_string()]);
        json!(list)
    }

    pub fn set_peer_source(&self, params: &Value, lang: Lang) -> Result<Response, ApiError> {
        let list: Vec<String> = params
            .get("peer_source")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let mut settings = self.load_settings();
        settings.peer_source = Some(list.clone());
        settings
            .save(&self.layout.setting_file())
            .map_err(server_error)?;
        tracing::info!("更新节点源: {list:?}");
        let _ = std::fs::remove_file(self.layout.peer_check_result_file());
        let _ = std::fs::remove_file(self.layout.peer_meta_file());
        let _ = self.get_public_peers(true, lang)?;
        Ok(Response::json(0, Value::Null))
    }

    fn get_public_peers(&self, refresh: bool, lang: Lang) -> Result<Vec<Value>, ApiError> {
        let mut result: Vec<Value> = Vec::new();
        let meta_file = self.layout.peer_meta_file();
        let check_file = self.layout.peer_check_result_file();
        let mut meta_data: Option<Value> = None;

        if refresh || !meta_file.exists() {
            meta_data = Some(self.download_peers(lang)?);
        }

        if !refresh && check_file.exists() {
            if let Ok(text) = std::fs::read_to_string(&check_file) {
                if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(&text) {
                    for item in items {
                        result.push(normalize_check_result(&item));
                    }
                }
            }
        }

        if !result.is_empty() {
            return Ok(result);
        }

        let meta = match meta_data {
            Some(v) => v,
            None => {
                let text = std::fs::read_to_string(&meta_file).map_err(server_error)?;
                serde_json::from_str::<Value>(&text).map_err(server_error)?
            }
        };
        let mut uri_set: HashSet<String> = HashSet::new();
        if let Some(peers_obj) = meta.get("peers").and_then(|v| v.as_object()) {
            for (uri, item) in peers_obj {
                let real_uri = item
                    .get("uri")
                    .and_then(|u| u.as_str())
                    .unwrap_or("")
                    .trim()
                    .to_string();
                let status_ok = item.get("status").and_then(|s| s.as_i64()) == Some(1);
                if !real_uri.is_empty() && status_ok && !uri_set.contains(uri) {
                    uri_set.insert(uri.clone());
                    let owner = item
                        .get("owner")
                        .cloned()
                        .unwrap_or_else(|| Value::String(String::new()));
                    let dynamic = Value::Bool(!real_uri.is_empty() && uri != &real_uri);
                    result.push(json!({
                        "uri": uri,
                        "src_uri": real_uri,
                        "relay": -1,
                        "latency": -1,
                        "status": -1,
                        "owner": owner,
                        "dynamic": dynamic,
                        "hostname": Value::Null,
                    }));
                }
            }
        }
        sort_peers(&mut result);
        write_pretty_json(&check_file, &Value::Array(result.clone())).map_err(server_error)?;
        Ok(result)
    }

    fn download_peers(&self, lang: Lang) -> Result<Value, ApiError> {
        let meta_file = self.layout.peer_meta_file();
        if let Ok(text) = std::fs::read_to_string(&meta_file) {
            if let Ok(data) = serde_json::from_str::<Value>(&text) {
                let diff = now_ms()
                    - data
                        .get("downloadTime")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0);
                if diff < PEER_CACHE_TTL_MS {
                    tracing::info!(
                        "节点元数据 {diff} ms前下载，未超过缓存时间 {PEER_CACHE_TTL_MS} ms，直接使用"
                    );
                    return Ok(data);
                }
            }
        }

        let sources = match self.load_settings().peer_source {
            Some(list) => list,
            None => vec!["_eui".to_string()],
        };
        let mut customs: Vec<String> = Vec::new();
        let mut exists_eui = false;
        for item in sources {
            if item == "_eui" {
                exists_eui = true;
            } else {
                customs.push(item);
            }
        }

        let mut data = Value::Object(Map::new());
        if exists_eui {
            let mut url = EUI_PEER_META_URL.to_string();
            if self.layout.test_peer_source_file().exists() {
                url = url.replace(".json", "-test.json");
            }
            let fetched = crate::download::download_raw_file_with_layout(
                self.layout,
                &url,
                Duration::from_secs(10),
            )
            .map_err(|e| {
                tracing::warn!("获取节点元数据失败: {e}");
                ApiError::biz(message(lang, "peers.fetch_failed", &[("error", &e)]))
            })?;
            let mut obj = crate::download::parse_json_or_string(&fetched)
                .and_then(|v| v.as_object().map(|o| Value::Object(o.clone())))
                .ok_or_else(|| {
                    tracing::warn!("解析节点元数据失败: invalid peer meta json");
                    ApiError::biz(message(
                        lang,
                        "peers.fetch_failed",
                        &[("error", "invalid peer meta json")],
                    ))
                })?;
            if let Some(map) = obj.as_object_mut() {
                map.insert("downloadTime".into(), json!(now_ms()));
            }
            data = obj;
        }

        if data.get("peers").is_none() {
            if let Some(map) = data.as_object_mut() {
                map.insert("peers".into(), json!({}));
            }
        }
        if let Some(peers) = data.get_mut("peers").and_then(|p| p.as_object_mut()) {
            for item in customs {
                peers.insert(
                    item.clone(),
                    json!({ "status": 1, "uri": item, "owner": Value::Null, "dynamic": false }),
                );
            }
        }
        write_pretty_json(&meta_file, &data).map_err(server_error)?;
        Ok(data)
    }

    fn load_settings(&self) -> AppSettings {
        AppSettings::load(&self.layout.setting_file()).unwrap_or_default()
    }
}

fn str_param<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params.get(key).and_then(|v| v.as_str())
}

fn normalize_check_result(item: &Value) -> Value {
    let get = |k: &str, default: Value| item.get(k).cloned().unwrap_or(default);
    json!({
        "uri": get("uri", json!("")),
        "src_uri": get("src_uri", json!("")),
        "relay": get("relay", json!(-1)),
        "latency": get("latency", json!(-1)),
        "status": get("status", json!(-1)),
        "owner": get("owner", json!("")),
        "dynamic": item.get("dynamic").cloned().unwrap_or(Value::Null),
        "hostname": item.get("hostname").cloned().unwrap_or(Value::Null),
    })
}

fn save_peer_check_result(
    path: &Path,
    mut peers: Vec<Value>,
    sort: bool,
) -> std::io::Result<Vec<Value>> {
    if sort {
        sort_peers(&mut peers);
    }
    write_pretty_json(path, &Value::Array(peers.clone()))?;
    Ok(peers)
}

fn sort_peers(peers: &mut [Value]) {
    let key = |v: &Value| {
        let status = v.get("status").and_then(|s| s.as_i64()).unwrap_or(0);
        let latency = v.get("latency").and_then(|s| s.as_i64()).unwrap_or(0);
        let src = v
            .get("src_uri")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        let uri = v
            .get("uri")
            .and_then(|s| s.as_str())
            .unwrap_or("")
            .to_string();
        (-status, latency, src, uri)
    };
    peers.sort_by_key(key);
}

fn write_pretty_json(path: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string());
    std::fs::write(path, text)
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn server_error(err: impl std::fmt::Display) -> ApiError {
    let text = err.to_string();
    ApiError::new(
        500,
        if text.is_empty() {
            "服务器内部错误，请稍后重试".to_string()
        } else {
            text
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use eui_et::models::PeerCheckResult;

    #[test]
    fn sort_order_matches_python() {
        let mut peers = vec![
            json!({"uri":"b","src_uri":"b","status":1,"latency":50}),
            json!({"uri":"a","src_uri":"a","status":1,"latency":10}),
            json!({"uri":"c","src_uri":"c","status":0,"latency":-1}),
        ];
        sort_peers(&mut peers);
        assert_eq!(peers[0]["uri"], "a");
        assert_eq!(peers[1]["uri"], "b");
        assert_eq!(peers[2]["uri"], "c");
    }

    #[test]
    fn custom_peer_source_works_offline() {
        let dir = std::env::temp_dir().join(format!("eui-peers-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let layout = Layout::new(&dir);
        let settings = AppSettings {
            peer_source: Some(vec!["tcp://1.2.3.4:11010".to_string()]),
            ..Default::default()
        };
        settings.save(&layout.setting_file()).unwrap();

        let facade = EtFacade::new(Box::new(StubAdapter));
        let svc = PeersService::new(&layout, &facade);
        let peers = svc.public_peers(None, false, Lang::ZhCn).unwrap();
        assert_eq!(peers.len(), 1);
        assert_eq!(peers[0]["uri"], "tcp://1.2.3.4:11010");
        assert_eq!(peers[0]["status"], -1);

        // check_peers 会写入排序后的检查结果文件。
        let res = svc.check_peers(&json!({}), Lang::ZhCn).unwrap();
        match res.body {
            eui_http::response::Body::Json(v) => {
                assert_eq!(v["data"][0]["status"], 1);
            }
            _ => panic!("expected json"),
        }
        assert!(layout.peer_check_result_file().exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    struct StubAdapter;
    impl eui_et::EtAdapter for StubAdapter {
        fn backend(&self) -> eui_et::CoreBackend {
            eui_et::CoreBackend::Process
        }
        fn get_version(&self) -> Result<String, eui_domain::CoreError> {
            Ok("2.7.0".into())
        }
        fn start_network(
            &self,
            _toml_path: &Path,
            _instance: &eui_domain::InstanceId,
        ) -> Result<(), eui_domain::CoreError> {
            Ok(())
        }
        fn stop_network(
            &self,
            _instance: &eui_domain::InstanceId,
        ) -> Result<(), eui_domain::CoreError> {
            Ok(())
        }
        fn status(
            &self,
            _instance: &eui_domain::InstanceId,
        ) -> Result<bool, eui_domain::CoreError> {
            Ok(false)
        }
        fn get_peers(
            &self,
            _instance: &eui_domain::InstanceId,
            _opts: eui_et::models::PeerQuery,
        ) -> Result<Vec<eui_et::models::PeerView>, eui_domain::CoreError> {
            Ok(vec![])
        }
        fn check_peers(
            &self,
            uris: Vec<String>,
            _max_wait: Duration,
        ) -> Result<PeerCheckResult, eui_domain::CoreError> {
            let mut success = std::collections::BTreeMap::new();
            for u in &uris {
                success.insert(
                    u.clone(),
                    eui_et::models::PeerReach {
                        relay: true,
                        hostname: "node".into(),
                        uri: u.clone(),
                        latency: 12,
                        dynamic: false,
                    },
                );
            }
            Ok(PeerCheckResult {
                success,
                fail: vec![],
            })
        }
        fn change_log_level(
            &self,
            _level: eui_et::models::LogLevel,
        ) -> Result<(), eui_domain::CoreError> {
            Ok(())
        }
        fn get_logs(
            &self,
            _query: eui_et::models::LogQuery,
        ) -> Result<eui_et::models::LogPage, eui_domain::CoreError> {
            Ok(eui_et::models::LogPage {
                lines: String::new(),
                offset: 0,
                appending: false,
            })
        }
    }
}
