//! 假 `easytier-core` 二进制桩：模拟 `--version`、正常监听 RPC、不监听 RPC、启动后提前退出。

#[path = "fake_common/mod.rs"]
mod fake_common;

use std::io;
use std::net::TcpListener;
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{}", fake_common::config().version_text);
        return;
    }

    let dir = fake_common::exe_dir();
    let pid_log = dir.join("core-pids.log");
    if let Ok(mut existing) = std::fs::read_to_string(&pid_log) {
        existing.push_str(&format!("{}\n", std::process::id()));
        let _ = std::fs::write(&pid_log, existing);
    } else {
        let _ = std::fs::write(&pid_log, format!("{}\n", std::process::id()));
    }

    let cfg = fake_common::config();
    if cfg.core_mode == "exit-early" {
        std::thread::sleep(Duration::from_millis(80));
        std::process::exit(1);
    }

    if cfg.core_mode == "no-rpc" {
        std::thread::sleep(Duration::from_secs(60));
        return;
    }

    if cfg.rpc_delay_ms > 0 {
        std::thread::sleep(Duration::from_millis(cfg.rpc_delay_ms));
    }

    let portal = fake_common::arg_value(&args, &["--rpc-portal", "-r"])
        .unwrap_or_else(|| "127.0.0.1:16888".to_string());
    run_listener(&portal);
}

fn run_listener(portal: &str) {
    let listener = match TcpListener::bind(portal) {
        Ok(l) => l,
        Err(_) => std::process::exit(2),
    };
    let _ = listener.set_nonblocking(true);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        match listener.accept() {
            Ok((_s, _)) => drop(_s),
            Err(ref e) if e.kind() == io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}
