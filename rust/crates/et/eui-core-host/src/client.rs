//! `RpcFfiClient`：core-host 客户端传输层，实现 `EtAdapter`（契约 §5）。

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::EtAdapter;
use eui_et::models::{LogLevel, LogPage, LogQuery, PeerCheckResult, PeerQuery, PeerView};
use eui_et::CoreBackend;
use serde_json::{json, Value};

use crate::host::core_error_from_parts;
use crate::ipc::{
    connect, read_json_frame, write_json_frame, Endpoint, HostOp, IpcRequest, IpcResponse,
};

pub struct RpcFfiClient {
    endpoint: Endpoint,
    next_id: AtomicU64,
}

impl RpcFfiClient {
    pub fn new(endpoint: Endpoint) -> Self {
        Self {
            endpoint,
            next_id: AtomicU64::new(1),
        }
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    pub fn rpc_call(&self, op: HostOp, params: Value) -> Result<Value, CoreError> {
        let seq = self.next_id.fetch_add(1, Ordering::Relaxed);
        let id = format!("{seq}-{:08x}", rand::random::<u32>());
        let req = IpcRequest {
            id: id.clone(),
            op,
            params,
        };

        let mut stream = connect(&self.endpoint)
            .map_err(|e| CoreError::RpcNotReady(format!("core-host connect: {e}")))?;
        write_json_frame(&mut stream, &req)
            .map_err(|e| CoreError::FfiCallFailed(format!("ipc write: {e}")))?;
        let resp: IpcResponse = read_json_frame(&mut stream)
            .map_err(|e| CoreError::FfiCallFailed(format!("ipc read: {e}")))?
            .ok_or_else(|| CoreError::RpcNotReady("core-host closed without response".into()))?;
        if resp.id != id {
            return Err(CoreError::FfiCallFailed(format!(
                "ipc response id mismatch: expected {id}, got {}",
                resp.id
            )));
        }
        if resp.ok {
            Ok(resp.result.unwrap_or(Value::Null))
        } else {
            let err = resp.error.unwrap_or(crate::ipc::IpcErrorBody {
                code: "Unknown".into(),
                message: "unknown core-host error".into(),
            });
            Err(core_error_from_parts(&err.code, err.message))
        }
    }

    pub fn shutdown(&self) -> Result<(), CoreError> {
        self.rpc_call(HostOp::Shutdown, json!({}))?;
        Ok(())
    }
}

impl EtAdapter for RpcFfiClient {
    fn backend(&self) -> CoreBackend {
        CoreBackend::Ffi
    }

    fn get_version(&self) -> Result<String, CoreError> {
        Ok("unknown".to_string())
    }

    fn start_network(&self, toml_path: &Path, instance: &InstanceId) -> Result<(), CoreError> {
        self.rpc_call(
            HostOp::Start,
            json!({
                "toml_path": toml_path.to_string_lossy(),
                "profile": instance.profile(),
            }),
        )?;
        Ok(())
    }

    fn stop_network(&self, instance: &InstanceId) -> Result<(), CoreError> {
        self.rpc_call(HostOp::Stop, json!({ "profile": instance.profile() }))?;
        Ok(())
    }

    fn status(&self, instance: &InstanceId) -> Result<bool, CoreError> {
        let v = self.rpc_call(HostOp::Status, json!({ "profile": instance.profile() }))?;
        Ok(v.get("running").and_then(|b| b.as_bool()).unwrap_or(false))
    }

    fn get_peers(
        &self,
        instance: &InstanceId,
        opts: PeerQuery,
    ) -> Result<Vec<PeerView>, CoreError> {
        let v = self.rpc_call(
            HostOp::Snapshot,
            json!({
                "profile": instance.profile(),
                "relay_path": opts.relay_path,
                "proxy_info": opts.proxy_info,
            }),
        )?;
        serde_json::from_value(v)
            .map_err(|e| CoreError::FfiCallFailed(format!("decode snapshot PeerView: {e}")))
    }

    fn check_peers(
        &self,
        uris: Vec<String>,
        max_wait: Duration,
    ) -> Result<PeerCheckResult, CoreError> {
        let v = self.rpc_call(
            HostOp::CheckPeers,
            json!({
                "uris": uris,
                "max_wait_ms": max_wait.as_millis().min(u64::MAX as u128) as u64,
            }),
        )?;
        serde_json::from_value(v)
            .map_err(|e| CoreError::FfiCallFailed(format!("decode PeerCheckResult: {e}")))
    }

    fn change_log_level(&self, _level: LogLevel) -> Result<(), CoreError> {
        // 对齐 `FfiAdapter.change_log_level`（FFI 不支持 CLI 日志热调级，空操作）。
        Ok(())
    }

    fn get_logs(&self, _query: LogQuery) -> Result<LogPage, CoreError> {
        Err(CoreError::Unsupported(
            "get_logs not supported over core-host IPC".into(),
        ))
    }
}
