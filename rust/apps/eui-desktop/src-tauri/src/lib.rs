//! `eui-desktop` 桌面壳（Tauri 2）。
//!
//! 职责（对齐 `docs/plans/rust/05-gui-desktop.md` §3）：
//! - 托盘菜单：显示窗口 / 停止组网并退出 / 开机自启动 / 退出 UI；
//! - 启动时直接链接 `eui` 库，在进程内启动 `127.0.0.1:5666` HTTP 服务（可用 `EUI_DESKTOP_HTTP_PORT` /
//!   `EUI_DESKTOP_HTTP_HOST` 覆盖；固定端口被占用时回退随机端口），窗口加载该地址；不再派生 `eui serve` 子进程、不解析 stdout；
//! - 关闭窗口隐藏到托盘（不等于退出核心），显式退出时回收 `eui serve` 子进程；
//! - 隐藏 30 秒后导航 `about:blank` 释放页面内存，5 分钟后销毁 WebView，托盘显示时按需重建；
//! - 注入 `window.pywebview.api.window_open(url)` 兼容桥（前端 `download.js` 依赖）。

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use eui::serve::{RunningServer, ServeOptions};
use tauri::menu::{CheckMenuItem, Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Manager, RunEvent, WindowEvent, Wry};

#[cfg(windows)]
const AUTOSTART_NAME: &str = "EasyTier-EUI";
const WINDOW_LABEL: &str = "main";
const IDLE_NAVIGATE_AFTER: Duration = Duration::from_secs(30);
const IDLE_DESTROY_AFTER: Duration = Duration::from_secs(5 * 60);
// 页面首帧主题/背景预初始化（与 frontend/src/config/theme.js 的 eui-theme 存储格式保持一致），
// 在文档解析前生效，避免桌面端冷启动或恢复页面时先闪白/浅色背景。
const THEME_BOOTSTRAP_SCRIPT: &str = r#"
(function () {
  var LIGHT_BG = '#f4f5f8';
  var LIGHT_BG_RGB = '244, 245, 248';
  var DARK_BG = '#0e1017';
  var DARK_BG_RGB = '14, 16, 23';

  function prefersDark() {
    try {
      var raw = window.localStorage.getItem('eui-theme');
      if (raw) {
        var saved = JSON.parse(raw);
        if (saved && saved.mode === 'dark') return true;
        if (saved && saved.mode === 'light') return false;
      }
    } catch (_) {}
    try {
      return !!(window.matchMedia && window.matchMedia('(prefers-color-scheme: dark)').matches);
    } catch (_) {}
    return false;
  }

  var dark = prefersDark();
  function apply() {
    var root = document.documentElement;
    if (!root) return false;
    root.classList.toggle('dark', dark);
    try { root.style.colorScheme = dark ? 'dark' : 'light'; } catch (_) {}
    root.style.backgroundColor = dark ? DARK_BG : LIGHT_BG;
    root.style.setProperty('--color-body', dark ? DARK_BG : LIGHT_BG);
    root.style.setProperty('--color-body-rgb', dark ? DARK_BG_RGB : LIGHT_BG_RGB);
    return true;
  }

  apply();
  if (!apply()) {
    try {
      var observer = new MutationObserver(function () {
        if (apply()) observer.disconnect();
      });
      observer.observe(document, { childList: true, subtree: true });
      setTimeout(function () {
        apply();
        observer.disconnect();
      }, 1000);
    } catch (_) {}
  }
  document.addEventListener('DOMContentLoaded', apply, { once: true });
})();
"#;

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
            if let Err(e) = http_post(&addr, "/api/services/stop_all") {
                tracing::warn!("停止组网失败: {e}");
            }
        }
    }
}

struct AutostartItem {
    item: CheckMenuItem<Wry>,
}

#[derive(Default)]
struct IdleState {
    hidden_since: Option<Instant>,
    generation: u64,
    idle_page: bool,
}

/// 窗口隐藏后的分级释放状态机：
/// 30 秒未重新显示 → 导航到 about:blank；5 分钟仍未显示 → 销毁 WebView。
struct WindowState {
    launch_url: String,
    idle: Arc<(Mutex<IdleState>, Condvar)>,
    browser_fallback: AtomicBool,
}

impl WindowState {
    fn new(launch_url: String, app: &tauri::AppHandle) -> Self {
        let idle = Arc::new((Mutex::new(IdleState::default()), Condvar::new()));
        let idle_thread = Arc::clone(&idle);
        let app_thread = app.clone();
        if let Err(err) = std::thread::Builder::new()
            .name("eui-idle-reaper".to_string())
            .spawn(move || idle_reaper_loop(app_thread, idle_thread))
        {
            tracing::warn!("[eui-desktop] 启动空闲回收线程失败: {err}");
        }
        Self {
            launch_url,
            idle,
            browser_fallback: AtomicBool::new(false),
        }
    }

    fn set_browser_fallback(&self) {
        self.browser_fallback.store(true, Ordering::SeqCst);
    }

    fn browser_fallback_enabled(&self) -> bool {
        self.browser_fallback.load(Ordering::SeqCst)
    }

    fn mark_hidden(&self) {
        let (lock, cv) = &*self.idle;
        if let Ok(mut state) = lock.lock() {
            state.generation = state.generation.wrapping_add(1);
            state.hidden_since = Some(Instant::now());
            cv.notify_all();
        }
    }

    /// 取消隐藏计时，并返回当前是否处于空闲页（供显示时决定是否导航恢复）。
    fn mark_shown(&self) -> bool {
        let (lock, cv) = &*self.idle;
        match lock.lock() {
            Ok(mut state) => {
                state.generation = state.generation.wrapping_add(1);
                state.hidden_since = None;
                let idle_page = state.idle_page;
                cv.notify_all();
                idle_page
            }
            Err(_) => false,
        }
    }

    fn cancel(&self) {
        let (lock, cv) = &*self.idle;
        if let Ok(mut state) = lock.lock() {
            state.generation = state.generation.wrapping_add(1);
            state.hidden_since = None;
            cv.notify_all();
        }
    }

    fn set_idle_page(&self, generation: u64, idle_page: bool) {
        let (lock, _) = &*self.idle;
        if let Ok(mut state) = lock.lock() {
            if state.generation == generation {
                state.idle_page = idle_page;
            }
        }
    }

    fn clear_idle_page(&self) {
        let (lock, _) = &*self.idle;
        if let Ok(mut state) = lock.lock() {
            state.idle_page = false;
        }
    }

    fn finish_hidden(&self, generation: u64) {
        let (lock, cv) = &*self.idle;
        if let Ok(mut state) = lock.lock() {
            if state.generation == generation {
                state.generation = state.generation.wrapping_add(1);
                state.hidden_since = None;
                state.idle_page = false;
                cv.notify_all();
            }
        }
    }
}

fn is_exiting(app: &tauri::AppHandle) -> bool {
    app.try_state::<ServerState>()
        .map(|state| state.exiting.load(Ordering::SeqCst))
        .unwrap_or(false)
}

fn is_hidden_generation(app: &tauri::AppHandle, generation: u64) -> bool {
    if is_exiting(app) {
        return false;
    }
    let Some(state) = app.try_state::<WindowState>() else {
        return false;
    };
    let (lock, _) = &*state.idle;
    let hidden = match lock.lock() {
        Ok(guard) => guard.generation == generation && guard.hidden_since.is_some(),
        Err(_) => false,
    };
    hidden
}

fn wait_hidden_deadline(
    lock: &Mutex<IdleState>,
    cv: &Condvar,
    app: &tauri::AppHandle,
    generation: u64,
    deadline: Instant,
) -> bool {
    let mut state = match lock.lock() {
        Ok(guard) => guard,
        Err(_) => return false,
    };
    loop {
        if is_exiting(app) || state.generation != generation || state.hidden_since.is_none() {
            return false;
        }
        let now = Instant::now();
        if now >= deadline {
            return true;
        }
        let wait = deadline.saturating_duration_since(now);
        let (guard, result) = match cv.wait_timeout(state, wait) {
            Ok(value) => value,
            Err(_) => return false,
        };
        state = guard;
        if result.timed_out() {
            return !is_exiting(app)
                && state.generation == generation
                && state.hidden_since.is_some();
        }
    }
}

fn blank_url() -> tauri::Url {
    "about:blank".parse().expect("about:blank is a valid URL")
}

fn is_idle_page_url(url: &tauri::Url) -> bool {
    url.scheme() == "about"
}

fn idle_reaper_loop(app: tauri::AppHandle, idle: Arc<(Mutex<IdleState>, Condvar)>) {
    let (lock, cv) = &*idle;
    loop {
        let (hidden_since, generation) = {
            let mut state = match lock.lock() {
                Ok(guard) => guard,
                Err(_) => return,
            };
            loop {
                if is_exiting(&app) {
                    return;
                }
                if let Some(since) = state.hidden_since {
                    break (since, state.generation);
                }
                state = match cv.wait(state) {
                    Ok(guard) => guard,
                    Err(_) => return,
                };
            }
        };

        if !wait_hidden_deadline(
            lock,
            cv,
            &app,
            generation,
            hidden_since + IDLE_NAVIGATE_AFTER,
        ) {
            continue;
        }
        let app_for_navigate = app.clone();
        let navigate_scheduled = app.run_on_main_thread(move || {
            if !is_hidden_generation(&app_for_navigate, generation) {
                return;
            }
            let Some(window) = app_for_navigate.get_webview_window(WINDOW_LABEL) else {
                return;
            };
            if window.is_visible().unwrap_or(false) {
                return;
            }
            if let Some(state) = app_for_navigate.try_state::<WindowState>() {
                state.set_idle_page(generation, true);
            }
            if let Err(err) = window.navigate(blank_url()) {
                tracing::warn!("[eui-desktop] 导航空闲页失败: {err}");
                if let Some(state) = app_for_navigate.try_state::<WindowState>() {
                    state.set_idle_page(generation, false);
                }
            }
        });
        if let Err(err) = navigate_scheduled {
            tracing::warn!("[eui-desktop] 调度空闲页导航失败: {err}");
        }

        if !wait_hidden_deadline(
            lock,
            cv,
            &app,
            generation,
            hidden_since + IDLE_DESTROY_AFTER,
        ) {
            continue;
        }
        let app_for_destroy = app.clone();
        let destroy_scheduled = app.run_on_main_thread(move || {
            if !is_hidden_generation(&app_for_destroy, generation) {
                return;
            }
            let destroy_result = match app_for_destroy.get_webview_window(WINDOW_LABEL) {
                Some(window) if !window.is_visible().unwrap_or(false) => window.destroy(),
                Some(_) => Ok(()),
                None => Ok(()),
            };
            if let Err(err) = destroy_result {
                tracing::warn!("[eui-desktop] 销毁隐藏 WebView 失败: {err}");
            }
            if let Some(state) = app_for_destroy.try_state::<WindowState>() {
                state.finish_hidden(generation);
            }
        });
        if let Err(err) = destroy_scheduled {
            tracing::warn!("[eui-desktop] 调度空闲 WebView 销毁失败: {err}");
            if let Some(state) = app.try_state::<WindowState>() {
                state.finish_hidden(generation);
            }
        }
    }
}

fn launch_url_for_addr(addr: &str) -> String {
    format!("http://{addr}{}/", eui::serve::DEFAULT_BASE_URI)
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
            tracing::warn!("[eui-desktop] {e}; fallback to Process backend");
            return None;
        }
    };
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if eui::core_host::endpoint_available_for(layout) {
            return Some(child);
        }
        if let Ok(Some(status)) = child.try_wait() {
            tracing::warn!(
                "[eui-desktop] --core-host exited early ({status}); fallback to Process backend"
            );
            return None;
        }
        if Instant::now() >= deadline {
            tracing::warn!(
                "[eui-desktop] --core-host endpoint not ready; fallback to Process backend"
            );
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

struct LocalServerStart {
    server: RunningServer,
    launch_url: String,
    addr: String,
    access_urls: Vec<String>,
}

fn desktop_http_host() -> String {
    std::env::var("EUI_DESKTOP_HTTP_HOST")
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "127.0.0.1".to_string())
}

const DESKTOP_DEFAULT_HTTP_PORT: u16 = 5666;

fn parse_desktop_http_port(value: Option<&str>) -> Result<u16, String> {
    let Some(trimmed) = value.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(DESKTOP_DEFAULT_HTTP_PORT);
    };
    trimmed
        .parse::<u16>()
        .map_err(|_| format!("无效的 EUI_DESKTOP_HTTP_PORT={trimmed}"))
}

fn desktop_http_port() -> u16 {
    match std::env::var("EUI_DESKTOP_HTTP_PORT") {
        Ok(value) => match parse_desktop_http_port(Some(&value)) {
            Ok(port) => port,
            Err(err) => {
                tracing::warn!("[eui-desktop] {err}；使用默认端口 {DESKTOP_DEFAULT_HTTP_PORT}");
                DESKTOP_DEFAULT_HTTP_PORT
            }
        },
        Err(_) => DESKTOP_DEFAULT_HTTP_PORT,
    }
}

/// 进程内启动 `eui` HTTP 服务（默认 127.0.0.1:5666；固定端口冲突时回退随机端口）。
fn start_local_server(layout: eui::Layout) -> Result<LocalServerStart, String> {
    // 桌面 WebView 进程内服务固定纯 HTTP：`sys_info` 上报 HTTPS 不可用，
    // `settings.restart_web` 仍可同端口重建 HTTP 监听（应用日志等配置）。
    eui::serve::set_https_runtime_supported(false);
    let host = desktop_http_host();
    let port = desktop_http_port();
    let base_uri = eui::serve::DEFAULT_BASE_URI.to_string();
    let server = eui::serve::start_http_server(
        layout,
        ServeOptions {
            host,
            port,
            base_uri: base_uri.clone(),
            https: false,
            acquire_lock: false,
            recover_tasks: true,
            // setup 中已调用 init_logging_for_layout，避免重复初始化日志。
            init_logging: false,
            fallback_to_random_port: true,
        },
    )?;
    let bind_addr = server.addr;
    let local_addr = if bind_addr.ip().is_unspecified() {
        if bind_addr.is_ipv6() {
            std::net::SocketAddr::new(
                std::net::IpAddr::V6(std::net::Ipv6Addr::LOCALHOST),
                bind_addr.port(),
            )
        } else {
            std::net::SocketAddr::new(
                std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
                bind_addr.port(),
            )
        }
    } else {
        bind_addr
    };
    let addr = local_addr.to_string();
    let launch_url = launch_url_for_addr(&addr);
    let access_urls = eui::access::access_urls(bind_addr, &base_uri, false);
    Ok(LocalServerStart {
        server,
        launch_url,
        addr,
        access_urls,
    })
}

fn run_core_host_mode() -> ! {
    let base = resolve_desktop_base_dir();
    let layout = eui::layout::layout_for_base(base);
    let code = match eui::core_host::run_core_host(&layout) {
        Ok(()) => 0,
        Err(e) => {
            tracing::error!("[eui-desktop] core-host: {e}");
            1
        }
    };
    std::process::exit(code);
}

fn http_post(addr: &str, path: &str) -> std::io::Result<String> {
    let mut stream = TcpStream::connect(addr)?;
    // stop_all 需停止所有组网实例与全部 STUN 进程，可能耗时较长；避免 2 秒超时导致提前退出。
    let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
    let body = "{}";
    write!(
        stream,
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    stream.flush()?;
    let mut resp = Vec::new();
    stream.read_to_end(&mut resp)?;
    Ok(String::from_utf8_lossy(&resp).into_owned())
}

fn is_safe_external_url(url: &str) -> bool {
    let u = url.trim();
    (u.starts_with("http://") || u.starts_with("https://"))
        && !u.chars().any(|c| c.is_control() || c == '"')
}

fn parse_env_flag(value: Option<&str>) -> bool {
    value
        .map(|v| {
            matches!(
                v.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

fn force_browser_fallback() -> bool {
    std::env::var("EUI_DESKTOP_BROWSER_FALLBACK")
        .ok()
        .map(|value| parse_env_flag(Some(value.as_str())))
        .unwrap_or(false)
}

#[cfg(target_os = "windows")]
fn webview_runtime_available() -> Result<(), String> {
    match tauri::webview_version() {
        Ok(version) => {
            tracing::info!("[eui-desktop] WebView2 Runtime 版本: {version}");
            Ok(())
        }
        Err(err) => Err(format!("WebView2 Runtime 不可用: {err}")),
    }
}

#[cfg(not(target_os = "windows"))]
fn webview_runtime_available() -> Result<(), String> {
    Ok(())
}

#[cfg(target_os = "windows")]
fn open_system_browser_command(url: &str) -> bool {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new("cmd");
    cmd.args(["/C", "start", "", url])
        .creation_flags(0x0800_0000);
    match cmd.spawn() {
        Ok(_) => true,
        Err(err) => {
            tracing::warn!("[eui-desktop] 打开系统浏览器失败: {err}");
            false
        }
    }
}

#[cfg(target_os = "macos")]
fn open_system_browser_command(url: &str) -> bool {
    match Command::new("open").arg(url).spawn() {
        Ok(_) => true,
        Err(err) => {
            tracing::warn!("[eui-desktop] 打开系统浏览器失败: {err}");
            false
        }
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn open_system_browser_command(url: &str) -> bool {
    match Command::new("xdg-open").arg(url).spawn() {
        Ok(_) => true,
        Err(err) => {
            tracing::warn!("[eui-desktop] 打开系统浏览器失败: {err}");
            false
        }
    }
}

#[cfg(not(any(unix, windows)))]
fn open_system_browser_command(_url: &str) -> bool {
    false
}

/// 使用系统默认浏览器打开 http/https 地址（桌面窗口回退模式与 JS 桥共用）。
fn open_system_browser(url: &str) -> bool {
    let url = url.trim();
    if !is_safe_external_url(url) {
        return false;
    }
    tracing::info!("[eui-desktop] 打开系统浏览器: {url}");
    open_system_browser_command(url)
}

/// JS 桥：`window.pywebview.api.window_open(url)` 兼容垫片 → 打开系统浏览器。
#[tauri::command]
fn window_open(url: String) {
    let url = url.trim();
    if !is_safe_external_url(url) {
        return;
    }
    tracing::info!("JS_API 浏览器打开地址: {url}");
    let _ = open_system_browser(url);
}

#[cfg(windows)]
fn system_prefers_dark_theme() -> bool {
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new("reg");
    cmd.args([
        "query",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
        "/v",
        "AppsUseLightTheme",
    ]);
    cmd.creation_flags(0x0800_0000);
    match cmd.output() {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.contains("AppsUseLightTheme") {
                    if let Some(value) = line.split_whitespace().last() {
                        return value.eq_ignore_ascii_case("0x0");
                    }
                }
            }
            false
        }
        _ => false,
    }
}

#[cfg(target_os = "macos")]
fn system_prefers_dark_theme() -> bool {
    match Command::new("defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
    {
        Ok(out) if out.status.success() => {
            String::from_utf8_lossy(&out.stdout)
                .trim()
                .eq_ignore_ascii_case("dark")
        }
        _ => false,
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
fn system_prefers_dark_theme() -> bool {
    std::env::var("GTK_THEME")
        .map(|value| value.to_ascii_lowercase().contains("dark"))
        .unwrap_or(false)
}

/// 原生窗口和 WebView 的默认底色，与前端 --color-body 保持一致，避免首帧闪白。
fn page_background_color() -> tauri::window::Color {
    if system_prefers_dark_theme() {
        tauri::window::Color(14, 16, 23, 255)
    } else {
        tauri::window::Color(244, 245, 248, 255)
    }
}

fn create_main_window(
    app: &tauri::AppHandle,
    launch_url: &str,
) -> Result<tauri::WebviewWindow, String> {
    let parsed: tauri::Url = launch_url
        .parse()
        .map_err(|e| format!("invalid serve url {launch_url}: {e}"))?;
    let window =
        tauri::WebviewWindowBuilder::new(app, WINDOW_LABEL, tauri::WebviewUrl::External(parsed))
            .title("EasyTier-EUI")
            .inner_size(1200.0, 800.0)
            .background_color(page_background_color())
            .initialization_script(THEME_BOOTSTRAP_SCRIPT)
            .initialization_script(WINDOW_OPEN_SHIM)
            .build()
            .map_err(|e| format!("create main window failed: {e}"))?;

    let exiting = app
        .try_state::<ServerState>()
        .map(|state| Arc::clone(&state.exiting))
        .unwrap_or_else(|| Arc::new(AtomicBool::new(false)));
    let app_for_close = app.clone();
    let win_for_close = window.clone();
    window.on_window_event(move |event| {
        if let WindowEvent::CloseRequested { api, .. } = event {
            if !exiting.load(Ordering::SeqCst) {
                api.prevent_close();
                let _ = win_for_close.hide();
                if let Some(state) = app_for_close.try_state::<WindowState>() {
                    state.mark_hidden();
                }
            }
        }
    });
    Ok(window)
}

fn enable_browser_fallback(app: &tauri::AppHandle, reason: &str) {
    tracing::warn!("[eui-desktop] WebView 不可用，切换为系统浏览器 + 托盘模式: {reason}");
    let Some(state) = app.try_state::<WindowState>() else {
        return;
    };
    state.set_browser_fallback();
    if !open_system_browser(&state.launch_url) {
        tracing::error!(
            "[eui-desktop] 无法自动打开浏览器，请手动访问 {}",
            state.launch_url
        );
    }
}

fn show_main_window(app: &tauri::AppHandle) {
    let Some(window_state) = app.try_state::<WindowState>() else {
        return;
    };
    if window_state.browser_fallback_enabled() {
        if !open_system_browser(&window_state.launch_url) {
            tracing::warn!(
                "[eui-desktop] 重新打开系统浏览器失败: {}",
                window_state.launch_url
            );
        }
        return;
    }
    let idle_page = window_state.mark_shown();
    let launch_url = window_state.launch_url.clone();

    if let Some(w) = app.get_webview_window(WINDOW_LABEL) {
        let needs_restore = idle_page || w.url().map(|url| is_idle_page_url(&url)).unwrap_or(false);
        if needs_restore {
            match launch_url.parse::<tauri::Url>() {
                Ok(url) => match w.navigate(url) {
                    Ok(()) => window_state.clear_idle_page(),
                    Err(err) => tracing::warn!("[eui-desktop] 恢复页面失败: {err}"),
                },
                Err(err) => tracing::warn!("[eui-desktop] 启动 URL 无效: {err}"),
            }
        }
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        return;
    }

    match create_main_window(app, &launch_url) {
        Ok(w) => {
            window_state.clear_idle_page();
            let _ = w.show();
            let _ = w.unminimize();
            let _ = w.set_focus();
        }
        Err(err) => enable_browser_fallback(app, &err),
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
    use std::os::windows::process::CommandExt;
    let mut cmd = Command::new("reg");
    cmd.args([
        "query",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run",
        "/v",
        AUTOSTART_NAME,
    ]);
    cmd.creation_flags(0x0800_0000);
    cmd.output().map(|o| o.status.success()).unwrap_or(false)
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
    let show = MenuItem::with_id(app, "show", "打开界面", true, None::<&str>)?;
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
                if let Some(state) = app.try_state::<WindowState>() {
                    state.cancel();
                }
                app.exit(0);
            }
            "autostart" => {
                if let Some(state) = app.try_state::<AutostartItem>() {
                    // Tauri/muda's CheckMenuItem 已在点击时自动翻转选中状态，
                    // 这里直接以当前状态作为目标状态，避免再次取反导致“点了没反应”。
                    let enabled = state.item.is_checked().unwrap_or(false);
                    if let Err(err) = set_autostart(enabled) {
                        tracing::warn!("[eui-desktop] 设置开机自启动失败: {err}");
                        let _ = state.item.set_checked(!enabled);
                    }
                }
            }
            "quit" => {
                if let Some(state) = app.try_state::<ServerState>() {
                    state.exiting.store(true, Ordering::SeqCst);
                    state.stop_runtime();
                }
                if let Some(state) = app.try_state::<WindowState>() {
                    state.cancel();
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

fn args_has_stop(args: &[String]) -> bool {
    args.iter().any(|arg| arg == "stop")
}

/// 入口：隐藏 `--core-host` 子命令 / 单实例 + 进程内 HTTP + WebView 窗口 + 托盘。
pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().skip(1).any(|a| a == "--core-host") {
        run_core_host_mode();
    }
    if args_has_stop(&args) {
        let base = resolve_desktop_base_dir();
        let layout = eui::layout::layout_for_base(base);
        let pid_file = layout.desktop_pid_file();
        if eui::instance::verified_pid(&pid_file).is_none() {
            eui::instance::cleanup_pid_files(&pid_file);
            println!("EasyTier-EUI 桌面端未运行");
            return;
        }
    }
    eui::serve::set_https_runtime_supported(false);
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _cwd| {
            if args_has_stop(&args) {
                tracing::info!("[eui-desktop] 收到 stop 命令，退出桌面 UI");
                if let Some(state) = app.try_state::<ServerState>() {
                    state.exiting.store(true, Ordering::SeqCst);
                    state.stop_runtime();
                }
                if let Some(state) = app.try_state::<WindowState>() {
                    state.cancel();
                }
                app.exit(0);
                return;
            }
            show_main_window(app);
        }))
        .invoke_handler(tauri::generate_handler![window_open])
        .setup(|app| {
            let base = resolve_desktop_base_dir();
            let mut layout = eui::layout::layout_for_base(base.clone());
            // macOS .app 将内置 core 放在 Contents/Resources/core；用户未在
            // Application Support 中安装/切换 core 时回退读取包内版本。
            if let Ok(resource_dir) = app.path().resource_dir() {
                let bundled_core = resource_dir.join("core");
                if bundled_core.is_dir() {
                    layout = layout.with_bundled_core_dir(bundled_core);
                }
            }
            let pid_guard = eui::instance::PidFilesGuard::create(&layout.desktop_pid_file())
                .map_err(|e| {
                    std::io::Error::other(format!("write desktop pid metadata: {e}"))
                })?;
            app.manage(pid_guard);
            eui::serve::init_logging_for_layout(&layout);
            let core_host = ensure_core_host(&layout, &base);
            let startup_layout = layout.clone();
            let (server, url, addr, access_urls) = match start_local_server(layout) {
                Ok(start) => (
                    Some(start.server),
                    start.launch_url,
                    Some(start.addr),
                    start.access_urls,
                ),
                Err(e) => {
                    tracing::error!("[eui-desktop] in-process server failed: {e}");
                    return Err(
                        std::io::Error::other(format!("in-process server failed: {e}")).into(),
                    );
                }
            };
            app.manage(ServerState::new(server, core_host, addr));
            let app_handle = app.handle().clone();
            app.manage(WindowState::new(url.clone(), &app_handle));
            setup_tray(app)?;
            eui::lifecycle_cli::spawn_start_boot_tasks(startup_layout);
            if force_browser_fallback() {
                enable_browser_fallback(&app_handle, "EUI_DESKTOP_BROWSER_FALLBACK 已启用");
            } else {
                let window_result = webview_runtime_available()
                    .and_then(|()| create_main_window(&app_handle, &url).map(|_| ()));
                if let Err(err) = window_result {
                    enable_browser_fallback(&app_handle, &err);
                }
            }
            if !access_urls.is_empty() {
                tracing::info!("[eui-desktop] 本地 HTTP 服务已启动");
                tracing::info!("{}", eui::access::format_access_info(&access_urls));
            }

            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(|app_handle, event| match event {
        RunEvent::ExitRequested { api, .. } => {
            let exiting = app_handle
                .try_state::<ServerState>()
                .map(|state| state.exiting.load(Ordering::SeqCst))
                .unwrap_or(false);
            if !exiting {
                // 隐藏后 5 分钟会销毁 WebView；托盘应用需继续驻留，
                // 不能因为最后一个窗口被销毁而自动退出。
                api.prevent_exit();
            }
        }
        RunEvent::Exit => {
            if let Some(state) = app_handle.try_state::<WindowState>() {
                state.cancel();
            }
            if let Some(state) = app_handle.try_state::<ServerState>() {
                state.stop_runtime();
            }
            if let Some(guard) = app_handle.try_state::<eui::instance::PidFilesGuard>() {
                guard.cleanup();
            }
        }
        _ => {}
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_stop_argument() {
        assert!(args_has_stop(&["eui-desktop".into(), "stop".into()]));
        assert!(args_has_stop(&[
            "eui-desktop".into(),
            "--foo".into(),
            "stop".into()
        ]));
        assert!(!args_has_stop(&["eui-desktop".into()]));
        assert!(!args_has_stop(&[
            "eui-desktop".into(),
            "--core-host".into()
        ]));
    }

    #[test]
    fn detects_idle_page_url() {
        assert!(is_idle_page_url(&blank_url()));
        assert!(!is_idle_page_url(
            &"http://127.0.0.1:45678/cgi/ThirdParty/EasyTier-EUI/index.cgi"
                .parse()
                .unwrap()
        ));
    }

    #[test]
    fn parses_desktop_http_port_with_default_and_invalid_fallback() {
        assert_eq!(parse_desktop_http_port(None), Ok(5666));
        assert_eq!(parse_desktop_http_port(Some("")), Ok(5666));
        assert_eq!(parse_desktop_http_port(Some(" 0 ")), Ok(0));
        assert_eq!(parse_desktop_http_port(Some("7777")), Ok(7777));
        assert!(parse_desktop_http_port(Some("bad")).is_err());
        assert!(parse_desktop_http_port(Some("70000")).is_err());
    }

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
                Some(PathBuf::from(
                    "/Applications/EasyTier-EUI.app/Contents/MacOS"
                )),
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

    #[test]
    fn parses_browser_fallback_env_flag() {
        assert!(parse_env_flag(Some("1")));
        assert!(parse_env_flag(Some("true")));
        assert!(parse_env_flag(Some(" YES ")));
        assert!(parse_env_flag(Some("On")));
        assert!(!parse_env_flag(Some("0")));
        assert!(!parse_env_flag(Some("false")));
        assert!(!parse_env_flag(Some("")));
        assert!(!parse_env_flag(None));
    }
}
