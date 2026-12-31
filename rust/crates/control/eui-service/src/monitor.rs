//! 监控服务（对齐 `actions/monitor.py`）：节点列表 / 日志查询。

use eui_domain::{CoreError, InstanceId};
use eui_et::models::{LogPage, LogQuery, PeerQuery, PeerView};
use eui_et::EtFacade;

pub struct MonitorService<'a> {
    facade: &'a EtFacade,
}

impl<'a> MonitorService<'a> {
    pub fn new(facade: &'a EtFacade) -> Self {
        Self { facade }
    }

    /// 节点列表（对应 `monitor.list`，即 `get_peers`）。
    pub fn list(&self, instance: &InstanceId, opts: PeerQuery) -> Result<Vec<PeerView>, CoreError> {
        self.facade.get_peers(instance, opts)
    }

    /// 日志查询（对应 `monitor.get_logs`）。
    pub fn get_logs(&self, query: LogQuery) -> Result<LogPage, CoreError> {
        self.facade.get_logs(query)
    }
}
