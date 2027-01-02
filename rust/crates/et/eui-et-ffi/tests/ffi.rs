//! FFI 集成测试：构建并加载 mock cdylib，验证符号解析、字符串所有权、collect 解析。

use std::path::PathBuf;

fn target_dir() -> PathBuf {
    std::env::var("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../target"))
}

fn mock_lib_path() -> PathBuf {
    let name = if cfg!(windows) {
        "mock_easytier_ffi.dll"
    } else if cfg!(target_os = "macos") {
        "libmock_easytier_ffi.dylib"
    } else {
        "libmock_easytier_ffi.so"
    };
    target_dir().join("debug").join(name)
}

fn ensure_mock_built() -> PathBuf {
    static ONCE: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let path = mock_lib_path();
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../Cargo.toml");
        let st = std::process::Command::new(cargo)
            .args(["build", "--manifest-path"])
            .arg(manifest)
            .args(["-p", "mock-easytier-ffi", "--offline"])
            .status()
            .expect("run cargo build");
        assert!(st.success(), "build mock-easytier-ffi failed");
        assert!(path.exists(), "mock lib not found at {path:?}");
        path
    })
    .clone()
}

#[test]
fn load_and_collect_network_infos() {
    let path = ensure_mock_built();
    let adapter = eui_et_ffi::FfiAdapter::load(&path).expect("load mock ffi");

    // 必需符号齐全，可选符号 call_json_rpc 存在
    assert!(adapter.capabilities().call_json_rpc);

    let infos = adapter.collect_network_infos().expect("collect");
    assert_eq!(infos.len(), 1);
    let inst = infos.get("default").expect("default instance");
    assert_eq!(inst["running"], true);
    assert_eq!(inst["dev_name"], "tun0");
    assert_eq!(inst["my_node_info"]["hostname"], "node-a");
    assert_eq!(inst["my_node_info"]["version"], "2.7.0");
}

#[test]
fn parse_config_ok() {
    let path = ensure_mock_built();
    let adapter = eui_et_ffi::FfiAdapter::load(&path).expect("load mock ffi");
    adapter
        .parse_config("instance_name = \"x\"")
        .expect("parse_config ok");
}

#[test]
fn missing_symbol_fails_load() {
    // 加载一个不含 FFI 符号的库应报 FfiSymbolMissing。
    let path = if cfg!(windows) {
        std::env::current_exe().expect("current exe")
    } else if cfg!(target_os = "macos") {
        PathBuf::from("/usr/lib/libSystem.B.dylib")
    } else {
        let mut found = None;
        for candidate in [
            "/lib/x86_64-linux-gnu/libc.so.6",
            "/lib/aarch64-linux-gnu/libc.so.6",
            "/lib64/libc.so.6",
            "/usr/lib/libc.so.6",
            "/lib/libc.so.6",
        ] {
            let p = PathBuf::from(candidate);
            if p.exists() {
                found = Some(p);
                break;
            }
        }
        found.expect("system libc shared library for missing-symbol test")
    };
    let r = eui_et_ffi::FfiAdapter::load(&path);
    assert!(
        matches!(r, Err(eui_domain::CoreError::FfiSymbolMissing(_))),
        "unexpected result: {:?}",
        r.err()
    );
}

#[test]
fn implements_et_adapter_and_tun() {
    use eui_et::adapter::EtAdapter;
    use eui_et::models::LogLevel;
    use eui_et::CoreBackend;

    let path = ensure_mock_built();
    let adapter = eui_et_ffi::FfiAdapter::load(&path).expect("load mock ffi");

    assert_eq!(adapter.backend(), CoreBackend::Ffi);
    assert!(adapter.tun().is_some());
    assert!(adapter.system_service().is_none());
    assert_eq!(
        adapter.get_version().unwrap(),
        eui_et_ffi::builtin_version()
    );
    adapter.change_log_level(LogLevel::Debug).unwrap();

    // TUN 批量绑定/解绑（mock set_tun_fd 恒 0，空实例集下无操作）。
    let tun = adapter.tun().unwrap();
    tun.set_tun_fd_all(3).unwrap();
    tun.detach_tun_fd_all().unwrap();
}
