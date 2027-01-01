//! `eui-boot-agent` 二进制入口。

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match eui_boot_agent::run_cli(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("eui-boot-agent: {err}");
            ExitCode::FAILURE
        }
    }
}
