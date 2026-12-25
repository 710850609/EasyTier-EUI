//! 与 Python 参考（golden）逐字段对照。
//!
//! golden 由 `tools/compat-check/dump.py` 生成（Python 标准库 `json` / `tomllib`），
//! 对应 backend 的 `app_settings`（json.load）/ `et_run_info`（json.load）/ config（tomlkit 值语义）。

use std::path::PathBuf;

use eui_config::{et_run, settings, toml};
use serde_json::Value;

fn fixture(p: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(p)
}

fn golden() -> Value {
    serde_json::from_str(include_str!("golden/parity.json")).expect("golden parity.json")
}

/// Rust `toml_edit` 读出的值与 Python `tomllib` 一致。
#[test]
fn config_toml_values_match_python_tomllib() {
    let g = golden();
    let doc = toml::read(&fixture("config/default.toml")).unwrap();
    let gc = &g["config"]["default.toml"];

    assert_eq!(doc["instance_name"].as_str(), gc["instance_name"].as_str());
    assert_eq!(doc["network_name"].as_str(), gc["network_name"].as_str());
    assert_eq!(
        doc["network_secret"].as_str(),
        gc["network_secret"].as_str()
    );
    assert_eq!(
        doc["peer"][0]["uri"].as_str(),
        gc["peer"][0]["uri"].as_str()
    );
    assert_eq!(
        doc["flags"]["enable_ipv6"].as_bool(),
        gc["flags"]["enable_ipv6"].as_bool()
    );
    assert_eq!(
        doc["flags"]["unknown_flag"].as_str(),
        gc["flags"]["unknown_flag"].as_str()
    );
}

/// Rust `EtRunFile` 读出的值与 Python `json.load` 一致。
#[test]
fn et_run_values_match_python_json() {
    let g = golden();
    let map = et_run::load(&fixture("et_run.json")).unwrap();
    let ge = &g["et_run"];

    for (profile, info) in &map {
        let gi = &ge[profile];
        assert_eq!(info.profile, gi["profile"].as_str().unwrap());
        assert_eq!(info.rpc_portal.as_deref(), gi["rpc_portal"].as_str());
        assert_eq!(info.autostart, gi["autostart"].as_bool().unwrap());
        assert_eq!(
            info.use_system_service,
            gi["use_system_service"].as_bool().unwrap()
        );
        assert_eq!(info.log_level, gi["log_level"].as_str().unwrap());
    }
}

/// Rust `AppSettings` 读出的值与 Python `json.load` 一致（含 null→None、数组）。
#[test]
fn setting_values_match_python_json() {
    let g = golden();
    let gs = &g["setting"];
    let s = settings::AppSettings::load(&fixture("setting.json")).unwrap();

    assert_eq!(s.log_level.as_deref(), gs["log_level"].as_str());
    assert_eq!(s.et_mode.as_deref(), gs["et_mode"].as_str());
    assert_eq!(s.et_version, None); // null → None
    assert_eq!(s.access_password_salt, None);
    assert_eq!(s.access_password_hash, None);
    assert_eq!(
        s.enabled_start_recovery,
        Some(gs["enabled_start_recovery"].as_bool().unwrap())
    );
    assert_eq!(
        s.system_tray_enabled,
        Some(gs["system_tray_enabled"].as_bool().unwrap())
    );
    assert_eq!(
        s.https_enabled,
        Some(gs["https_enabled"].as_bool().unwrap())
    );
    assert_eq!(
        s.local_access_auth,
        Some(gs["local_access_auth"].as_bool().unwrap())
    );
    assert_eq!(
        s.access_token_ttl_seconds,
        Some(gs["access_token_ttl_seconds"].as_i64().unwrap())
    );
    assert_eq!(
        s.update_notify_prerelease,
        Some(gs["update_notify_prerelease"].as_bool().unwrap())
    );
    assert_eq!(
        s.update_notify_stable,
        Some(gs["update_notify_stable"].as_bool().unwrap())
    );
    assert_eq!(
        s.update_notify_kernel,
        Some(gs["update_notify_kernel"].as_bool().unwrap())
    );
    assert_eq!(
        s.update_notify_app_level.as_deref(),
        gs["update_notify_app_level"].as_str()
    );

    let expected_peer_source: Vec<String> = gs["peer_source"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect();
    assert_eq!(s.peer_source, Some(expected_peer_source));
}
