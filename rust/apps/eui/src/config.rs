//! `eui.toml` 与 `EUI_*` 环境变量配置解析（组合根）。
//!
//! 优先级：环境变量 > `eui.toml` 的 `[server]` > 默认值。
//! 读取使用 `toml_edit` 保留未知字段/格式，不修改文件。

use std::path::{Path, PathBuf};

/// `eui.toml` 的 `[server]` 配置（字段均可选，缺省回退运行时默认值）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ServerFileConfig {
    pub host: Option<String>,
    pub port: Option<u16>,
    pub base_uri: Option<String>,
    pub https: Option<bool>,
    pub socket: Option<String>,
}

impl ServerFileConfig {
    pub fn from_toml_str(text: &str) -> Self {
        let Ok(doc) = text.parse::<toml_edit::DocumentMut>() else {
            return Self::default();
        };
        let Some(server) = doc.get("server").and_then(|item| item.as_table()) else {
            return Self::default();
        };
        let host = server
            .get("host")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let port = server
            .get("port")
            .and_then(|v| v.as_integer())
            .and_then(|p| u16::try_from(p).ok());
        let base_uri = server
            .get("base_uri")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let https = server.get("https").and_then(|v| v.as_bool());
        let socket = server
            .get("socket")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        Self {
            host,
            port,
            base_uri,
            https,
            socket,
        }
    }

    pub fn read(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(text) => Self::from_toml_str(&text),
            Err(_) => Self::default(),
        }
    }

    /// 应用环境变量覆盖（`EUI_HOST`/`EUI_PORT`/`EUI_BASE_URI`/`EUI_HTTPS`/`EUI_SOCKET`）。
    pub fn with_env_overrides(mut self, env: &dyn Fn(&str) -> Option<String>) -> Self {
        if let Some(v) = env("EUI_HOST").filter(|s| !s.trim().is_empty()) {
            self.host = Some(v);
        }
        if let Some(v) = env("EUI_PORT").and_then(|s| s.trim().parse::<u16>().ok()) {
            self.port = Some(v);
        }
        if let Some(v) = env("EUI_BASE_URI").filter(|s| !s.trim().is_empty()) {
            self.base_uri = Some(v);
        }
        if let Some(v) = env("EUI_HTTPS").and_then(|s| parse_bool(&s)) {
            self.https = Some(v);
        }
        if let Some(v) = env("EUI_SOCKET").filter(|s| !s.trim().is_empty()) {
            self.socket = Some(v);
        }
        self
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.trim().to_ascii_lowercase().as_str() {
        "1" | "true" | "yes" | "on" => Some(true),
        "0" | "false" | "no" | "off" => Some(false),
        _ => None,
    }
}

/// 解析数据根目录：`EUI_HOME` > `EUI_BASE_DIR` > 可执行文件所在目录 > `.`。
pub fn resolve_base_dir() -> PathBuf {
    for key in ["EUI_HOME", "EUI_BASE_DIR"] {
        if let Some(v) = std::env::var_os(key).filter(|v| !v.is_empty()) {
            return PathBuf::from(v);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.to_path_buf();
        }
    }
    PathBuf::from(".")
}

/// 解析日志级别：`EUI_LOG_LEVEL` 环境变量 > `setting.json` 的 log_level > `warn`。
pub fn resolve_log_level(setting_log_level: Option<&str>) -> String {
    resolve_log_level_with(&|k| std::env::var(k).ok(), setting_log_level)
}

pub fn resolve_log_level_with(
    env: &dyn Fn(&str) -> Option<String>,
    setting_log_level: Option<&str>,
) -> String {
    if let Some(value) = env("EUI_LOG_LEVEL").filter(|s| !s.trim().is_empty()) {
        return value.trim().to_string();
    }
    setting_log_level
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("warn")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn parses_server_section_and_ignores_unknown() {
        let cfg = ServerFileConfig::from_toml_str(
            r#"
# comment
[server]
host = "0.0.0.0"
port = 5666
base_uri = "/cgi/ThirdParty/EasyTier-EUI/index.cgi"
https = true
socket = "/tmp/app.sock"
unknown_key = "keep"

[other]
x = 1
"#,
        );
        assert_eq!(cfg.host.as_deref(), Some("0.0.0.0"));
        assert_eq!(cfg.port, Some(5666));
        assert_eq!(
            cfg.base_uri.as_deref(),
            Some("/cgi/ThirdParty/EasyTier-EUI/index.cgi")
        );
        assert_eq!(cfg.https, Some(true));
        assert_eq!(cfg.socket.as_deref(), Some("/tmp/app.sock"));

        assert_eq!(
            ServerFileConfig::from_toml_str("not toml [["),
            ServerFileConfig::default()
        );
        assert_eq!(
            ServerFileConfig::from_toml_str(""),
            ServerFileConfig::default()
        );
    }

    #[test]
    fn env_overrides_take_precedence() {
        let file = ServerFileConfig {
            host: Some("0.0.0.0".into()),
            port: Some(5666),
            base_uri: Some("/base/".into()),
            https: Some(false),
            socket: Some("/tmp/from-file.sock".into()),
        };
        let env_map: HashMap<&str, &str> = HashMap::from([
            ("EUI_HOST", "127.0.0.1"),
            ("EUI_PORT", "0"),
            ("EUI_BASE_URI", "/"),
            ("EUI_HTTPS", "true"),
            ("EUI_SOCKET", "/tmp/from-env.sock"),
        ]);
        let merged = file
            .clone()
            .with_env_overrides(&|k| env_map.get(k).map(|s| (*s).to_string()));
        assert_eq!(merged.host.as_deref(), Some("127.0.0.1"));
        assert_eq!(merged.port, Some(0));
        assert_eq!(merged.base_uri.as_deref(), Some("/"));
        assert_eq!(merged.https, Some(true));
        assert_eq!(merged.socket.as_deref(), Some("/tmp/from-env.sock"));

        // 非法端口/布尔值不覆盖原值。
        let none = file.clone().with_env_overrides(&|k| match k {
            "EUI_PORT" => Some("not-a-port".into()),
            "EUI_HTTPS" => Some("maybe".into()),
            _ => None,
        });
        assert_eq!(none, file);
    }

    #[test]
    fn log_level_env_overrides_setting() {
        let env = |k: &str| (k == "EUI_LOG_LEVEL").then(|| "debug".to_string());
        assert_eq!(resolve_log_level_with(&env, Some("warn")), "debug");
        let empty = |_k: &str| Some("   ".to_string());
        assert_eq!(resolve_log_level_with(&empty, Some("info")), "info");
        let none = |_k: &str| None;
        assert_eq!(resolve_log_level_with(&none, None), "warn");
    }
}
