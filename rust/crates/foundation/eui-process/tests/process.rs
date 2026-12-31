//! 进程管理集成测试：spawn → is_alive → stop。

#[cfg(windows)]
fn sleep_cmd() -> (&'static str, Vec<&'static str>) {
    ("ping", vec!["-n", "120", "127.0.0.1"])
}

#[cfg(not(windows))]
fn sleep_cmd() -> (&'static str, Vec<&'static str>) {
    ("sleep", vec!["120"])
}

#[test]
fn spawn_is_alive_then_stop() {
    let (prog, args) = sleep_cmd();
    let pid = eui_process::spawn::spawn_detached(prog, &args).expect("spawn");
    assert!(eui_process::pid::is_alive(pid), "child should be alive");
    eui_process::stop::stop_process(pid).expect("stop");
    std::thread::sleep(std::time::Duration::from_millis(800));
    assert!(!eui_process::pid::is_alive(pid), "child should be dead");
}

#[test]
fn run_cmd_returns_output() {
    let out = eui_process::command::run_cmd("rustc", &["--version"]).expect("run rustc");
    assert!(out.status.success());
    assert!(!out.stdout.is_empty());
}
