//! ET 门面（对齐 `facade.py` 的 `EasyTierFacade`）：包装 `EtAdapter` + 能力查询。

use std::path::Path;
use std::time::Duration;

use eui_domain::{CoreError, InstanceId};

use crate::adapter::{EtAdapter, SystemServiceControl, TunFdInjection};
use crate::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use crate::CoreBackend;

pub struct EtFacade {
    inner: Box<dyn EtAdapter>,
}

impl EtFacade {
    pub fn new(inner: Box<dyn EtAdapter>) -> Self {
        Self { inner }
    }

    pub fn backend(&self) -> CoreBackend {
        self.inner.backend()
    }

    /// TUN fd 批量绑定能力（仅 FFI/Android）。
    pub fn tun(&self) -> Option<&dyn TunFdInjection> {
        self.inner.tun()
    }

    /// 系统服务控制能力（仅 Process；fnOS/Docker 下禁用）。
    pub fn system_service(&self) -> Option<&dyn SystemServiceControl> {
        self.inner.system_service()
    }

    /// 清理旧版错误注册的系统服务时使用的底层控制能力。
    pub fn system_service_for_cleanup(&self) -> Option<&dyn SystemServiceControl> {
        self.inner.system_service_for_cleanup()
    }

    /// 是否支持多实例（Process 恒支持；FFI 由适配器能力决定，Android 2.7.1+ 共享虚拟网卡）。
    pub fn supports_multi_instance(&self) -> bool {
        self.inner.supports_multi_instance()
    }

    pub fn get_version(&self) -> Result<String, CoreError> {
        self.inner.get_version()
    }

    pub fn start_network(&self, toml_path: &Path, instance: &InstanceId) -> Result<(), CoreError> {
        self.inner.start_network(toml_path, instance)
    }

    pub fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
        self.inner.stop_network(instance)
    }

    pub fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
        self.inner.status(instance)
    }

    pub fn get_peers(
        &self,
        instance: &InstanceId,
        opts: PeerQuery,
    ) -> Result<Vec<PeerView>, CoreError> {
        self.inner.get_peers(instance, opts)
    }

    pub fn check_peers(
        &self,
        uris: Vec<String>,
        max_wait: Duration,
    ) -> Result<PeerCheckResult, CoreError> {
        self.inner.check_peers(uris, max_wait)
    }

    pub fn change_log_level(&self, level: LogLevel) -> Result<(), CoreError> {
        self.inner.change_log_level(level)
    }

    pub fn get_logs(&self, query: LogQuery) -> Result<LogPage, CoreError> {
        self.inner.get_logs(query)
    }
}
