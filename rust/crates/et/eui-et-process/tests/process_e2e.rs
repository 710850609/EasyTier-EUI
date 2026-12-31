//! M4 验收：`eui-et-process` 配合假 `easytier-core` / `easytier-cli` 二进制的端到端集成测试。
//!
//! 覆盖：
//! - `check_peers`：RPC 延迟就绪 + 先失败后成功、核心提前退出、RPC 永不监听超时、max_wait 耗尽返回最后结果；
//!   每条路径结束后临时 core 进程都被回收。
//! - `ProcessAdapter` 前台路径：`start_network`（pid/meta/et_run 落盘）→ `status` → `get_peers`（peer 与 route+proxy 双分支）
//!   → `change_log_level` → `stop_network`。
//! - `ProcessAdapter` 系统服务路径：`install`（2.7.0 `--core-args` 与 2.6.x 兼容分支、跳过缺失配置）→ 服务 start/stop/status/uninstall。

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use eui_config::{et_run, Layout};
use eui_domain::InstanceId;
use eui_et::adapter::{EtAdapter, ServiceStatus, SystemServiceControl};
use eui_et::models::{LogLevel, PeerQuery};
use eui_et_process::check_peers::{check_peers_with_options, CheckPeersOptions};
use eui_et_process::service::needs_core_args;
use eui_et_process::ProcessAdapter;
use eui_process::pid;

struct TempSandbox(PathBuf);

impl TempSandbox {
    fn new(tag: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("eui-m4-{}-{}-{}", std::process::id(), tag, nanos));
        fs::create_dir_all(&dir).expect("create temp sandbox");
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempSandbox {
    fn drop(&mut self) {
        let temp_root = std::env::temp_dir();
        let name_ok = self
            .0
            .file_name()
            .and_then(|s| s.to_str())
            .map(|s| s.starts_with("eui-m4-"))
            .unwrap_or(false);
        if self.0.parent() == Some(temp_root.as_path()) && name_ok && self.0.exists() {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
}

struct FakeBins {
    core: PathBuf,
    cli: PathBuf,
    dir: PathBuf,
}

fn link_or_copy(src: &Path, dst: &Path) {
    if fs::hard_link(src, dst).is_ok() {
        return;
    }
    fs::copy(src, dst).expect("copy fake binary");
}

/// 为每个测试创建独立的二进制目录（假桩从 `current_exe` 所在目录读配置，互不干扰）。
fn setup_fake_bins(sandbox: &TempSandbox) -> FakeBins {
    let bin_dir = sandbox.path().join("fake-bin");
    fs::create_dir_all(&bin_dir).unwrap();
    let core_src = PathBuf::from(env!("CARGO_BIN_EXE_fake-easytier-core"));
    let cli_src = PathBuf::from(env!("CARGO_BIN_EXE_fake-easytier-cli"));
    let core = bin_dir.join(core_src.file_name().unwrap());
    let cli = bin_dir.join(cli_src.file_name().unwrap());
    link_or_copy(&core_src, &core);
    link_or_copy(&cli_src, &cli);
    FakeBins {
        core,
        cli,
        dir: bin_dir,
    }
}

fn write_fake_config(bins: &FakeBins, value: serde_json::Value) {
    fs::write(
        bins.dir.join("fake-config.json"),
        serde_json::to_vec_pretty(&value).unwrap(),
    )
    .unwrap();
}

fn spawn_core_pids(bins: &FakeBins) -> Vec<u32> {
    fs::read_to_string(bins.dir.join("core-pids.log"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.trim().parse::<u32>().ok())
        .collect()
}

fn assert_all_spawned_cores_stopped(bins: &FakeBins) {
    let pids = spawn_core_pids(bins);
    assert!(!pids.is_empty(), "expected at least one fake core spawned");
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let alive: Vec<u32> = pids.iter().copied().filter(|p| pid::is_alive(*p)).collect();
        if alive.is_empty() {
            return;
        }
        if Instant::now() > deadline {
            panic!("fake core processes still alive after cleanup: {alive:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn fast_opts() -> CheckPeersOptions {
    CheckPeersOptions {
        rpc_ready_timeout: Duration::from_secs(5),
        poll_interval: Duration::from_millis(50),
        cli_timeout: Duration::from_secs(3),
    }
}

fn peer_probe_json(uris: &[&str]) -> String {
    let items: Vec<serde_json::Value> = uris
        .iter()
        .enumerate()
        .map(|(i, u)| {
            serde_json::json!({
                "route": {
                    "peer_id": 500 + i,
                    "hostname": format!("PublicServer_node{i}"),
                    "feature_flag": { "avoid_relay_data": true }
                },
                "peer": {
                    "peer_id": 500 + i,
                    "conns": [{
                        "conn_id": format!("c{i}"),
                        "tunnel": { "tunnel_type": "tcp", "remote_addr": { "url": u } },
                        "stats": { "latency_us": 23500 + (i as i64) * 1000, "rx_bytes": 0, "tx_bytes": 0 }
                    }]
                }
            })
        })
        .collect();
    serde_json::to_string(&items).unwrap()
}

#[test]
fn check_peers_waits_rpc_retries_and_cleans_temp_core() {
    let sb = TempSandbox::new("cp-ok");
    let bins = setup_fake_bins(&sb);
    let success_file = bins.dir.join("peer-success.json");
    let good_uris = ["tcp://198.51.100.10:11010", "udp://198.51.100.20:11010"];
    fs::write(&success_file, peer_probe_json(&good_uris)).unwrap();

    write_fake_config(
        &bins,
        serde_json::json!({
            "core_mode": "normal",
            "rpc_delay_ms": 150,
            "peer_fail_times": 2,
            "peer_success_file": success_file.to_string_lossy(),
        }),
    );

    let all_uris: Vec<String> = [
        "tcp://198.51.100.10:11010",
        "udp://198.51.100.20:11010",
        "tcp://192.0.2.99:11010",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();

    let res = check_peers_with_options(
        &bins.core.to_string_lossy(),
        &bins.cli.to_string_lossy(),
        &all_uris,
        Duration::from_secs(8),
        fast_opts(),
    )
    .unwrap();

    assert_eq!(res.success.len(), 2);
    assert_eq!(res.fail, vec!["tcp://192.0.2.99:11010".to_string()]);
    let first = &res.success["tcp://198.51.100.10:11010"];
    assert_eq!(first.hostname, "node0", "去掉 PublicServer_ 前缀");
    assert_eq!(first.latency, 23);
    assert!(!first.relay);
    assert_all_spawned_cores_stopped(&bins);
}

#[test]
fn check_peers_handles_early_exit_and_rpc_timeout() {
    let uris = vec!["tcp://198.51.100.30:11010".to_string()];

    // 1. core 提前退出
    let sb1 = TempSandbox::new("cp-exit");
    let b1 = setup_fake_bins(&sb1);
    write_fake_config(&b1, serde_json::json!({ "core_mode": "exit-early" }));
    let start = Instant::now();
    let r1 = check_peers_with_options(
        &b1.core.to_string_lossy(),
        &b1.cli.to_string_lossy(),
        &uris,
        Duration::from_secs(10),
        fast_opts(),
    )
    .unwrap();
    assert_eq!(r1.fail, uris);
    assert!(r1.success.is_empty());
    assert!(start.elapsed() < Duration::from_secs(3));
    assert_all_spawned_cores_stopped(&b1);

    // 2. RPC 永不监听 → rpc_ready_timeout 超时兜底
    let sb2 = TempSandbox::new("cp-norpc");
    let b2 = setup_fake_bins(&sb2);
    write_fake_config(&b2, serde_json::json!({ "core_mode": "no-rpc" }));
    let opts = CheckPeersOptions {
        rpc_ready_timeout: Duration::from_millis(300),
        ..fast_opts()
    };
    let start2 = Instant::now();
    let r2 = check_peers_with_options(
        &b2.core.to_string_lossy(),
        &b2.cli.to_string_lossy(),
        &uris,
        Duration::from_secs(10),
        opts,
    )
    .unwrap();
    assert_eq!(r2.fail, uris);
    assert!(start2.elapsed() < Duration::from_secs(3));
    assert_all_spawned_cores_stopped(&b2);
}

#[test]
fn check_peers_max_wait_returns_partial_and_adapter_method_works() {
    let sb = TempSandbox::new("cp-maxwait");
    let bins = setup_fake_bins(&sb);
    // 只成功 1 个，另一个永远不成功 → max_wait 到期返回部分成功
    let partial_file = bins.dir.join("partial.json");
    fs::write(
        &partial_file,
        peer_probe_json(&["tcp://198.51.100.40:11010"]),
    )
    .unwrap();
    write_fake_config(
        &bins,
        serde_json::json!({
            "peer_fail_times": 1,
            "peer_success_file": partial_file.to_string_lossy(),
        }),
    );

    let uris = vec![
        "tcp://198.51.100.40:11010".to_string(),
        "tcp://192.0.2.88:11010".to_string(),
    ];
    let adapter = ProcessAdapter::new(&bins.cli, &bins.core, Layout::new(sb.path().join("layout")));
    // 首个 CLI 轮询会被 fake 桩置为失败，随后在 max_wait 到期前返回部分成功；
    // 预留 2s 避免高负载机器上进程启动/CLI 调用抖动导致首轮就超时。
    let res = adapter
        .check_peers(uris.clone(), Duration::from_secs(2))
        .unwrap();
    assert_eq!(res.success.len(), 1);
    assert_eq!(res.fail, vec!["tcp://192.0.2.88:11010".to_string()]);
    assert_all_spawned_cores_stopped(&bins);
}

fn read_cli_calls(bins: &FakeBins) -> Vec<Vec<String>> {
    fs::read_to_string(bins.dir.join("cli-calls.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect()
}

#[test]
fn process_adapter_foreground_and_get_peers_end_to_end() {
    let sb = TempSandbox::new("fg");
    let bins = setup_fake_bins(&sb);
    let layout = Layout::new(sb.path().join("layout"));
    fs::create_dir_all(layout.config_dir()).unwrap();
    fs::create_dir_all(layout.data_dir()).unwrap();

    let inst = InstanceId::from_profile("node-a").unwrap();
    let cfg_path = layout.et_config_file(inst.profile());
    fs::write(&cfg_path, "instance_name = \"node-a\"\n").unwrap();

    // 预置 et_run log_level=debug，验证 start_network 传给 core
    let mut run_map = et_run::load(&layout.et_run_file()).unwrap();
    let mut pre = et_run::EtRunInfo::new(inst.profile());
    pre.log_level = "debug".to_string();
    run_map.insert(inst.profile().to_string(), pre);
    et_run::save(&layout.et_run_file(), &run_map).unwrap();

    let route_fixture = include_str!("fixtures/cli_route_list.json");
    let route_file = bins.dir.join("route-list.json");
    fs::write(&route_file, route_fixture).unwrap();
    let proxy_file = bins.dir.join("proxy.json");
    fs::write(&proxy_file, include_str!("fixtures/cli_proxy.json")).unwrap();

    // 从 route fixture 抽取非 Local peer 数组作为 peer 命令输出
    let parsed: serde_json::Value = serde_json::from_str(route_fixture).unwrap();
    let peer_items: Vec<serde_json::Value> = parsed["peer_routes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|pr| serde_json::json!({ "route": pr["route"], "peer": pr["peer"] }))
        .collect();
    let peer_file = bins.dir.join("peer-list.json");
    fs::write(&peer_file, serde_json::to_string(&peer_items).unwrap()).unwrap();

    write_fake_config(
        &bins,
        serde_json::json!({
            "route_file": route_file.to_string_lossy(),
            "proxy_file": proxy_file.to_string_lossy(),
            "peer_success_file": peer_file.to_string_lossy(),
        }),
    );

    let adapter = ProcessAdapter::new(&bins.cli, &bins.core, layout.clone());

    // 未启动时 get_peers 无 rpc_portal → []
    assert!(adapter
        .get_peers(
            &inst,
            PeerQuery {
                relay_path: true,
                proxy_info: true
            }
        )
        .unwrap()
        .is_empty());

    adapter.start_network(&cfg_path, &inst).unwrap();
    assert!(adapter.status(&inst).unwrap());

    // pid 文件名为 `<profile 去 .toml>.pid`
    let pid_file = layout.data_dir().join("node-a.pid");
    let child_pid = pid::read_pid_file(&pid_file).expect("pid file written");
    assert!(pid::is_alive(child_pid));

    let map = et_run::load(&layout.et_run_file()).unwrap();
    assert!(!map[inst.profile()].use_system_service);
    assert!(map[inst.profile()].rpc_portal.is_some());

    // 分支 1：peer 路径（relay_path=false, proxy_info=false）
    let peer_views = adapter
        .get_peers(
            &inst,
            PeerQuery {
                relay_path: false,
                proxy_info: false,
            },
        )
        .unwrap();
    assert_eq!(peer_views.len(), 3);
    assert!(peer_views.iter().all(|v| v.cost != "Local"));

    // 分支 2：route + relay + proxy 路径
    let route_views = adapter
        .get_peers(
            &inst,
            PeerQuery {
                relay_path: true,
                proxy_info: true,
            },
        )
        .unwrap();
    assert_eq!(route_views.len(), 4);
    assert_eq!(route_views[0].cost, "Local");
    let alpha = route_views.iter().find(|v| v.ipv4 == "10.10.0.2").unwrap();
    assert!(!alpha.relay_path.is_empty() || alpha.cost == "p2p");
    assert!(
        !alpha.proxy_info.is_empty(),
        "proxy_info 应通过 fake cli proxy 填充"
    );

    adapter.change_log_level(LogLevel::Debug).unwrap();
    let calls = read_cli_calls(&bins);
    assert!(calls.iter().any(|c| c.iter().any(|a| a == "logger")));

    adapter.stop_network(&inst).unwrap();
    assert!(!adapter.status(&inst).unwrap());
    assert!(!pid_file.exists());
    assert!(!pid::is_alive(child_pid));
}

#[test]
fn change_log_level_skips_stopped_instances() {
    let sb = TempSandbox::new("loglevel-stopped");
    let bins = setup_fake_bins(&sb);
    let layout = Layout::new(sb.path().join("layout"));
    fs::create_dir_all(layout.config_dir()).unwrap();
    fs::create_dir_all(layout.data_dir()).unwrap();
    let inst = InstanceId::from_profile("stopped").unwrap();
    let mut map = et_run::load(&layout.et_run_file()).unwrap();
    let mut info = et_run::EtRunInfo::new(inst.profile());
    info.rpc_portal = Some("127.0.0.1:1".into());
    map.insert(inst.profile().to_string(), info);
    et_run::save(&layout.et_run_file(), &map).unwrap();

    let adapter = ProcessAdapter::new(&bins.cli, &bins.core, layout);
    adapter.change_log_level(LogLevel::Debug).unwrap();
    let calls = read_cli_calls(&bins);
    assert!(
        !calls.iter().any(|c| c.iter().any(|a| a == "logger")),
        "已停止实例不应调用 logger set: {calls:?}"
    );
}

#[test]
fn process_adapter_system_service_install_and_lifecycle() {
    let sb = TempSandbox::new("svc");
    let bins = setup_fake_bins(&sb);
    let layout = Layout::new(sb.path().join("layout"));
    fs::create_dir_all(layout.config_dir()).unwrap();
    fs::create_dir_all(layout.data_dir()).unwrap();

    let i1 = InstanceId::from_profile("svc-a").unwrap();
    let i2 = InstanceId::from_profile("svc-missing").unwrap();
    fs::write(layout.et_config_file(i1.profile()), "# cfg a\n").unwrap();

    write_fake_config(
        &bins,
        serde_json::json!({ "version_text": "easytier-core 2.7.0-test" }),
    );

    let adapter = ProcessAdapter::new(&bins.cli, &bins.core, layout.clone());

    // 空 profiles 报错
    assert!(SystemServiceControl::install(&adapter, &[], LogLevel::Error).is_err());

    SystemServiceControl::install(&adapter, &[i1.clone(), i2.clone()], LogLevel::Warn).unwrap();
    assert_eq!(
        SystemServiceControl::service_status(&adapter).unwrap(),
        ServiceStatus::Stopped
    );

    let calls = read_cli_calls(&bins);
    let install_call = calls
        .iter()
        .find(|c| c.windows(2).any(|w| w[0] == "service" && w[1] == "install"))
        .expect("install argv logged");
    assert!(
        install_call.contains(&"--core-args".to_string()),
        "2.7.0 必须带 --core-args"
    );
    assert!(install_call.contains(&"--display-name".to_string()));
    assert!(install_call
        .windows(2)
        .any(|w| w[0] == "--description" && w[1] == "易组网-启动配置:svc-a.toml,svc-missing.toml"));
    assert!(install_call
        .windows(2)
        .any(|w| w[0] == "--file-log-level" && w[1] == "warning"));
    // 存在的配置传 -c，不存在的跳过
    assert!(install_call
        .windows(2)
        .any(|w| w[0] == "-c" && w[1].ends_with("svc-a.toml")));
    assert_eq!(install_call.iter().filter(|a| *a == "-c").count(), 1);

    let map = et_run::load(&layout.et_run_file()).unwrap();
    for inst in [&i1, &i2] {
        let info = &map[inst.profile()];
        assert!(info.use_system_service && info.autostart);
        assert!(info.rpc_portal.is_some());
    }

    // 未启动时 status=false；start_network 走 service start 而不拉起 core 进程
    assert!(!adapter.status(&i1).unwrap());
    adapter
        .start_network(&layout.et_config_file(i1.profile()), &i1)
        .unwrap();
    assert!(adapter.status(&i1).unwrap());
    assert!(
        spawn_core_pids(&bins).is_empty(),
        "系统服务模式下不应 spawn easytier-core"
    );

    adapter.stop_network(&i1).unwrap();
    assert!(!adapter.status(&i1).unwrap());

    SystemServiceControl::uninstall(&adapter).unwrap();
    assert_eq!(
        SystemServiceControl::service_status(&adapter).unwrap(),
        ServiceStatus::NotInstalled
    );

    // 2.6.x 不带 --core-args（fake core --version 输出 2.6.4）
    write_fake_config(
        &bins,
        serde_json::json!({ "version_text": "easytier-core 2.6.4" }),
    );
    SystemServiceControl::install(&adapter, std::slice::from_ref(&i1), LogLevel::Error).unwrap();
    let calls2 = read_cli_calls(&bins);
    let install_calls: Vec<_> = calls2
        .iter()
        .filter(|c| c.windows(2).any(|w| w[0] == "service" && w[1] == "install"))
        .collect();
    assert_eq!(install_calls.len(), 2);
    assert!(!install_calls[1].contains(&"--core-args".to_string()));

    assert!(needs_core_args("v2.7.0"));
    assert!(!needs_core_args("v2.6.4"));
}
