//! 验证真实 `easytier_ffi`：符号解析 + parse_config + collect_network_infos。
//!
//! 用法：
//!   cargo run -p eui-et-ffi --example verify_real -- <path-to-easytier_ffi.dll>

use std::path::PathBuf;

use eui_et_ffi::FfiAdapter;

fn main() {
    let path = PathBuf::from(
        std::env::args()
            .nth(1)
            .expect("usage: verify_real <ffi-lib-path>"),
    );

    let adapter = match FfiAdapter::load(&path) {
        Ok(a) => a,
        Err(e) => {
            println!("LOAD_FAILED: {e}");
            std::process::exit(1);
        }
    };
    println!("LOADED: {}", path.display());
    let caps = adapter.capabilities();
    println!("capabilities.call_json_rpc = {}", caps.call_json_rpc);
    println!(
        "capabilities.config_server_client = {}",
        caps.config_server_client
    );

    // 用 check_peers 风格的临时配置做 parse_config
    let toml = "instance_name = \"verify\"\nnetwork_name = \"verify\"\nnetwork_secret = \"verify\"\nno_listener = true\nprivate_mode = true\n";
    match adapter.parse_config(toml) {
        Ok(()) => println!("parse_config: OK"),
        Err(e) => println!("parse_config: ERR {e}"),
    }

    // 无运行实例时 collect_network_infos 应返回空（或报错，视实现而定）
    match adapter.collect_network_infos() {
        Ok(infos) => {
            println!("collect_network_infos: {} instances", infos.len());
            for (k, v) in &infos {
                let running = v.get("running").and_then(|r| r.as_bool()).unwrap_or(false);
                println!("  - {k}: running={running}");
            }
        }
        Err(e) => println!("collect_network_infos: ERR {e}"),
    }
}
