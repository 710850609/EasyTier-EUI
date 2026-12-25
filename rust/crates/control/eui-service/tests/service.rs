//! InstanceService / MonitorService 测试（用 mock adapter）。

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use eui_config::Layout;
use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::EtAdapter;
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use eui_et::{CoreBackend, EtFacade};
use eui_service::InstanceService;

#[derive(Clone, Default)]
struct MockAdapter {
    running: Arc<Mutex<HashMap<String, bool>>>,
}

impl EtAdapter for MockAdapter {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Process
    }
    fn get_version(&self) -> Result<String, CoreError> {
        Ok("v2.7.0".into())
    }
    fn start_network(&self, _: &Path, instance: &InstanceId) -> Result<(), CoreError> {
        self.running
            .lock()
            .unwrap()
            .insert(instance.profile().to_string(), true);
        Ok(())
    }
    fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
        self.running
            .lock()
            .unwrap()
            .insert(instance.profile().to_string(), false);
        Ok(())
    }
    fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
        Ok(*self
            .running
            .lock()
            .unwrap()
            .get(instance.profile())
            .unwrap_or(&false))
    }
    fn get_peers(&self, _: &InstanceId, _: PeerQuery) -> Result<Vec<PeerView>, CoreError> {
        Ok(vec![])
    }
    fn check_peers(&self, _: Vec<String>, _: Duration) -> Result<PeerCheckResult, CoreError> {
        Ok(PeerCheckResult {
            success: Default::default(),
            fail: vec![],
        })
    }
    fn change_log_level(&self, _: LogLevel) -> Result<(), CoreError> {
        Ok(())
    }
    fn get_logs(&self, _: LogQuery) -> Result<LogPage, CoreError> {
        Ok(LogPage {
            lines: String::new(),
            offset: 0,
            appending: false,
        })
    }
}

fn temp_layout(tag: &str) -> Layout {
    let dir = std::env::temp_dir().join(format!("eui-svc-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    Layout::new(dir)
}

#[test]
fn start_stop_status_roundtrip() {
    let adapter = MockAdapter::default();
    let check = adapter.clone();
    let facade = EtFacade::new(Box::new(adapter));
    let layout = temp_layout("roundtrip");
    std::fs::create_dir_all(layout.config_dir()).unwrap();
    std::fs::write(layout.et_config_file("a.toml"), "x").unwrap();
    let svc = InstanceService::new(&layout, &facade);

    let id = InstanceId::from_profile("a").unwrap();
    assert!(!svc.status(&id).unwrap());
    svc.start(&id).unwrap();
    assert!(svc.status(&id).unwrap());
    assert!(check.running.lock().unwrap().get("a.toml") == Some(&true));
    svc.stop(&id).unwrap();
    assert!(!svc.status(&id).unwrap());
    let _ = std::fs::remove_dir_all(layout.base());
}

#[test]
fn list_instances_and_restart() {
    let adapter = MockAdapter::default();
    let facade = EtFacade::new(Box::new(adapter));
    let layout = temp_layout("list");
    std::fs::create_dir_all(layout.config_dir()).unwrap();
    std::fs::write(layout.et_config_file("a.toml"), "x").unwrap();
    std::fs::write(layout.et_config_file("b.toml"), "x").unwrap();

    let svc = InstanceService::new(&layout, &facade);
    let ids = svc.list_instances().unwrap();
    assert_eq!(ids.len(), 2);

    let a = InstanceId::from_profile("a").unwrap();
    svc.start(&a).unwrap();
    svc.restart(&a).unwrap(); // stop + start
    assert!(svc.status(&a).unwrap());

    let _ = std::fs::remove_dir_all(layout.base());
}
