//! peer 检测（对齐 `core_foreground_adapter.check_peers`）。
//!
//! 临时 core（`--no-listener --private-mode true --rpc-portal <portal> --network-name <r> --network-secret <r> -p <uri>...`）
//! → TCP 探测 RPC 就绪 → 循环 `easytier-cli -v -p <portal> -o json peer` 比对 → RAII 停止临时进程。

use std::collections::BTreeMap;
use std::net::TcpStream;
use std::time::{Duration, Instant};

use eui_domain::CoreError;
use eui_et::{PeerCheckResult, PeerReach};
use eui_process::{command, pid, spawn, stop};
use rand::Rng;
use serde_json::Value;

use crate::{cmd, port};

#[derive(Debug, Clone, Copy)]
pub struct CheckPeersOptions {
    pub rpc_ready_timeout: Duration,
    pub poll_interval: Duration,
    pub cli_timeout: Duration,
}

impl Default for CheckPeersOptions {
    fn default() -> Self {
        Self {
            rpc_ready_timeout: Duration::from_secs(10),
            poll_interval: Duration::from_secs(3),
            cli_timeout: Duration::from_secs(5),
        }
    }
}

fn random_string(len: usize) -> String {
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| CHARS[rng.gen_range(0..CHARS.len())] as char)
        .collect()
}

/// 解析 `easytier-cli -v -p <portal> -o json peer` 输出 → `PeerCheckResult`。
/// 对齐 `_check_peers_available_use_peer`。
pub fn parse_peer_check(cli_stdout: &str, uris: &[String]) -> Result<PeerCheckResult, CoreError> {
    let items: Vec<Value> = serde_json::from_str(cli_stdout)
        .map_err(|e| CoreError::CliFailed(format!("parse peer json: {e}")))?;

    let mut fail: Vec<String> = uris.to_vec();
    let mut success: BTreeMap<String, PeerReach> = BTreeMap::new();

    for item in items {
        let route = &item["route"];
        let hostname = route
            .get("hostname")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .replace("PublicServer_", "");
        // Python: `route.get('feature_flag', {}).get('avoid_relay_data', True) == False`
        let avoid_relay = route
            .get("feature_flag")
            .and_then(|f| f.get("avoid_relay_data"))
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        let relay = !avoid_relay;

        let conns = item
            .get("peer")
            .and_then(|p| p.get("conns"))
            .and_then(|c| c.as_array())
            .map(|a| a.as_slice())
            .unwrap_or(&[]);

        if let Some(c0) = conns.first() {
            let uri = c0
                .get("tunnel")
                .and_then(|t| t.get("remote_addr"))
                .and_then(|a| a.get("url"))
                .and_then(|u| u.as_str())
                .unwrap_or("");
            if uri.is_empty() {
                continue;
            }
            let latency_us = c0
                .get("stats")
                .and_then(|s| s.get("latency_us"))
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let latency = ((latency_us / 1000.0).floor() as u64).max(1);
            let dynamic = uri.to_lowercase().starts_with("txt");

            if fail.iter().any(|u| u == uri) {
                fail.retain(|u| u != uri);
                success.insert(
                    uri.to_string(),
                    PeerReach {
                        relay,
                        hostname,
                        uri: uri.to_string(),
                        latency,
                        dynamic,
                    },
                );
            }
        }
    }

    Ok(PeerCheckResult { success, fail })
}

pub fn check_peers(
    core: &str,
    cli: &str,
    uris: &[String],
    max_wait: Duration,
) -> Result<PeerCheckResult, CoreError> {
    check_peers_with_options(core, cli, uris, max_wait, CheckPeersOptions::default())
}

pub fn check_peers_with_options(
    core: &str,
    cli: &str,
    uris: &[String],
    max_wait: Duration,
    opts: CheckPeersOptions,
) -> Result<PeerCheckResult, CoreError> {
    let core_path = std::path::Path::new(core);
    let cli_path = std::path::Path::new(cli);
    let _ = eui_process::exec::ensure_executable(core_path);
    let _ = eui_process::exec::ensure_executable(cli_path);

    let rpc_port = port::get_available_port(16888, 65535)?;
    let portal = format!("127.0.0.1:{rpc_port}");
    let name = random_string(16);
    let secret = random_string(16);
    tracing::info!("启动检测进程，RPC端口: {rpc_port}");

    let argv = cmd::check_core_cmd(core, &portal, &name, &secret, uris);
    let args: Vec<&str> = argv[1..].iter().map(|s| s.as_str()).collect();
    let core_pid = match spawn::spawn_detached(&argv[0], &args) {
        Ok(pid) => {
            tracing::info!("检测进程启动成功");
            pid
        }
        Err(e) => {
            tracing::info!("进程启动失败: {e}");
            return Err(e.into());
        }
    };
    let _cleanup = ProcessCleanup(core_pid);
    tracing::info!("等待 RPC 服务就绪 ({portal})...");

    // TCP 探测 RPC 就绪（默认最多 10s；进程提前退出立即判失败返回全部 fail）
    let rpc_deadline = Instant::now() + opts.rpc_ready_timeout;
    let mut rpc_ready = false;
    while Instant::now() < rpc_deadline {
        if !pid::is_alive(core_pid) {
            tracing::info!("进程已退出");
            return Ok(PeerCheckResult {
                success: BTreeMap::new(),
                fail: uris.to_vec(),
            });
        }
        let remaining = rpc_deadline.saturating_duration_since(Instant::now());
        let connect_budget =
            Duration::from_millis(500).min(remaining.max(Duration::from_millis(1)));
        if let Ok(sa) = format!("127.0.0.1:{rpc_port}").parse::<std::net::SocketAddr>() {
            if TcpStream::connect_timeout(&sa, connect_budget)
                .map(|s| {
                    drop(s);
                    true
                })
                .unwrap_or(false)
            {
                rpc_ready = true;
                break;
            }
        }
        let sleep_for = Duration::from_millis(50)
            .min(opts.poll_interval.max(Duration::from_millis(1)))
            .min(rpc_deadline.saturating_duration_since(Instant::now()));
        if sleep_for.is_zero() {
            break;
        }
        std::thread::sleep(sleep_for);
    }
    if !rpc_ready {
        return Ok(PeerCheckResult {
            success: BTreeMap::new(),
            fail: uris.to_vec(),
        });
    }
    tracing::info!("RPC 服务已就绪");

    let start = Instant::now();
    let mut last = PeerCheckResult {
        success: BTreeMap::new(),
        fail: uris.to_vec(),
    };
    loop {
        if !pid::is_alive(core_pid) {
            return Ok(last);
        }
        let argv = cmd::peer_check_cmd(cli, &portal);
        let args: Vec<&str> = argv[1..].iter().map(|s| s.as_str()).collect();
        match command::run_cmd_timeout(&argv[0], &args, opts.cli_timeout) {
            Ok(Some(out)) if out.status.success() => {
                let s = String::from_utf8_lossy(&out.stdout);
                let result = parse_peer_check(&s, uris)?;
                tracing::debug!(
                    "节点检测结果: success={} fail={}",
                    result.success.len(),
                    result.fail.len()
                );
                let done = result.fail.is_empty();
                last = result;
                if done || start.elapsed() >= max_wait {
                    return Ok(last);
                }
                tracing::info!("继续检测未连接节点");
            }
            Ok(Some(out)) => {
                let stderr = String::from_utf8_lossy(&out.stderr);
                tracing::info!("检测命令执行失败: {}", stderr.trim());
            }
            Ok(None) => {
                tracing::info!("检测命令超时");
            }
            Err(e) => {
                tracing::info!("检测命令执行失败: {e}");
            }
        }
        if start.elapsed() >= max_wait {
            return Ok(last);
        }
        let sleep_for = opts
            .poll_interval
            .min(max_wait.saturating_sub(start.elapsed()));
        if !sleep_for.is_zero() {
            std::thread::sleep(sleep_for);
        }
    }
}

struct ProcessCleanup(u32);
impl Drop for ProcessCleanup {
    fn drop(&mut self) {
        // 对齐 Python `pm.stop(timeout=0)`：立即强杀临时检测进程树。
        let _ = stop::stop_process_timeout(self.0, Duration::ZERO);
    }
}
