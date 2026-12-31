//! 假 `easytier-cli` 二进制桩：支持 service 状态机、命令日志、route list/proxy/peer/logger 模拟。

#[path = "fake_common/mod.rs"]
mod fake_common;

use std::fs;
use std::path::PathBuf;

fn read_file_or(path: &Option<String>, fallback: &str) -> String {
    path.as_ref()
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_else(|| fallback.to_string())
}

fn bump_counter(path: &PathBuf) -> u32 {
    let cur: u32 = fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0);
    let next = cur + 1;
    let _ = fs::write(path, next.to_string());
    next
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = fake_common::exe_dir();

    // 记录每次调用（JSONL），供测试断言 argv 顺序与参数
    if let Ok(line) = serde_json::to_string(&args) {
        if let Ok(mut f) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(dir.join("cli-calls.jsonl"))
        {
            use std::io::Write;
            let _ = writeln!(f, "{line}");
        }
    }

    let cfg = fake_common::config();
    let state_file = dir.join("service-state.txt");

    if let Some(pos) = args.iter().position(|a| a == "service") {
        let action = args.get(pos + 1).map(String::as_str).unwrap_or("");
        match action {
            "install" => {
                let _ = fs::write(&state_file, "stopped");
                println!("service installed");
                return;
            }
            "start" => {
                let _ = fs::write(&state_file, "running");
                println!("service started");
                return;
            }
            "stop" => {
                let _ = fs::write(&state_file, "stopped");
                println!("service stopped");
                return;
            }
            "uninstall" => {
                let _ = fs::write(&state_file, "not installed");
                println!("service uninstalled");
                return;
            }
            "status" => {
                let st = fs::read_to_string(&state_file).unwrap_or_else(|_| "not installed".into());
                // 对齐真实 easytier-cli 输出带前缀，兼容 Python `find(...) > 0` 判定。
                println!("service is {}", st.trim());
                return;
            }
            _ => {}
        }
    }

    if args.iter().any(|a| a == "logger") {
        println!("ok");
        return;
    }

    if args.iter().any(|a| a == "route") && args.iter().any(|a| a == "list") {
        println!(
            "{}",
            read_file_or(&cfg.route_file, "{\"node_info\":null,\"peer_routes\":[]}")
        );
        return;
    }

    if args.iter().any(|a| a == "proxy") {
        println!("{}", read_file_or(&cfg.proxy_file, "[]"));
        return;
    }

    if args.iter().any(|a| a == "peer") {
        let count = bump_counter(&dir.join("peer-poll-count.txt"));
        if count <= cfg.peer_fail_times {
            println!("[]");
        } else {
            let fallback = read_file_or(&cfg.peer_success_file, "[]");
            println!("{fallback}");
        }
        return;
    }

    // 未知命令模拟连接失败
    eprintln!("failed to connect to server");
    std::process::exit(1);
}
