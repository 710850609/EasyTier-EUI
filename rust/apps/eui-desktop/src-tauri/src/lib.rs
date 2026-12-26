//! `eui-desktop` 桌面壳（Tauri 2）。
//!
//! 职责（对齐 `docs/plans/rust/05-gui-desktop.md` §3）：
//! - 托盘菜单：显示窗口 / 停止组网并退出 / 开机自启动 / 退出 UI；
//! - 打开窗口时启动本地 HTTP（`eui serve`，127.0.0.1 随机端口），读取 stdout 端口并加载该地址；
//! - 关闭窗口隐藏到托盘（不等于退出核心），显式退出时回收 `eui serve` 子进程；
//! - 注入 `window.pywebview.api.window_open(url)` 兼容桥（前端 `download.js` 依赖）。

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use eui::serve::{RunningServer, ServeOptions};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent, WindowEvent, Wry};

#[cfg(windows)]
const AUTOSTART_NAME: &str = "EasyTier-EUI";
const WINDOW_OPEN_SHIM: &str = r#"
(function () {
  try {
    var pywebview = window.pywebview || {};
    var api = pywebview.api || {};
    if (!api.window_open) {
      api.window_open = function (url) {
        return window.__TAURI_INTERNALS__.invoke('window_open', { url: String(url) });
      };
    }
    pywebview.api = api;
    window.pywebview = pywebview;
  } catch (_) {}
})();
"#;

/// 本地进程内 HTTP 服务与可选 core-host 子进程状态。
struct ServerState {
    server: Mutex<Option<RunningServer>>,
    core_host: Mutex<Option<Child>>,
    addr: Mutex<Option<String>>,
    exiting: Arc<AtomicBool>,
}

impl ServerState {
    fn new(server: Option<RunningServer>, core_host: Option<Child>, addr: Option<String>) -> Self {
        Self {
            server: Mutex::new(server),
            core_host: Mutex::new(core_host),
            addr: Mutex::new(addr),
            exiting: Arc::new(AtomicBool::new(false)),
        }
    }

    fn stop_server(&self) {
        if let Ok(mut guard) = self.server.lock() {
            if let Some(server) = guard.take() {
                server.stop();
            }
        }
    }

    fn kill_core_host(&self) {
        if let Ok(mut guard) = self.core_host.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    fn stop_runtime(&self) {
        self.stop_server();
        self.kill_core_host();
    }

    fn stop_all(&self) {
        let addr = self.addr.lock().ok().and_then(|guard| guard.clone());
        if let Some(addr) = addr {
            let _ = http_post(&addr, "/api/services/stop_all");
        }
    }
}

struct AutostartItem {
    item: CheckMenuItem<Wry>,
}

fn launch_url_for_addr(addr: &str) -> String {
    format!("http://{addr}{}", eui::serve::DEFAULT_BASE_URI)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DesktopOs {
    Windows,
    Macos,
    Linux,
}

fn current_desktop_os() -> DesktopOs {
    if cfg!(target_os = "windows") {
        DesktopOs::Windows
    } else if cfg!(target_os = "macos") {
        DesktopOs::Macos
    } else {
        DesktopOs::Linux
    }
}

fn nonempty_env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// 纯函数：桌面 base 目录解析（不依赖 CWD）。
/// 优先级：`EUI_HOME` > `EUI_BASE_DIR` > macOS Application Support > 可执行文件所在目录。
fn resolve_base_dir_parts(
    env_home: Option<PathBuf>,
    env_base_dir: Option<PathBuf>,
    os: DesktopOs,
    exe_dir: Option<PathBuf>,
    home_dir: Option<PathBuf>,
) -> PathBuf {
    if let Some(path) = env_home {
        return path;
    }
    if let Some(path) = env_base_dir {
        return path;
    }
    if os == DesktopOs::Macos {
        if let Some(home) = home_dir {
            return home
                .join("Library")
                .join("Application Support")
                .join("EasyTier-EUI");
        }
    }
    if let Some(dir) = exe_dir {
        return dir;
    }
    PathBuf::from(".")
}

fn resolve_desktop_base_dir() -> PathBuf {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    resolve_base_dir_parts(
        nonempty_env_path("EUI_HOME"),
        nonempty_env_path("EUI_BASE_DIR"),
        current_desktop_os(),
        exe_dir,
        nonempty_env_path("HOME"),
    )
}

/// 以当前桌面可执行文件启动隐藏 `--core-host` 子进程（同文件，进程隔离）。
fn spawn_core_host(base: &Path) -> Result<Child, String> {
    let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
    let mut cmd = Command::new(&exe);
    cmd.arg("--core-host")
        .env("EUI_BASE_DIR", base)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.spawn()
        .map_err(|e| format!("spawn {} --core-host: {e}", exe.display()))
}

/// `setting.json.et_mode == "ffi"` 时启动 core-host 并等待端点就绪；失败返回 None 由 compose_auto 回退 Process。
fn ensure_core_host(layout: &eui::Layout, base: &Path) -> Option<Child> {
    if !eui::core_host::wants_core_host(layout) {
        return None;
    }
    let mut child = match spawn_core_host(base) {
        Ok(child) => child,
        Err(e) => {
            eprintln!("[eui-desktop] {e}; fallback to Process backend");
            return None;
        }
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if eui::core_host::endpoint_available_for(layout) {
            return Some(child);
        }
        if let Ok(Some(status)) = child.try_wait() {
            eprintln!("[eui-desktop] --core-host exited early ({status}); fallback to Process backend");
            return None;
        }
        if Instant::now() >= deadline {
            eprintln!("[eui-desktop] --core-host endpoint not ready; fallback to Process backend");
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// 进程内启动 `eui` HTTP 服务（127.0.0.1 随机端口，纯 HTTP，不抢 headless 单实例锁）。
fn start_local_server(layout: eui::Layout) -> Result<(RunningServer, String, String), String> {
    let server = eui::serve::start_http_server(
        layout,
        ServeOptions {
            host: "127.0.0.1".to_string(),
            port: 0,
            base_uri: eui::serve::DEFAULT_BASE_URI.to_string(),
            https: false,
            acquire_lock: false,
            recover_tasks: true,
            init_logging: true,
        },
    )?;
    let addr = server.addr.to_string();
    let url = launch_url_for_addr(&addr);
    Ok((server, url, addr))
}

fn run_core_host_mode() -> ! {
    let base = resolve_desktop_base_dir();
    let layout = eui::layout::layout_for_base(base);
    let code = match eui::core_host::run_core_host(&layout) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("[eui-desktop] core-host: {e}");
            1
        }
    };
    std::process::exit(code);
}

fn http_post(addr: &str, path: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(addr)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
    let body = "{}";
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()?;
    let mut resp = Vec::new();
    let _ = stream.read_to_end(&mut resp);
    Ok(String::from_utf8_lossy(&resp).into_owned())
}

fn is_safe_external_url(url: &str) -> bool {
    let u = url.trim();
    (u.starts_with("http://") || u.starts_with("https://"))
        && !u.chars().any(|c| c.is_control() || c == '"')
}

/// JS 桥：`window.pywebview.api.window_open(url)` 兼容垫片 → 打开系统浏览器。
#[tauri::command]
fn window_open(url: String) {
    let url = url.trim();
    if !is_safe_external_url(url) {
        return;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", "start", "", url])
            .creation_flags(0x0800_0000);
        let _ = cmd.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

fn show_main_window(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

// ── 开机自启动（Windows 注册表 / macOS LaunchAgent / Linux .desktop）──────────

fn current_exe_path() -> String {
    std::env::current_exe()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(windows)]
fn is_autostart_enabled() -> bool {
    Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            AUTOSTART_NAME,
        ])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

#[cfg(windows)]
fn set_autostart(enabled: bool) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new("reg");
    if enabled {
        let value = format!("\"{}\"", current_exe_path());
        cmd.args([
            "add",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            AUTOSTART_NAME,
            "/t",
            "REG_SZ",
            "/d",
            &value,
            "/f",
        ]);
    } else {
        cmd.args([
            "delete",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
            "/v",
            AUTOSTART_NAME,
            "/f",
        ]);
    }
    cmd.creation_flags(0x0800_0000);
    let status = cmd.status()?;
    if status.success() || !enabled {
        Ok(())
    } else {
        Err(std::io::Error::other("autostart registry command failed"))
    }
}

#[cfg(target_os = "macos")]
fn autostart_plist_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join("Library")
        .join("LaunchAgents")
        .join("com.easytier.eui.desktop.plist")
}

#[cfg(target_os = "macos")]
fn is_autostart_enabled() -> bool {
    autostart_plist_path().exists()
}

#[cfg(target_os = "macos")]
fn set_autostart(enabled: bool) -> std::io::Result<()> {
    let path = autostart_plist_path();
    if enabled {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let exe = current_exe_path();
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>Label</key><string>com.easytier.eui.desktop</string>
  <key>ProgramArguments</key><array><string>{exe}</string></array>
  <key>RunAtLoad</key><true/>
</dict></plist>
"#
        );
        std::fs::write(path, plist)
    } else if path.exists() {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn autostart_desktop_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    home.join(".config")
        .join("autostart")
        .join("easytier-eui.desktop")
}

#[cfg(all(unix, not(target_os = "macos")))]
fn is_autostart_enabled() -> bool {
    autostart_desktop_path().exists()
}

#[cfg(all(unix, not(target_os = "macos")))]
fn set_autostart(enabled: bool) -> std::io::Result<()> {
    let path = autostart_desktop_path();
    if enabled {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let exe = current_exe_path();
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=EasyTier-EUI\nExec=\"{exe}\"\nX-GNOME-Autostart-enabled=true\n"
        );
        std::fs::write(path, content)
    } else if path.exists() {
        std::fs::remove_file(path)
    } else {
        Ok(())
    }
}

fn setup_tray(app: &tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示窗口", true, None::<&str>)?;
    let stop_exit = MenuItem::with_id(app, "stop_exit", "停止组网并退出", true, None::<&str>)?;
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "开机自启动",
        true,
        is_autostart_enabled(),
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", "退出 UI", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &stop_exit, &autostart, &quit])?;
    app.manage(AutostartItem {
        item: autostart.clone(),
    });

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "stop_exit" => {
                if let Some(state) = app.try_state::<ServerState>() {
                    state.stop_all();
                    state.exiting.store(true, Ordering::SeqCst);
                    state.stop_runtime();
                }
                app.exit(0);
            }
            "autostart" => {
                if let Some(state) = app.try_state::<AutostartItem>() {
                    let next = !state.item.is_checked().unwrap_or(false);
                    let _ = state.item.set_checked(next);
                    let _ = set_autostart(next);
                }
            }
            "quit" => {
                if let Some(state) = app.try_state::<ServerState>() {
                    state.exiting.store(true, Ordering::SeqCst);
                    state.stop_runtime();
                }
                app.exit(0);
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    #[cfg(target_os = "macos")]
    {
        // macOS 菜单栏必须使用 template image（单色 + alpha），系统会自动适配深浅色。
        let tray_icon = tauri::image::Image::from_bytes(include_bytes!("../icons/tray_icon.png"))?;
        builder = builder.icon_templated(tray_icon);
    }
    builder = builder.tooltip("EasyTier-EUI");
    builder.build(app)?;
    Ok(())
}

/// 入口：隐藏 `--core-host` 子命令 / 单实例 + 进程内 HTTP + WebView 窗口 + 托盘。
pub fn run() {
    if std::env::args().skip(1).any(|a| a == "--core-host") {
        run_core_host_mode();
    }
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .invoke_handler(tauri::generate_handler![window_open])
        .setup(|app| {
            let base = resolve_desktop_base_dir();
            let layout = eui::layout::layout_for_base(base.clone());
            let core_host = ensure_core_host(&layout, &base);
            let (server, url, addr) = match start_local_server(layout) {
                Ok((server, url, addr)) => (Some(server), url, Some(addr)),
                Err(e) => {
                    eprintln!(
                        "[eui-desktop] in-process server failed: {e}; fallback to http://127.0.0.1:5666/"
                    );
                    (
                        None,
                        launch_url_for_addr("127.0.0.1:5666"),
                        Some("127.0.0.1:5666".to_string()),
                    )
                }
            };
            app.manage(ServerState::new(server, core_host, addr));

            let parsed: tauri::Url = url
                .parse()
                .map_err(|e| format!("invalid serve url {url}: {e}"))?;
            let window =
                tauri::WebviewWindowBuilder::new(app, "main", tauri::WebviewUrl::External(parsed))
                    .title("EasyTier-EUI")
                    .inner_size(1200.0, 800.0)
                    .initialization_script(WINDOW_OPEN_SHIM)
                    .build()?;

            let exiting = app
                .try_state::<ServerState>()
                .map(|s| Arc::clone(&s.exiting))
                .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
            let win_for_close = window.clone();
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event {
                    if !exiting.load(Ordering::SeqCst) {
                        api.prevent_close();
                        let _ = win_for_close.hide();
                    }
                }
            });

            setup_tray(app)?;
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<ServerState>() {
                state.stop_runtime();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_launch_url() {
        assert_eq!(
            launch_url_for_addr("127.0.0.1:45678"),
            "http://127.0.0.1:45678/cgi/ThirdParty/EasyTier-EUI/index.cgi"
        );
    }

    #[test]
    fn resolves_portable_base_dir_without_cwd() {
        let exe_dir = PathBuf::from("/opt/easy/eui");
        let home = PathBuf::from("/home/tester");

        // 显式环境变量优先，且 EUI_HOME > EUI_BASE_DIR。
        assert_eq!(
            resolve_base_dir_parts(
                Some(PathBuf::from("/srv/eui-home")),
                Some(PathBuf::from("/srv/eui-base")),
                DesktopOs::Windows,
                Some(exe_dir.clone()),
                Some(home.clone()),
            ),
            PathBuf::from("/srv/eui-home")
        );
        assert_eq!(
            resolve_base_dir_parts(
                None,
                Some(PathBuf::from("/srv/eui-base")),
                DesktopOs::Windows,
                Some(exe_dir.clone()),
                Some(home.clone()),
            ),
            PathBuf::from("/srv/eui-base")
        );
        // Windows / Linux 便携模式：可执行文件所在目录。
        assert_eq!(
            resolve_base_dir_parts(
                None,
                None,
                DesktopOs::Windows,
                Some(exe_dir.clone()),
                Some(home.clone()),
            ),
            exe_dir
        );
        assert_eq!(
            resolve_base_dir_parts(
                None,
                None,
                DesktopOs::Linux,
                Some(PathBuf::from("/usr/local/bin")),
                Some(home.clone()),
            ),
            PathBuf::from("/usr/local/bin")
        );
        // macOS：应用数据目录。
        assert_eq!(
            resolve_base_dir_parts(
                None,
                None,
                DesktopOs::Macos,
                Some(PathBuf::from("/Applications/EasyTier-EUI.app/Contents/MacOS")),
                Some(home.clone()),
            ),
            home.join("Library")
                .join("Application Support")
                .join("EasyTier-EUI")
        );
    }

    #[test]
    fn validates_external_urls() {
        assert!(is_safe_external_url("https://example.com/file.zip"));
        assert!(is_safe_external_url("http://127.0.0.1:5666/a"));
        assert!(!is_safe_external_url("file:///etc/passwd"));
        assert!(!is_safe_external_url("https://example.com/\" & calc"));
        assert!(!is_safe_external_url("https://example.com/\ncalc"));
        assert!(!is_safe_external_url("javascript:alert(1)"));
    }
}
