//! 配置 CRUD（对齐 `actions/configs.py`）。

use std::path::PathBuf;

use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use serde::Serialize;
use serde_json::{json, Map, Value};
use toml_edit::{DocumentMut, Item, Table, Value as TomlValue};

use crate::et_run_info;

#[derive(Debug, Clone, Serialize)]
pub struct ConfigFileEntry {
    pub name: String,
    pub profile: String,
    pub autostart: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseTomlError {
    Empty,
    NetworkNameRequired,
    Parse(String),
}

pub struct ConfigService<'a> {
    layout: &'a Layout,
}

impl<'a> ConfigService<'a> {
    pub fn new(layout: &'a Layout) -> Self {
        Self { layout }
    }

    pub fn layout(&self) -> &Layout {
        self.layout
    }

    /// 列出所有 `.toml` 配置文件名（升序）。
    pub fn list_config_files(&self) -> Result<Vec<String>, CoreError> {
        let dir = self.layout.config_dir();
        if !dir.exists() {
            return Ok(Vec::new());
        }
        let mut files = Vec::new();
        for entry in std::fs::read_dir(&dir)? {
            let name = entry?.file_name().to_string_lossy().to_string();
            if name.to_lowercase().ends_with(".toml") {
                files.push(name);
            }
        }
        files.sort();
        Ok(files)
    }

    /// 对齐 `configs.list_config_files`：`{name, profile, autostart}`。
    pub fn list_config_entries(&self) -> Result<Vec<ConfigFileEntry>, CoreError> {
        // 一次读取 et_run.json 快照，避免每个 profile 重复解析整个文件；
        // 列表查询不补写缺失元数据，写操作由保存配置/修改自启时显式完成。
        let run_infos = et_run_info::get_all(self.layout);
        let mut out = Vec::new();
        for profile in self.list_config_files()? {
            let name = profile
                .strip_suffix(".toml")
                .or_else(|| profile.strip_suffix(".TOML"))
                .unwrap_or(&profile)
                .to_string();
            let autostart = run_infos
                .get(&profile)
                .map(|info| info.autostart)
                .unwrap_or(false);
            out.push(ConfigFileEntry {
                name,
                profile,
                autostart,
            });
        }
        Ok(out)
    }

    /// 读取配置原始 TOML 文本。
    pub fn get(&self, instance: &InstanceId) -> Result<String, CoreError> {
        let path = self.layout.et_config_file(instance.profile());
        std::fs::read_to_string(&path)
            .map_err(|_| CoreError::ProfileNotFound(instance.profile().to_string()))
    }

    /// 读取配置并解析为 JSON 对象（对齐 `configs.get` 返回 tomlkit doc）。
    pub fn get_value(&self, instance: &InstanceId) -> Result<Value, CoreError> {
        let raw = self.get(instance)?;
        let doc = parse_document(&raw)?;
        Ok(doc_to_json(&doc))
    }

    /// 保存配置（原子写）。
    pub fn save(&self, instance: &InstanceId, content: &str) -> Result<(), CoreError> {
        let path = self.layout.et_config_file(instance.profile());
        eui_config::atomic::write_atomic(&path, content.as_bytes())?;
        Ok(())
    }

    /// 对齐 `configs.save`：合并前端 JSON 到已有 TOML（保留注释/未知字段）。
    pub fn save_config(
        &self,
        profile: &str,
        data: &Value,
        new_config: bool,
        is_running: bool,
    ) -> Result<(), CoreError> {
        tracing::info!("保存配置: {profile}");
        let path = self.layout.et_config_file(profile);
        if !new_config && is_running && path.exists() {
            backup_rollback(&path)?;
        }
        let raw = if path.exists() {
            std::fs::read_to_string(&path)?
        } else {
            String::new()
        };
        let mut doc = parse_document(&raw)?;

        // network_identity 缺失/为空时补默认值。
        let identity_missing = match doc.get("network_identity") {
            None => true,
            Some(Item::Table(t)) => t.is_empty(),
            Some(Item::Value(TomlValue::InlineTable(t))) => t.is_empty(),
            _ => false,
        };
        if identity_missing {
            let mut t = Table::new();
            t.insert("network_name", toml_edit::value(""));
            t.insert("network_secret", toml_edit::value(""));
            doc.insert("network_identity", Item::Table(t));
        }

        let mut data_obj: Map<String, Value> = data.as_object().cloned().unwrap_or_default();

        // 历史错位 key：flags.compression → data_compress_algo。
        if let Some(Value::Object(flags)) = data_obj.get_mut("flags") {
            if let Some(comp) = flags.remove("compression") {
                if comp.as_str() == Some("zstd") {
                    flags.insert("data_compress_algo".to_string(), json!(2));
                }
            }
            let is_zstd = match flags.get("data_compress_algo") {
                Some(Value::Number(n)) => n.as_i64() == Some(2),
                Some(Value::String(s)) => s == "Zstd",
                _ => false,
            };
            flags.insert(
                "data_compress_algo".to_string(),
                json!(if is_zstd { 2 } else { 1 }),
            );
        }
        if let Some(Item::Table(t)) = doc.get_mut("flags") {
            t.remove("compression");
        }

        deep_merge_table(doc.as_table_mut(), &data_obj);
        doc["instance_name"] = toml_edit::value(profile);

        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        eui_config::atomic::write_atomic(&path, doc.to_string().as_bytes())?;
        et_run_info::save(self.layout, profile, None, None, None, None)?;
        Ok(())
    }

    /// 对齐 `configs.save_toml`：解析完整 TOML 文本并写入（保留注释）。
    pub fn save_toml_text(
        &self,
        profile: &str,
        raw: &str,
        is_running: bool,
    ) -> Result<(), CoreError> {
        tracing::info!("保存配置 TOML: {profile}");
        let mut doc = parse_document(raw)?;
        let path = self.layout.et_config_file(profile);
        if is_running && path.exists() {
            backup_rollback(&path)?;
        }
        doc["instance_name"] = toml_edit::value(profile);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        eui_config::atomic::write_atomic(&path, doc.to_string().as_bytes())?;
        et_run_info::save(self.layout, profile, None, None, None, None)?;
        Ok(())
    }

    /// 删除配置（仅文件层；停服务与自启清理由调用方负责）。
    pub fn delete(&self, instance: &InstanceId) -> Result<(), CoreError> {
        let path = self.layout.et_config_file(instance.profile());
        std::fs::remove_file(&path).map_err(CoreError::from)?;
        tracing::info!("删除配置: {}", instance.profile());
        Ok(())
    }

    /// 重命名配置（`old` → `new`）。
    pub fn rename(&self, old: &InstanceId, new: &InstanceId) -> Result<(), CoreError> {
        let from = self.layout.et_config_file(old.profile());
        let to = self.layout.et_config_file(new.profile());
        std::fs::rename(&from, &to).map_err(CoreError::from)?;
        tracing::info!("重命名配置: {} -> {}", old.profile(), new.profile());
        Ok(())
    }

    /// 复制配置到新名。
    pub fn copy(&self, src: &InstanceId, dst: &InstanceId) -> Result<(), CoreError> {
        let content = self.get(src)?;
        self.save(dst, &content)
    }

    /// 校验 TOML 可解析（返回解析后的文档，保留注释）。
    pub fn parse(&self, content: &str) -> Result<toml_edit::DocumentMut, CoreError> {
        parse_document(content)
    }

    /// 对齐 `configs.parse_toml`：非空校验 + `network_identity.network_name` 必填 + 解析错误区分。
    pub fn parse_toml_checked(&self, raw: &str) -> Result<Value, ParseTomlError> {
        if raw.trim().is_empty() {
            return Err(ParseTomlError::Empty);
        }
        let doc = parse_doc_raw(raw).map_err(ParseTomlError::Parse)?;
        let has_network_name = match doc.get("network_identity") {
            Some(Item::Table(t)) => t
                .get("network_name")
                .and_then(|i| i.as_value())
                .and_then(|v| v.as_str())
                .map(|s| !s.is_empty())
                .unwrap_or(false),
            Some(Item::Value(TomlValue::InlineTable(t))) => t
                .get("network_name")
                .and_then(|v| v.as_str())
                .map(|s| !s.is_empty())
                .unwrap_or(false),
            _ => false,
        };
        if !has_network_name {
            return Err(ParseTomlError::NetworkNameRequired);
        }
        Ok(doc_to_json(&doc))
    }

    /// 对齐 `configs.copy(profile)`：生成分享用配置到 `data/download/temp/config-copy.toml`。
    pub fn share_config_path(&self, profile: &str) -> Result<PathBuf, CoreError> {
        let id = InstanceId::from_profile(profile)?;
        let raw = self.get(&id)?;
        let doc = parse_document(&raw)?;
        let mut share = DocumentMut::new();

        share["dhcp"] = toml_edit::value(true);

        match doc.get("network_identity") {
            Some(item) if !is_empty_table_item(item) => {
                share.insert("network_identity", item.clone());
            }
            _ => {
                share.insert("network_identity", Item::Table(Table::new()));
            }
        }

        let peer_item = doc
            .get("peer")
            .cloned()
            .unwrap_or_else(|| Item::Value(TomlValue::Array(toml_edit::Array::new())));
        share.insert("peer", peer_item);

        if let Some(flags) = doc.get("flags").and_then(|i| i.as_table()) {
            let enabled = flags
                .get("enable_encryption")
                .and_then(|i| i.as_value())
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            if enabled {
                let mut share_flags = Table::new();
                if let Some(v) = flags.get("enable_encryption") {
                    share_flags.insert("enable_encryption", v.clone());
                }
                if let Some(Item::Value(TomlValue::String(s))) = flags.get("encryption_algorithm") {
                    if !s.value().is_empty() {
                        share_flags.insert(
                            "encryption_algorithm",
                            Item::Value(TomlValue::String(s.clone())),
                        );
                    }
                }
                share.insert("flags", Item::Table(share_flags));
            }
        }

        let path = self
            .layout
            .data_dir()
            .join("download")
            .join("temp")
            .join("config-copy.toml");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        eui_config::atomic::write_atomic(&path, share.to_string().as_bytes())?;
        Ok(path)
    }
}

/// 备份 `<config>.rollback`（供启动失败回滚）。
pub fn backup_rollback(config_path: &std::path::Path) -> Result<(), CoreError> {
    let rollback = rollback_path(config_path);
    std::fs::copy(config_path, &rollback)?;
    tracing::info!("已备份配置: {}", rollback.display());
    Ok(())
}

pub fn rollback_path(config_path: &std::path::Path) -> PathBuf {
    PathBuf::from(format!("{}.rollback", config_path.to_string_lossy()))
}

/// 解析 TOML 原始错误文本（供 action 层生成 `config.toml_parse_error` 文案）。
pub fn parse_doc_raw(raw: &str) -> Result<DocumentMut, String> {
    raw.parse::<DocumentMut>().map_err(|e| {
        let msg = e.to_string();
        tracing::error!("解析 TOML 字符串失败: {msg}");
        msg
    })
}

fn parse_document(raw: &str) -> Result<DocumentMut, CoreError> {
    parse_doc_raw(raw).map_err(|e| CoreError::ProfileInvalid(format!("toml parse: {e}")))
}

fn is_empty_table_item(item: &Item) -> bool {
    match item {
        Item::Table(t) => t.is_empty(),
        Item::Value(TomlValue::InlineTable(t)) => t.is_empty(),
        _ => false,
    }
}

fn json_to_toml_value(v: &Value) -> Option<TomlValue> {
    match v {
        Value::Null => None,
        Value::Bool(b) => Some(TomlValue::from(*b)),
        Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Some(TomlValue::from(i))
            } else {
                n.as_f64().map(TomlValue::from)
            }
        }
        Value::String(s) => Some(TomlValue::from(s.as_str())),
        Value::Array(arr) => {
            let mut a = toml_edit::Array::new();
            for item in arr {
                if let Some(val) = json_to_toml_value(item) {
                    a.push(val);
                }
            }
            Some(TomlValue::Array(a))
        }
        Value::Object(map) => {
            let mut t = toml_edit::InlineTable::new();
            for (k, v) in map {
                if let Some(val) = json_to_toml_value(v) {
                    t.insert(k, val);
                }
            }
            Some(TomlValue::InlineTable(t))
        }
    }
}

fn deep_merge_table(table: &mut Table, override_obj: &Map<String, Value>) {
    for (k, v) in override_obj {
        if v.is_null() {
            table.remove(k);
            continue;
        }
        if let Value::Object(map) = v {
            let is_table = table.get(k).map(|item| item.is_table()).unwrap_or(false);
            if !is_table {
                table.remove(k);
                table.insert(k, Item::Table(Table::new()));
            }
            if let Some(sub) = table.get_mut(k).and_then(|item| item.as_table_mut()) {
                deep_merge_table(sub, map);
            }
        } else if let Some(val) = json_to_toml_value(v) {
            table.insert(k, Item::Value(val));
        }
    }
}

/// 将 TOML 文档转为 JSON 对象（对齐 tomlkit doc 的 JSON 序列化）。
pub fn doc_to_json(doc: &DocumentMut) -> Value {
    Value::Object(table_to_json(doc.as_table()))
}

fn table_to_json(table: &Table) -> Map<String, Value> {
    let mut map = Map::new();
    for (k, item) in table.iter() {
        if let Some(v) = item_to_json(item) {
            map.insert(k.to_string(), v);
        }
    }
    map
}

fn item_to_json(item: &Item) -> Option<Value> {
    if let Some(v) = item.as_value() {
        return value_to_json(v);
    }
    if let Some(t) = item.as_table() {
        return Some(Value::Object(table_to_json(t)));
    }
    if let Some(aot) = item.as_array_of_tables() {
        let mut arr = Vec::new();
        for t in aot.iter() {
            arr.push(Value::Object(table_to_json(t)));
        }
        return Some(Value::Array(arr));
    }
    None
}

fn value_to_json(v: &TomlValue) -> Option<Value> {
    match v {
        TomlValue::String(s) => Some(Value::String(s.value().clone())),
        TomlValue::Integer(i) => Some(json!(*i.value())),
        TomlValue::Float(f) => Some(json!(*f.value())),
        TomlValue::Boolean(b) => Some(json!(*b.value())),
        TomlValue::Datetime(d) => Some(Value::String(d.value().to_string())),
        TomlValue::Array(arr) => {
            let mut out = Vec::new();
            for item in arr.iter() {
                if let Some(v) = value_to_json(item) {
                    out.push(v);
                }
            }
            Some(Value::Array(out))
        }
        TomlValue::InlineTable(t) => {
            let mut map = Map::new();
            for (k, v) in t.iter() {
                if let Some(j) = value_to_json(v) {
                    map.insert(k.to_string(), j);
                }
            }
            Some(Value::Object(map))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(tag: &str) -> Layout {
        let dir = std::env::temp_dir().join(format!("eui-svc-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Layout::new(dir)
    }

    #[test]
    fn crud_roundtrip() {
        let layout = layout("crud");
        let svc = ConfigService::new(&layout);
        let id = InstanceId::from_profile("a").unwrap();

        svc.save(&id, "instance_name = \"a\"\n").unwrap();
        assert_eq!(svc.get(&id).unwrap(), "instance_name = \"a\"\n");
        assert_eq!(svc.list_config_files().unwrap(), vec!["a.toml"]);

        // parse
        assert!(svc.parse("instance_name = \"a\"\n").is_ok());
        assert!(svc.parse("not valid toml = =").is_err());

        // rename
        let id2 = InstanceId::from_profile("b").unwrap();
        svc.rename(&id, &id2).unwrap();
        assert_eq!(svc.list_config_files().unwrap(), vec!["b.toml"]);

        // copy
        let id3 = InstanceId::from_profile("c").unwrap();
        svc.copy(&id2, &id3).unwrap();
        assert_eq!(svc.get(&id3).unwrap(), "instance_name = \"a\"\n");

        // delete
        svc.delete(&id2).unwrap();
        svc.delete(&id3).unwrap();
        assert!(svc.list_config_files().unwrap().is_empty());

        let _ = std::fs::remove_dir_all(layout.base());
    }

    #[test]
    fn get_missing_is_error() {
        let layout = layout("missing");
        let svc = ConfigService::new(&layout);
        let id = InstanceId::from_profile("nope").unwrap();
        assert!(matches!(svc.get(&id), Err(CoreError::ProfileNotFound(_))));
        let _ = std::fs::remove_dir_all(layout.base());
    }

    #[test]
    fn save_config_merges_and_handles_compression() {
        let layout = layout("save_config");
        let svc = ConfigService::new(&layout);
        let data = json!({
            "network_identity": {"network_name": "net", "network_secret": "sec"},
            "flags": {"compression": "zstd", "enable_encryption": true, "encryption_algorithm": "aes-gcm"},
            "peer": [{"uri": "tcp://1.2.3.4:11010"}],
            "listeners": ["tcp://0.0.0.0:11010"],
        });
        svc.save_config("demo.toml", &data, true, false).unwrap();
        let val = svc
            .get_value(&InstanceId::from_profile("demo").unwrap())
            .unwrap();
        assert_eq!(val["instance_name"], "demo.toml");
        assert_eq!(val["flags"]["data_compress_algo"], 2);
        assert!(val["flags"].get("compression").is_none());
        assert_eq!(val["peer"][0]["uri"], "tcp://1.2.3.4:11010");
        assert_eq!(val["network_identity"]["network_name"], "net");

        // 二次保存（非新增）不覆盖未知表，且触发 rollback 备份
        let data2 = json!({"flags": {"data_compress_algo": 1}});
        svc.save_config("demo.toml", &data2, false, true).unwrap();
        let val2 = svc
            .get_value(&InstanceId::from_profile("demo").unwrap())
            .unwrap();
        assert_eq!(val2["flags"]["data_compress_algo"], 1);
        assert_eq!(val2["network_identity"]["network_name"], "net");
        assert!(
            layout
                .et_config_file("demo.toml")
                .with_extension("toml.rollback")
                .exists()
                || rollback_path(&layout.et_config_file("demo.toml")).exists()
        );

        let _ = std::fs::remove_dir_all(layout.base());
    }

    #[test]
    fn list_config_entries_does_not_create_metadata_on_read() {
        let layout = layout("entries-readonly");
        std::fs::create_dir_all(layout.config_dir()).unwrap();
        let svc = ConfigService::new(&layout);
        std::fs::write(
            layout.et_config_file("demo.toml"),
            "instance_name = \"demo.toml\"\n",
        )
        .unwrap();
        let entries = svc.list_config_entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].profile, "demo.toml");
        assert!(!entries[0].autostart);
        assert!(
            !layout.et_run_file().exists(),
            "listing configs must not create et_run.json"
        );
        let _ = std::fs::remove_dir_all(layout.base());
    }

    #[test]
    fn list_config_entries_uses_et_run_snapshot() {
        let layout = layout("entries-snapshot");
        std::fs::create_dir_all(layout.config_dir()).unwrap();
        let svc = ConfigService::new(&layout);
        std::fs::write(
            layout.et_config_file("demo.toml"),
            "instance_name = \"demo.toml\"\n",
        )
        .unwrap();
        et_run_info::save(&layout, "demo.toml", None, Some(true), Some(false), None).unwrap();
        let entries = svc.list_config_entries().unwrap();
        assert_eq!(entries.len(), 1);
        assert!(entries[0].autostart);
        let _ = std::fs::remove_dir_all(layout.base());
    }

    #[test]
    fn share_config_keeps_essential_fields() {
        let layout = layout("share");
        let svc = ConfigService::new(&layout);
        let raw = r#"
[network_identity]
network_name = "n"
network_secret = "s"

[[peer]]
uri = "tcp://1.2.3.4:11010"

[flags]
enable_encryption = true
encryption_algorithm = "aes-gcm"
"#;
        svc.save(&InstanceId::from_profile("share").unwrap(), raw)
            .unwrap();
        let path = svc.share_config_path("share.toml").unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("dhcp = true"));
        assert!(text.contains("network_name = \"n\""));
        assert!(text.contains("enable_encryption = true"));
        assert!(text.contains("tcp://1.2.3.4:11010"));
        let _ = std::fs::remove_dir_all(layout.base());
    }
}
