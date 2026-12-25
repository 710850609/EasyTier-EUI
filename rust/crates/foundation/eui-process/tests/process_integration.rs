//! M2 里程碑集成测试：假进程桩（启动/退出/stale pid/PID 复用/进程树清理/Job Object/文件锁/端口）。

use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use eui_process::{pid, spawn, status, stop, FileLock};

fn fake_proc() -> &'static str {
    env!("CARGO_BIN_EXE_fake-proc")
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("eui-proc-it-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// 启动一个立即可回收确定 PID 的短命进程，拿到一个必然不存活的 PID。
fn dead_pid() -> u32 {
    let mut child = std::process::Command::new(fake_proc())
        .arg("exit-now")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let pid = child.id();
    let _ = child.wait();
    pid
}

#[test]
fn stale_pid_file_and_meta_cleanup() {
    let dir = unique_temp_dir("stale");
    let pid_file = dir.join("pid.txt");
    let dead = dead_pid();
    pid::write_pid_file(&pid_file, dead).unwrap();
    let meta_path = pid::meta_file_for(&pid_file);
    std::fs::write(&meta_path, b"{\"pid\":1,\"start_time\":1,\"exe\":\"x\"}").unwrap();

    let st = status::status_from_pid_file(&pid_file, None);
    assert!(!st.running);
    assert_eq!(st.pid, Some(dead));
    assert!(st.stale_cleaned);
    assert!(!pid_file.exists());
    assert!(!meta_path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn live_process_pid_meta_verify_and_mismatch() {
    let dir = unique_temp_dir("meta");
    let child_pid = spawn::spawn_detached(fake_proc(), &["sleep", "30"]).unwrap();
    assert!(pid::is_alive(child_pid));
    assert!(pid::process_start_time(child_pid).is_some());

    let meta = pid::ProcessMeta::capture(child_pid).unwrap();
    assert!(meta.verify());
    assert!(meta.exe.exists());

    let pid_file = dir.join("pid.txt");
    pid::write_pid_file(&pid_file, child_pid).unwrap();
    let meta_path = pid::meta_file_for(&pid_file);
    meta.save(&meta_path).unwrap();

    let ok = status::status_from_pid_file(&pid_file, Some(&meta.exe));
    assert!(ok.running && !ok.stale_cleaned);

    // 篡改 start_time 模拟 PID 被复用 -> 判定为非原进程并清理 pid 文件
    let mut fake_meta = meta.clone();
    fake_meta.start_time = fake_meta.start_time.saturating_sub(100_000);
    fake_meta.save(&meta_path).unwrap();
    let mismatch = status::status_from_pid_file(&pid_file, None);
    assert!(!mismatch.running && mismatch.stale_cleaned);
    assert!(!pid_file.exists());

    // 校验不通过后我们仍手动停掉真实子进程（测试清理）
    stop::stop_process(child_pid).unwrap();
    assert!(!pid::is_alive(child_pid));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn sigterm_ignored_escalates_to_sigkill() {
    let child_pid = spawn::spawn_detached(fake_proc(), &["ignore-term", "30"]).unwrap();
    assert!(pid::is_alive(child_pid));
    stop::stop_process_timeout(child_pid, Duration::from_millis(300)).unwrap();
    assert!(
        !pid::is_alive(child_pid),
        "ignore-term process must be SIGKILLed"
    );
}

#[test]
fn spawn_child_tree_cleanup() {
    let dir = unique_temp_dir("tree");
    let pid_file = dir.join("pid.txt");
    let parent_pid = spawn::spawn_detached(fake_proc(), &["spawn-child", "30"]).unwrap();
    pid::write_pid_file(&pid_file, parent_pid).unwrap();
    assert!(
        status::status_from_pid_file(&pid_file, Some(&pid::process_exe(parent_pid).unwrap()))
            .running
    );

    stop::stop_process_timeout(parent_pid, Duration::from_secs(1)).unwrap();
    assert!(!pid::is_alive(parent_pid));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn job_object_kill_on_close() {
    let job = spawn::JobObject::new().unwrap();
    let child_pid = job.spawn_in_job(fake_proc(), &["sleep", "60"]).unwrap();
    assert!(pid::is_alive(child_pid));
    drop(job);
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) && pid::is_alive(child_pid) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        !pid::is_alive(child_pid),
        "job close must kill child process"
    );
}

#[test]
fn advisory_file_lock_survives_stale_files() {
    let dir = unique_temp_dir("lock");
    let lock_path = dir.join("service.lock");
    // 预先遗留“陈旧锁文件”（含已死亡 PID）不应阻塞获取锁
    std::fs::write(&lock_path, dead_pid().to_string()).unwrap();
    let lock1 = FileLock::acquire(&lock_path).unwrap();
    assert!(lock1.is_some());
    assert!(FileLock::acquire(&lock_path).unwrap().is_none());
    drop(lock1);
    assert!(FileLock::acquire(&lock_path).unwrap().is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cross_process_lock_released_on_crash_kill() {
    let dir = unique_temp_dir("crash-lock");
    let lock_path = dir.join("app.lock");
    let ready_path = dir.join("ready.flag");
    let child_pid = spawn::spawn_detached(
        fake_proc(),
        &[
            "hold-lock",
            &lock_path.to_string_lossy(),
            &ready_path.to_string_lossy(),
            "60",
        ],
    )
    .unwrap();

    let deadline = Instant::now() + Duration::from_secs(8);
    while Instant::now() < deadline && !ready_path.exists() {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        ready_path.exists(),
        "child must acquire lock and signal ready"
    );
    assert!(
        FileLock::acquire(&lock_path).unwrap().is_none(),
        "parent cannot acquire while child holds it"
    );

    // 强杀子进程（模拟崩溃，不执行 Drop/清理），内核锁必须被释放。
    #[cfg(unix)]
    unsafe {
        libc::kill(child_pid as i32, libc::SIGKILL);
    }
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("taskkill")
            .args(["/PID", &child_pid.to_string(), "/F"])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut reacquired = false;
    while Instant::now() < deadline {
        if let Ok(Some(g)) = FileLock::acquire(&lock_path) {
            reacquired = true;
            drop(g);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        reacquired,
        "lock must be reacquirable after child crash kill"
    );
    stop::stop_process(child_pid).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn fake_port_server_blocks_then_releases_port() {
    // Retry: a freshly released ephemeral port can briefly be grabbed by another
    // process/test on shared CI runners.
    let free_port = loop {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        if status::is_port_available(port) {
            break port;
        }
    };

    let child_pid =
        spawn::spawn_detached(fake_proc(), &["port-server", &free_port.to_string(), "30"]).unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && status::is_port_available(free_port) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        !status::is_port_available(free_port),
        "fake server should hold port"
    );
    assert!(status::is_tcp_reachable(
        "127.0.0.1",
        free_port,
        Duration::from_secs(1)
    ));

    stop::stop_process(child_pid).unwrap();
    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline && !status::is_port_available(free_port) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        status::is_port_available(free_port),
        "port released after stop"
    );
}
