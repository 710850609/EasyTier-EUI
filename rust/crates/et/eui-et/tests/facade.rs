//! facade 测试：委托 + 能力下转。

use std::path::Path;
use std::time::Duration;

use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::{EtAdapter, ServiceStatus, SystemServiceControl};
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use eui_et::{CoreBackend, EtFacade};

struct MockProcessAdapter;

impl EtAdapter for MockProcessAdapter {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Process
    }
    fn system_service(&self) -> Option<&dyn SystemServiceControl> {
        Some(self)
    }
    fn get_version(&self) -> Result<String, CoreError> {
        Ok("v2.7.0".into())
    }
    fn start_network(&self, _: &Path, _: &InstanceId) -> Result<(), CoreError> {
        Ok(())
    }
    fn stop_network(&self, _: &InstanceId) -> Result<(), CoreError> {
        Ok(())
    }
    fn status(&self, _: &InstanceId) -> Result<bool, CoreError> {
        Ok(true)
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

impl SystemServiceControl for MockProcessAdapter {
    fn install(&self, _: &[InstanceId], _: LogLevel) -> Result<(), CoreError> {
        Ok(())
    }
    fn uninstall(&self) -> Result<(), CoreError> {
        Ok(())
    }
    fn service_status(&self) -> Result<ServiceStatus, CoreError> {
        Ok(ServiceStatus::Running)
    }
    fn start_service(&self) -> Result<(), CoreError> {
        Ok(())
    }
    fn stop_service(&self) -> Result<(), CoreError> {
        Ok(())
    }
}

#[test]
fn facade_delegates_and_downcasts() {
    let f = EtFacade::new(Box::new(MockProcessAdapter));

    assert_eq!(f.backend(), CoreBackend::Process);
    assert_eq!(f.get_version().unwrap(), "v2.7.0");
    assert!(f.supports_multi_instance());

    // Process 提供系统服务能力，不提供 TUN fd。
    assert!(f.system_service().is_some());
    assert!(f.tun().is_none());
    assert_eq!(
        f.system_service().unwrap().service_status().unwrap(),
        ServiceStatus::Running
    );

    let id = InstanceId::from_profile("a").unwrap();
    assert!(f.status(&id).unwrap());
}
