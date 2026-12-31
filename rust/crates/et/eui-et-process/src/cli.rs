//! 命令行构建（对齐 `core_foreground_adapter` / `core_background_adapter`）。

/// `easytier-core --version`
pub fn version_cmd(core: &str) -> Vec<String> {
    vec![core.to_string(), "--version".to_string()]
}

/// `easytier-core -c <toml> -r <portal> --file-log-dir ... --file-log-level ... --file-log-size 20`
pub fn start_cmd(
    core: &str,
    toml: &str,
    portal: &str,
    log_dir: &str,
    log_level: &str,
) -> Vec<String> {
    vec![
        core.to_string(),
        "-c".to_string(),
        toml.to_string(),
        "-r".to_string(),
        portal.to_string(),
        "--file-log-dir".to_string(),
        log_dir.to_string(),
        "--file-log-level".to_string(),
        log_level.to_string(),
        "--file-log-size".to_string(),
        "20".to_string(),
    ]
}

/// `easytier-cli -o json --rpc-portal <portal> peer`
pub fn peer_query_cmd(cli: &str, portal: &str) -> Vec<String> {
    vec![
        cli.to_string(),
        "-o".to_string(),
        "json".to_string(),
        "--rpc-portal".to_string(),
        portal.to_string(),
        "peer".to_string(),
    ]
}

/// `easytier-cli -v --rpc-portal <portal> route list`
pub fn route_query_cmd(cli: &str, portal: &str) -> Vec<String> {
    vec![
        cli.to_string(),
        "-v".to_string(),
        "--rpc-portal".to_string(),
        portal.to_string(),
        "route".to_string(),
        "list".to_string(),
    ]
}

/// `easytier-cli -o json --rpc-portal <portal> proxy`
pub fn proxy_query_cmd(cli: &str, portal: &str) -> Vec<String> {
    vec![
        cli.to_string(),
        "-o".to_string(),
        "json".to_string(),
        "--rpc-portal".to_string(),
        portal.to_string(),
        "proxy".to_string(),
    ]
}

/// `easytier-cli -v -p <portal> -o json peer`（check_peers 探测用，短参数）
pub fn peer_check_cmd(cli: &str, portal: &str) -> Vec<String> {
    vec![
        cli.to_string(),
        "-v".to_string(),
        "-p".to_string(),
        portal.to_string(),
        "-o".to_string(),
        "json".to_string(),
        "peer".to_string(),
    ]
}

/// `easytier-cli --rpc-portal <portal> logger set <level>`
pub fn logger_set_cmd(cli: &str, portal: &str, level: &str) -> Vec<String> {
    vec![
        cli.to_string(),
        "--rpc-portal".to_string(),
        portal.to_string(),
        "logger".to_string(),
        "set".to_string(),
        level.to_string(),
    ]
}

pub fn service_status_cmd(cli: &str) -> Vec<String> {
    vec![cli.to_string(), "service".to_string(), "status".to_string()]
}

pub fn service_start_cmd(cli: &str) -> Vec<String> {
    vec![cli.to_string(), "service".to_string(), "start".to_string()]
}

pub fn service_stop_cmd(cli: &str) -> Vec<String> {
    vec![cli.to_string(), "service".to_string(), "stop".to_string()]
}

pub fn service_uninstall_cmd(cli: &str) -> Vec<String> {
    vec![
        cli.to_string(),
        "service".to_string(),
        "uninstall".to_string(),
    ]
}

/// `easytier-cli service install ... [--core-args] --rpc-portal ... -c <cfg>...`
///
/// 对齐 `core_background_adapter.system_service_install`：2.7.0+ 或 Nightly 需 `--core-args`，
/// 之后紧跟 core 参数（`--rpc-portal`/`--file-log-*` 与 `-c` 配置列表）。
#[allow(clippy::too_many_arguments)]
pub fn service_install_cmd(
    cli: &str,
    core: &str,
    display_name: &str,
    description: &str,
    work_dir: &str,
    portal: &str,
    log_dir: &str,
    log_level: &str,
    cfg_args: &[String],
    use_core_args: bool,
) -> Vec<String> {
    let mut cmd = vec![
        cli.to_string(),
        "service".to_string(),
        "install".to_string(),
        "--display-name".to_string(),
        display_name.to_string(),
        "--description".to_string(),
        description.to_string(),
        "--core-path".to_string(),
        core.to_string(),
        "--service-work-dir".to_string(),
        work_dir.to_string(),
    ];
    if use_core_args {
        cmd.push("--core-args".to_string());
    }
    cmd.extend([
        "--rpc-portal".to_string(),
        portal.to_string(),
        "--file-log-dir".to_string(),
        log_dir.to_string(),
        "--file-log-level".to_string(),
        log_level.to_string(),
        "--file-log-size".to_string(),
        "20".to_string(),
    ]);
    cmd.extend(cfg_args.iter().cloned());
    cmd
}

/// 临时 core 用于 peer 检测（对齐 `check_peers`）：
/// `--console-log-level ERROR --no-listener --private-mode true --rpc-portal <portal>
///  --network-name <n> --network-secret <s> -p <uri>...`
pub fn check_core_cmd(
    core: &str,
    portal: &str,
    network_name: &str,
    network_secret: &str,
    uris: &[String],
) -> Vec<String> {
    let mut cmd = vec![
        core.to_string(),
        "--console-log-level".to_string(),
        "ERROR".to_string(),
        "--no-listener".to_string(),
        "--private-mode".to_string(),
        "true".to_string(),
        "--rpc-portal".to_string(),
        portal.to_string(),
        "--network-name".to_string(),
        network_name.to_string(),
        "--network-secret".to_string(),
        network_secret.to_string(),
    ];
    for uri in uris {
        cmd.push("-p".to_string());
        cmd.push(uri.clone());
    }
    cmd
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_cmd_matches_python() {
        let cmd = start_cmd(
            "easytier-core",
            "a.toml",
            "127.0.0.1:16888",
            "/logs",
            "error",
        );
        assert_eq!(
            cmd,
            vec![
                "easytier-core",
                "-c",
                "a.toml",
                "-r",
                "127.0.0.1:16888",
                "--file-log-dir",
                "/logs",
                "--file-log-level",
                "error",
                "--file-log-size",
                "20",
            ]
        );
    }

    #[test]
    fn check_core_cmd_has_peers() {
        let cmd = check_core_cmd(
            "easytier-core",
            "127.0.0.1:16999",
            "n1",
            "s1",
            &["tcp://1.2.3.4:11010".to_string()],
        );
        assert!(cmd.windows(2).any(|w| w == ["-p", "tcp://1.2.3.4:11010"]));
        assert!(cmd.iter().any(|a| a == "--no-listener"));
    }
}
