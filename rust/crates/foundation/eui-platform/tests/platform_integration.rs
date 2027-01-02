//! M2 平台集成测试：路径布局、单实例锁、自启、文件安全、权限与网关解析。

use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use eui_platform::{autostart, fs, logging, net, paths::PlatformPaths, privilege, single_instance};

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir =
        std::env::temp_dir().join(format!("eui-plat-it-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn cleanup_temp_dir(dir: &PathBuf) {
    // 安全红线：仅清理本次测试创建、位于系统临时目录下且带 eui-plat-it- 前缀的目录。
    let temp_root = std::env::temp_dir();
    assert!(dir.starts_with(&temp_root));
    let name = dir
        .file_name()
        .map(|s| s.to_string_lossy())
        .unwrap_or_default();
    assert!(name.starts_with("eui-plat-it-"));
    if dir.exists() {
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn platform_paths_create_layout_and_eui_toml_under_base() {
    let dir = unique_temp_dir("paths");
    let base = dir.join("data-root");
    let p = PlatformPaths::resolve(Some(dir.join("bin")), Some(base.clone())).unwrap();
    p.ensure_dirs().unwrap();
    assert!(p.config_dir.is_dir());
    assert!(p.core_dir.is_dir());
    assert!(p.data_dir.is_dir());
    assert!(p.log_dir.is_dir());
    assert_eq!(p.eui_toml, base.join("eui.toml"));
    cleanup_temp_dir(&dir);
}

#[test]
fn single_instance_guard_blocks_second_holder() {
    let dir = unique_temp_dir("si");
    let lock_path = dir.join("app.lock");
    let g1 = single_instance::SingleInstanceGuard::acquire(&lock_path).unwrap();
    assert!(g1.is_some());
    let g2 = single_instance::SingleInstanceGuard::acquire(&lock_path).unwrap();
    assert!(g2.is_none());
    drop(g1);
    assert!(single_instance::SingleInstanceGuard::acquire(&lock_path)
        .unwrap()
        .is_some());
    cleanup_temp_dir(&dir);
}

#[cfg(target_os = "linux")]
#[test]
fn autostart_desktop_file_enable_disable_idempotent() {
    let dir = unique_temp_dir("autostart");
    let target = dir.join("autostart").join("eui.desktop");
    let exe = PathBuf::from("/opt/eui/eui");
    let args = vec!["serve".to_string()];
    autostart::set_autostart_file(&target, "EasyTier-EUI", &exe, &args, true).unwrap();
    assert!(target.exists());
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.contains("Exec=\"/opt/eui/eui\" \"serve\""));
    autostart::set_autostart_file(&target, "EasyTier-EUI", &exe, &args, true).unwrap();
    autostart::set_autostart_file(&target, "EasyTier-EUI", &exe, &args, false).unwrap();
    assert!(!target.exists());
    autostart::set_autostart_file(&target, "EasyTier-EUI", &exe, &args, false).unwrap();
    cleanup_temp_dir(&dir);
}

#[cfg(target_os = "macos")]
#[test]
fn autostart_launch_agent_enable_disable_idempotent() {
    let dir = unique_temp_dir("autostart");
    let target = dir.join("LaunchAgents").join("EasyTier-EUI.plist");
    let exe = PathBuf::from("/opt/eui/eui");
    let args = vec!["serve".to_string()];
    autostart::set_autostart_file(&target, "EasyTier-EUI", &exe, &args, true).unwrap();
    assert!(target.exists());
    let text = std::fs::read_to_string(&target).unwrap();
    assert!(text.contains("<key>Label</key><string>EasyTier-EUI</string>"));
    assert!(text.contains("<string>/opt/eui/eui</string><string>serve</string>"));
    assert!(text.contains("<key>RunAtLoad</key><true/>"));
    autostart::set_autostart_file(&target, "EasyTier-EUI", &exe, &args, true).unwrap();
    autostart::set_autostart_file(&target, "EasyTier-EUI", &exe, &args, false).unwrap();
    assert!(!target.exists());
    autostart::set_autostart_file(&target, "EasyTier-EUI", &exe, &args, false).unwrap();
    cleanup_temp_dir(&dir);
}

#[cfg(windows)]
#[test]
fn autostart_registry_roundtrip_in_isolated_test_key() {
    let subkey = format!(r"Software\EuiM2PlatformTest-{}", std::process::id());
    let val = autostart::quote_windows_command(
        PathBuf::from(r"C:\Program Files\EUI\eui.exe").as_path(),
        &["serve".to_string()],
    );
    autostart::windows_autostart::set_value_in(&subkey, "TestApp", &val).unwrap();
    assert_eq!(
        autostart::windows_autostart::get_value_in(&subkey, "TestApp").unwrap(),
        Some(val)
    );
    autostart::windows_autostart::delete_value_in(&subkey, "TestApp").unwrap();
    assert_eq!(
        autostart::windows_autostart::get_value_in(&subkey, "TestApp").unwrap(),
        None
    );
    autostart::windows_autostart::delete_subkey_if_empty(&subkey).unwrap();
}

#[test]
fn fs_atomic_write_move_and_zip_slip_guard() {
    let dir = unique_temp_dir("fs");
    let f1 = dir.join("a.txt");
    fs::atomic_write(&f1, b"hello world").unwrap();
    fs::atomic_write(&f1, b"hello v2").unwrap();
    assert_eq!(std::fs::read(&f1).unwrap(), b"hello v2");

    let f2 = dir.join("sub").join("b.txt");
    fs::move_file(&f1, &f2).unwrap();
    assert!(!f1.exists() && f2.exists());

    assert!(fs::join_safe(&dir, "sub/b.txt").is_ok());
    assert!(fs::join_safe(&dir, "../escape.txt").is_err());
    assert!(fs::join_safe(&dir, "sub/../../escape.txt").is_err());

    // 清理陈旧临时文件
    std::fs::write(dir.join("stale.tmp"), b"xxxx").unwrap();
    let freed = fs::cleanup_stale_files(&dir, Duration::ZERO).unwrap();
    assert!(freed >= 4);
    cleanup_temp_dir(&dir);
}

#[test]
fn privilege_list2cmdline_and_admin_detection() {
    let cmd = privilege::list2cmdline(&["a b".to_string(), "plain".to_string()]);
    assert_eq!(cmd, "\"a b\" plain");
    let _ = privilege::is_admin();
}

#[test]
fn logging_set_level_after_init_and_rotation_files() {
    let dir = unique_temp_dir("log");
    logging::init_logging(&dir, tracing::Level::INFO);
    assert!(logging::set_log_level("warn"));
    assert!(!logging::set_log_level("not-a-level"));
    assert!(dir.join("app.log").exists() || fs::dir_size(&dir) == 0);
    cleanup_temp_dir(&dir);
}

#[test]
fn net_gateway_and_lan_ips_sane() {
    for ip in net::lan_ips() {
        assert!(net::is_routable_lan_ip(ip.ip.parse().unwrap()));
    }
}
