//! ET 适配器 trait（对齐 `IEasyTierAdapter`）+ 能力分片。

use std::path::Path;

use eui_domain::{CoreError, InstanceId};

use crate::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use crate::CoreBackend;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceStatus {
    NotInstalled,
    Stopped,
    Running,
}

/// 统一 ET 调用接口。Process / FFI 各自实现。
/// 平台/实现差异用「能力默认方法」表达：默认返回 `None`，具体实现覆写。
pub trait EtAdapter: Send + Sync {
    fn backend(&self) -> CoreBackend;

    /// 是否允许多实例并存（Process 恒支持；FFI 需共享虚拟网卡能力，默认同 Process）。
    fn supports_multi_instance(&self) -> bool {
        self.backend() == CoreBackend::Process
    }

    /// TUN fd 批量绑定能力（仅 FFI/Android）。默认无。
    fn tun(&self) -> Option<&dyn TunFdInjection> {
        None
    }

    /// 系统服务控制能力（仅 Process；fnOS/Docker 下禁用，对齐旧 `get_service_adapter`）。
    fn system_service(&self) -> Option<&dyn SystemServiceControl> {
        None
    }

    /// 清理旧版错误注册的系统服务时使用的底层控制能力（不受平台禁用影响）。
    fn system_service_for_cleanup(&self) -> Option<&dyn SystemServiceControl> {
        None
    }

    fn get_version(&self) -> Result<String, CoreError>;
    fn start_network(&self, toml_path: &Path, instance: &InstanceId) -> Result<(), CoreError>;
    fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError>;
    fn status(&self, instance: &InstanceId) -> Result<bool, CoreError>;
    fn get_peers(&self, instance: &InstanceId, opts: PeerQuery)
        -> Result<Vec<PeerView>, CoreError>;
    fn check_peers(
        &self,
        uris: Vec<String>,
        max_wait: std::time::Duration,
    ) -> Result<PeerCheckResult, CoreError>;
    fn change_log_level(&self, level: LogLevel) -> Result<(), CoreError>;
    fn get_logs(&self, query: LogQuery) -> Result<LogPage, CoreError>;
}

/// TUN fd 批量绑定（仅 FFI/Android）。
pub trait TunFdInjection: Send + Sync {
    fn set_tun_fd_all(&self, fd: std::os::raw::c_int) -> Result<(), CoreError>;
    fn detach_tun_fd_all(&self) -> Result<(), CoreError>;
}

/// 系统服务控制（仅 Process）。
pub trait SystemServiceControl: Send + Sync {
    fn install(&self, profiles: &[InstanceId], log_level: LogLevel) -> Result<(), CoreError>;
    fn uninstall(&self) -> Result<(), CoreError>;
    fn service_status(&self) -> Result<ServiceStatus, CoreError>;
    fn start_service(&self) -> Result<(), CoreError>;
    fn stop_service(&self) -> Result<(), CoreError>;
}
