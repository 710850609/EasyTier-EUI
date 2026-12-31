//! legacy 兼容集成测试：真实样本（脱敏）双读 + 字段覆盖 + 未知字段/注释保留。

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use eui_config::{et_run, settings, tasks, toml};
use serde_json::Value;

fn fixture(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(p)
}

/// 真实 `setting.json` 的 15 个字段必须全部类型化，不能泄漏到 `unknown`。
#[test]
fn settings_covers_all_real_fields() {
    let s = settings::AppSettings::load(&fixture("setting.json")).unwrap();
    assert!(
        s.unknown.is_empty(),
        "字段应全部类型化，实际 unknown={:?}",
        s.unknown
    );

    assert_eq!(s.log_level.as_deref(), Some("info"));
    assert_eq!(s.et_mode.as_deref(), Some("ffi2")); // 旧值原样保留
    assert_eq!(s.peer_source, Some(vec!["_eui".to_string()]));
    assert_eq!(s.enabled_start_recovery, Some(false));
    assert_eq!(s.et_version, None); // null → None
    assert_eq!(s.system_tray_enabled, Some(true));
    assert_eq!(s.https_enabled, Some(true));
    assert_eq!(s.access_password_salt, None);
    assert_eq!(s.access_password_hash, None);
    assert_eq!(s.local_access_auth, Some(false));
    assert_eq!(s.access_token_ttl_seconds, Some(1800));
    assert_eq!(s.update_notify_prerelease, Some(true));
    assert_eq!(s.update_notify_stable, Some(true));
    assert_eq!(s.update_notify_kernel, Some(true));
    assert_eq!(s.update_notify_app_level.as_deref(), Some("prerelease"));
}

#[test]
fn settings_roundtrip_preserves_all_fields() {
    let s = settings::AppSettings::load(&fixture("setting.json")).unwrap();
    let tmp = std::env::temp_dir().join("eui-setting-roundtrip.json");
    s.save(&tmp).unwrap();
    let s2 = settings::AppSettings::load(&tmp).unwrap();
    assert!(s2.unknown.is_empty());
    assert_eq!(s2.et_mode.as_deref(), Some("ffi2"));
    assert_eq!(s2.peer_source, Some(vec!["_eui".to_string()]));
    assert_eq!(s2.update_notify_app_level.as_deref(), Some("prerelease"));
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn et_run_roundtrip() {
    let map = et_run::load(&fixture("et_run.json")).unwrap();
    assert_eq!(map.len(), 2);
    let d = map.get("linbo.toml").unwrap();
    assert_eq!(d.rpc_portal.as_deref(), Some("127.0.0.1:16888"));
    assert!(!d.autostart);
    assert!(!d.use_system_service);
    let l = map.get("linbo-1.toml").unwrap();
    assert_eq!(l.profile, "linbo-1.toml");
}

#[test]
fn toml_preserves_comments_and_roundtrip() {
    let doc = toml::read(&fixture("config/default.toml")).unwrap();
    let s = doc.to_string();
    assert!(s.contains("# EasyTier 组网配置")); // 注释保留
    assert!(s.contains("network_name"));
    assert!(s.contains("unknown_flag")); // 未知字段保留

    let tmp = std::env::temp_dir().join("eui-default-roundtrip.toml");
    toml::write(&tmp, &doc).unwrap();
    let doc2 = toml::read(&tmp).unwrap();
    assert!(doc2.to_string().contains("# EasyTier 组网配置"));
    let _ = std::fs::remove_file(&tmp);
}

/// 写回后的 TOML 必须可被 Python 标准库 `tomllib`（Python 3.11+）读取。
fn parse_toml_with_python(path: &Path) -> Option<Value> {
    let script = r#"import json, sys, tomllib
with open(sys.argv[1], 'rb') as f:
    data = tomllib.load(f)
json.dump(data, sys.stdout)"#;
    let mut candidates: Vec<(String, Vec<String>)> = Vec::new();
    if let Ok(py) = std::env::var("EUI_PYTHON") {
        if !py.trim().is_empty() {
            candidates.push((py, Vec::new()));
        }
    }
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    for rel in [
        "backend/.venv/Scripts/python.exe",
        "backend/.venv/bin/python",
    ] {
        let p = repo.join(rel);
        if p.is_file() {
            candidates.push((p.to_string_lossy().to_string(), Vec::new()));
        }
    }
    candidates.push(("python3".to_string(), Vec::new()));
    candidates.push(("python".to_string(), Vec::new()));
    for (program, prefix) in candidates {
        let has_tomllib = Command::new(&program)
            .args(&prefix)
            .args(["-c", "import tomllib"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if !has_tomllib {
            continue;
        }
        let output = Command::new(&program)
            .args(&prefix)
            .args(["-c", script])
            .arg(path)
            .output()
            .ok()?;
        if output.status.success() {
            return serde_json::from_slice::<Value>(&output.stdout).ok();
        }
    }
    None
}

#[test]
fn toml_writeback_is_readable_by_python() {
    let mut doc = toml::read(&fixture("config/default.toml")).unwrap();
    doc["instance_name"] = toml_edit::value("roundtrip-py");
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let tmp = std::env::temp_dir().join(format!(
        "eui-toml-python-{}-{}.toml",
        std::process::id(),
        nanos
    ));
    toml::write(&tmp, &doc).unwrap();

    let raw = std::fs::read_to_string(&tmp).unwrap();
    assert!(raw.contains("# EasyTier 组网配置"));
    assert!(raw.contains("unknown_flag = \"keep\""));
    assert!(raw.contains("instance_name = \"roundtrip-py\""));

    let parsed = parse_toml_with_python(&tmp)
        .expect("未找到带 tomllib 的 Python 3.11+（本地可用 backend/.venv 或设置 EUI_PYTHON）");
    assert_eq!(parsed["instance_name"], "roundtrip-py");
    assert_eq!(parsed["network_name"], "mynet");
    assert_eq!(parsed["flags"]["unknown_flag"], "keep");
    assert_eq!(parsed["peer"][0]["uri"], "tcp://1.2.3.4:11010");
    let _ = std::fs::remove_file(&tmp);
}

#[test]
fn task_load() {
    let t = tasks::load(&fixture("tasks/install_core/task-1.json"))
        .unwrap()
        .unwrap();
    assert_eq!(t.task_id, "abc123");
    assert_eq!(t.status, 0);
    assert_eq!(t.current_progress, 50);
}
