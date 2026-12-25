//! core-host 服务端：`CoreHost` 持有 `Arc<dyn EtAdapter>`，分发契约 §5 的 6 种 `HostOp`。

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use eui_domain::{CoreError, InstanceId};
use eui_et::adapter::EtAdapter;
use eui_et::models::{PeerQuery, PeerView};
use serde_json::{json, Value};

use crate::ipc::{
    connect, read_frame_opt, write_json_frame, Endpoint, HostOp, IpcRequest, IpcResponse, Listener,
    Stream,
};

pub fn core_error_code(e: &CoreError) -> &'static str {
    match e {
        CoreError::ProfileNotFound(_) => "ProfileNotFound",
        CoreError::ProfileInvalid(_) => "ProfileInvalid",
        CoreError::CoreNotRunning(_) => "CoreNotRunning",
        CoreError::RpcNotReady(_) => "RpcNotReady",
        CoreError::StartFailed(_) => "StartFailed",
        CoreError::CliFailed(_) => "CliFailed",
        CoreError::FfiSymbolMissing(_) => "FfiSymbolMissing",
        CoreError::FfiCallFailed(_) => "FfiCallFailed",
        CoreError::Unsupported(_) => "Unsupported",
        CoreError::PathTraversal => "PathTraversal",
        CoreError::Io(_) => "Io",
    }
}

pub fn core_error_from_parts(code: &str, message: String) -> CoreError {
    match code {
        "ProfileNotFound" => CoreError::ProfileNotFound(message),
        "ProfileInvalid" => CoreError::ProfileInvalid(message),
        "CoreNotRunning" => CoreError::CoreNotRunning(message),
        "RpcNotReady" => CoreError::RpcNotReady(message),
        "StartFailed" => CoreError::StartFailed(message),
        "CliFailed" => CoreError::CliFailed(message),
        "FfiSymbolMissing" => CoreError::FfiSymbolMissing(message),
        "FfiCallFailed" => CoreError::FfiCallFailed(message),
        "Unsupported" => CoreError::Unsupported(message),
        "PathTraversal" => CoreError::PathTraversal,
        _ => CoreError::FfiCallFailed(message),
    }
}

fn param_str<'a>(params: &'a Value, key: &str) -> Result<&'a str, CoreError> {
    params
        .get(key)
        .and_then(|v| v.as_str())
        .ok_or_else(|| CoreError::ProfileInvalid(format!("missing param {key}")))
}

fn instance_param(params: &Value) -> Result<InstanceId, CoreError> {
    InstanceId::from_profile(param_str(params, "profile")?)
}

pub struct CoreHost {
    adapter: Arc<dyn EtAdapter>,
    shutdown: AtomicBool,
}

impl CoreHost {
    pub fn new(adapter: Arc<dyn EtAdapter>) -> Self {
        Self {
            adapter,
            shutdown: AtomicBool::new(false),
        }
    }

    pub fn adapter(&self) -> &Arc<dyn EtAdapter> {
        &self.adapter
    }

    pub fn is_shutdown(&self) -> bool {
        self.shutdown.load(Ordering::SeqCst)
    }

    pub fn request_shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
    }

    pub fn handle_request(&self, req: &IpcRequest) -> IpcResponse {
        match self.dispatch(req.op, &req.params) {
            Ok(v) => IpcResponse::success(req.id.clone(), v),
            Err(e) => IpcResponse::failure(req.id.clone(), core_error_code(&e), e.to_string()),
        }
    }

    pub fn dispatch(&self, op: HostOp, params: &Value) -> Result<Value, CoreError> {
        match op {
            HostOp::Start => {
                let toml_path = param_str(params, "toml_path")?;
                let inst = instance_param(params)?;
                self.adapter.start_network(Path::new(toml_path), &inst)?;
                Ok(json!({ "started": true, "profile": inst.profile() }))
            }
            HostOp::Stop => {
                let inst = instance_param(params)?;
                self.adapter.stop_network(&inst)?;
                Ok(json!({ "stopped": true }))
            }
            HostOp::Status => {
                let inst = instance_param(params)?;
                let running = self.adapter.status(&inst)?;
                Ok(json!({ "running": running }))
            }
            HostOp::Snapshot => {
                let inst = instance_param(params)?;
                let opts = PeerQuery {
                    relay_path: params
                        .get("relay_path")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                    proxy_info: params
                        .get("proxy_info")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false),
                };
                let peers: Vec<PeerView> = self.adapter.get_peers(&inst, opts)?;
                serde_json::to_value(peers)
                    .map_err(|e| CoreError::FfiCallFailed(format!("serialize peers: {e}")))
            }
            HostOp::CheckPeers => {
                let uris: Vec<String> = params
                    .get("uris")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let max_wait_ms = params
                    .get("max_wait_ms")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(6000);
                let res = self
                    .adapter
                    .check_peers(uris, Duration::from_millis(max_wait_ms))?;
                serde_json::to_value(res)
                    .map_err(|e| CoreError::FfiCallFailed(format!("serialize check_peers: {e}")))
            }
            HostOp::Shutdown => {
                self.request_shutdown();
                Ok(json!({ "shutdown": true }))
            }
        }
    }

    /// 在本地 IPC endpoint 上阻塞服务，直到收到 `shutdown`。
    pub fn serve(self: Arc<Self>, endpoint: Endpoint) -> std::io::Result<()> {
        let mut listener = Listener::bind(&endpoint)?;
        let mut handles: Vec<JoinHandle<()>> = Vec::new();
        while !self.is_shutdown() {
            match listener.accept() {
                Ok(stream) => {
                    if self.is_shutdown() {
                        drop(stream);
                        break;
                    }
                    let host = Arc::clone(&self);
                    let ep = endpoint.clone();
                    handles.push(std::thread::spawn(move || handle_conn(stream, host, ep)));
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(e) => {
                    if self.is_shutdown() {
                        break;
                    }
                    return Err(e);
                }
            }
        }

        drop(listener);
        for h in handles {
            let _ = h.join();
        }
        Ok(())
    }
}

fn handle_conn(mut stream: Stream, host: Arc<CoreHost>, endpoint: Endpoint) {
    while let Ok(Some(bytes)) = read_frame_opt(&mut stream) {
        let req = match serde_json::from_slice::<IpcRequest>(&bytes) {
            Ok(r) => r,
            Err(e) => {
                let id = serde_json::from_slice::<Value>(&bytes)
                    .ok()
                    .and_then(|v| v.get("id").and_then(|i| i.as_str()).map(String::from))
                    .unwrap_or_default();
                let resp =
                    IpcResponse::failure(id, "InvalidRequest", format!("invalid request: {e}"));
                if write_json_frame(&mut stream, &resp).is_err() {
                    break;
                }
                continue;
            }
        };
        let is_shutdown = req.op == HostOp::Shutdown;
        let resp = host.handle_request(&req);
        if write_json_frame(&mut stream, &resp).is_err() {
            break;
        }
        if is_shutdown {
            // 主动连一次，唤醒阻塞在 accept（Windows ConnectNamedPipe）上的服务循环。
            if let Ok(wake) = connect(&endpoint) {
                drop(wake);
            }
            break;
        }
    }
}
