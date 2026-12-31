//! `eui-service::download`：主动下载 + 任务编排（对齐 `github_util.py` + `async_task.py`）。
//!
//! - `eui-config::tasks` 负责状态文件 schema；本模块负责生成 ID、进度更新、后台 worker。
//! - 后台执行：Unix 用 `fork()`（脱离 CGI 进程，关闭 stdio），其余用 detached 线程；
//!   不依赖响应结束后仍存活的进程内线程（CGI 无状态约束）。
//! - 网络下载通过 `ureq` Agent（rustls TLS），支持代理 URL 拼装、JSON API 与分块写盘。

use std::io::{self, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use eui_config::tasks::{
    self, DownloadTaskState, InstallCoreTaskState, TaskState, UpdateTaskState,
};
use eui_config::Layout;
use eui_http::Lang;
use rand::Rng;
use serde_json::{json, Value};

use crate::i18n::message;

const DOWNLOAD_CHUNK: usize = 64 * 1024;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// 离线/测试网络开关：设置 `EUI_OFFLINE_NETWORK=1` 时所有出站 HTTP 立即失败，
/// 不发起真实网络请求。生产默认（未设置）行为不变。
pub fn offline_network_enabled() -> bool {
    static OFFLINE: OnceLock<bool> = OnceLock::new();
    *OFFLINE.get_or_init(|| {
        std::env::var("EUI_OFFLINE_NETWORK")
            .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
            .unwrap_or(false)
    })
}

fn offline_network_error() -> String {
    "offline network disabled by EUI_OFFLINE_NETWORK".to_string()
}

/// 统一的异步任务句柄（内存状态 + 后台执行；落盘由外层包装类型负责完整结构，
/// 避免与包装类型的任务 JSON 共用路径互相覆盖导致读取到不完整状态）。
pub struct AsyncTask {
    lang: Lang,
    state: Mutex<TaskState>,
    worker_pid: Mutex<Option<u32>>,
    error_prefix: String,
}

impl AsyncTask {
    pub fn new(lang: Lang, init: &str, error_prefix: &str) -> Self {
        let state = TaskState {
            task_id: random_id(12),
            total_progress: 100,
            current_progress: 0,
            description: init.to_string(),
            status: tasks::STATUS_RUNNING,
            worker_pid: None,
        };
        Self {
            lang,
            state: Mutex::new(state),
            worker_pid: Mutex::new(None),
            error_prefix: error_prefix.to_string(),
        }
    }

    pub fn task_id(&self) -> String {
        self.state.lock().unwrap().task_id.clone()
    }

    pub fn worker_pid(&self) -> Option<u32> {
        *self.worker_pid.lock().unwrap()
    }

    pub fn update_progress(&self, current: i32, description: Option<&str>) {
        let mut state = self.state.lock().unwrap();
        state.current_progress = current;
        if let Some(desc) = description {
            if !desc.is_empty() {
                state.description = desc.to_string();
            }
        }
    }

    pub fn set_completed(&self, description: Option<&str>) {
        let mut state = self.state.lock().unwrap();
        state.status = tasks::STATUS_SUCCESS;
        state.current_progress = state.total_progress;
        if let Some(desc) = description {
            if !desc.is_empty() {
                state.description = desc.to_string();
            }
        }
    }

    pub fn set_error(&self, error: &str) {
        let mut state = self.state.lock().unwrap();
        state.status = tasks::STATUS_FAILED;
        state.description = format!("{}: {}", self.error_prefix, error);
    }

    /// 启动后台任务（Unix fork / Windows 独立线程）。
    pub fn start<F>(self: Arc<Self>, f: F)
    where
        F: FnOnce(&AsyncTask, Lang) + Send + 'static,
    {
        let lang = self.lang;
        *self.worker_pid.lock().unwrap() = None;
        #[cfg(unix)]
        if !eui_platform::env::is_android() {
            let pid = unsafe { libc::fork() };
            if pid == 0 {
                *self.worker_pid.lock().unwrap() = Some(std::process::id());
                unsafe {
                    // 子进程关闭 CGI 继承的 fd 0..=2 并重定向到 /dev/null。
                    libc::close(0);
                    libc::close(1);
                    libc::close(2);
                    let devnull = libc::open(c"/dev/null".as_ptr().cast(), libc::O_RDWR);
                    if devnull >= 0 {
                        if devnull != 0 {
                            libc::dup2(devnull, 0);
                        }
                        if devnull != 1 {
                            libc::dup2(devnull, 1);
                        }
                        if devnull != 2 {
                            libc::dup2(devnull, 2);
                        }
                        if devnull > 2 {
                            libc::close(devnull);
                        }
                    }
                }
                f(&self, lang);
                unsafe { libc::_exit(0) };
            }
            if pid > 0 {
                *self.worker_pid.lock().unwrap() = Some(pid as u32);
            }
            return;
        }
        *self.worker_pid.lock().unwrap() = Some(std::process::id());
        std::thread::spawn(move || f(&self, lang));
    }
}

/// 生成 12 位十六进制 ID（对齐 `uuid4().hex[:12]`）。
pub fn random_id(len: usize) -> String {
    let mut rng = rand::thread_rng();
    (0..len)
        .map(|_| format!("{:x}", rng.gen_range(0..16u8)))
        .collect()
}

fn worker_is_alive(worker_pid: Option<u32>) -> bool {
    match worker_pid {
        Some(pid) if pid != 0 => eui_process::pid::is_alive(pid),
        _ => false,
    }
}

fn recover_download_if_interrupted(path: &Path, state: &mut DownloadTaskState) -> io::Result<bool> {
    if state.base.status == tasks::STATUS_RUNNING && !worker_is_alive(state.base.worker_pid) {
        state.base.status = tasks::STATUS_FAILED;
        state.base.worker_pid = None;
        tasks::save_download(path, state)?;
        return Ok(true);
    }
    Ok(false)
}

fn recover_update_if_interrupted(path: &Path, state: &mut UpdateTaskState) -> io::Result<bool> {
    if state.base.status == tasks::STATUS_RUNNING && !worker_is_alive(state.base.worker_pid) {
        state.base.status = tasks::STATUS_FAILED;
        state.base.worker_pid = None;
        tasks::save_update(path, state)?;
        return Ok(true);
    }
    Ok(false)
}

fn recover_install_if_interrupted(
    path: &Path,
    state: &mut InstallCoreTaskState,
) -> io::Result<bool> {
    if state.base.status == tasks::STATUS_RUNNING && !worker_is_alive(state.base.worker_pid) {
        state.base.status = tasks::STATUS_FAILED;
        state.base.worker_pid = None;
        tasks::save_install_core(path, state)?;
        return Ok(true);
    }
    Ok(false)
}

pub fn download_state(layout: &Layout, id: &str) -> io::Result<Option<DownloadTaskState>> {
    let path = layout.tasks_dir("download").join(format!("{id}.json"));
    let mut state = tasks::load_download(&path)?;
    if let Some(s) = state.as_mut() {
        recover_download_if_interrupted(&path, s)?;
    }
    Ok(state)
}

pub fn update_state(layout: &Layout, id: &str) -> io::Result<Option<UpdateTaskState>> {
    let path = layout.tasks_dir("update").join(format!("{id}.json"));
    let mut state = tasks::load_update(&path)?;
    if let Some(s) = state.as_mut() {
        recover_update_if_interrupted(&path, s)?;
    }
    Ok(state)
}

pub fn install_core_state(layout: &Layout, id: &str) -> io::Result<Option<InstallCoreTaskState>> {
    let path = layout.tasks_dir("install_core").join(format!("{id}.json"));
    let mut state = tasks::load_install_core(&path)?;
    if let Some(s) = state.as_mut() {
        recover_install_if_interrupted(&path, s)?;
    }
    Ok(state)
}

/// 启动时扫描 `data/tasks/{download,update,install_core}/*.json`，
/// 将 worker 已不存在但仍处于 RUNNING 的任务标记为 FAILED，允许用户重试。
pub fn recover_interrupted_tasks(layout: &Layout) -> io::Result<usize> {
    let mut recovered = 0usize;
    for task_type in ["download", "update", "install_core"] {
        let dir = layout.tasks_dir(task_type);
        if !dir.is_dir() {
            continue;
        }
        for entry in std::fs::read_dir(&dir)? {
            let path = entry?.path();
            if path.extension().and_then(|n| n.to_str()) != Some("json") {
                continue;
            }
            match task_type {
                "download" => {
                    if let Some(mut state) = tasks::load_download(&path)? {
                        if recover_download_if_interrupted(&path, &mut state)? {
                            recovered += 1;
                        }
                    }
                }
                "update" => {
                    if let Some(mut state) = tasks::load_update(&path)? {
                        if recover_update_if_interrupted(&path, &mut state)? {
                            recovered += 1;
                        }
                    }
                }
                "install_core" => {
                    if let Some(mut state) = tasks::load_install_core(&path)? {
                        if recover_install_if_interrupted(&path, &mut state)? {
                            recovered += 1;
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Ok(recovered)
}

fn state_to_public_json<T: serde::Serialize>(state: &T) -> Value {
    let mut value = serde_json::to_value(state).unwrap_or(Value::Null);
    if let Some(obj) = value.as_object_mut() {
        // worker_pid 仅用于内部中断任务恢复，不改变前后端任务 JSON 契约。
        obj.remove("worker_pid");
    }
    value
}

pub fn download_state_to_json(state: &DownloadTaskState) -> Value {
    state_to_public_json(state)
}

pub fn update_state_to_json(state: &UpdateTaskState) -> Value {
    state_to_public_json(state)
}

pub fn install_core_state_to_json(state: &InstallCoreTaskState) -> Value {
    state_to_public_json(state)
}

pub fn save_download_state(layout: &Layout, state: &DownloadTaskState) -> io::Result<()> {
    let path = layout
        .tasks_dir("download")
        .join(format!("{}.json", state.download_id));
    tasks::save_download(&path, state)
}

pub fn save_update_state(layout: &Layout, state: &UpdateTaskState) -> io::Result<()> {
    let path = layout
        .tasks_dir("update")
        .join(format!("{}.json", state.update_id));
    tasks::save_update(&path, state)
}

/// 下载任务便捷封装（额外持久化 `download_id` / `file_path` / `file_name`）。
pub struct DownloadTask {
    layout: Layout,
    inner: Arc<AsyncTask>,
    extra: Mutex<DownloadTaskState>,
}

impl DownloadTask {
    pub fn new(layout: &Layout, lang: Lang) -> Self {
        let inner = Arc::new(AsyncTask::new(
            lang,
            &message(lang, "task.preparing_download", &[]),
            &message(lang, "task.download_failed", &[]),
        ));
        let base = inner.state.lock().unwrap().clone();
        let extra = DownloadTaskState {
            base,
            download_id: inner.task_id(),
            file_path: None,
            file_name: None,
        };
        let task = Self {
            layout: layout.clone(),
            inner,
            extra: Mutex::new(extra),
        };
        task.save();
        task
    }

    pub fn download_id(&self) -> String {
        self.inner.task_id()
    }

    fn save(&self) {
        let mut extra = self.extra.lock().unwrap();
        extra.base = self.inner.state.lock().unwrap().clone();
        extra.base.worker_pid = self.inner.worker_pid();
        let _ = save_download_state(&self.layout, &extra);
    }

    pub fn update_progress(&self, current: i32, description: Option<&str>) {
        self.inner.update_progress(current, description);
        self.save();
    }

    pub fn set_completed(&self, file_path: &str, file_name: &str) {
        let desc = message(
            self.inner.lang,
            "task.download_ready",
            &[("file_name", file_name)],
        );
        {
            let mut extra = self.extra.lock().unwrap();
            extra.file_path = Some(file_path.to_string());
            extra.file_name = Some(file_name.to_string());
        }
        self.inner.set_completed(Some(&desc));
        self.save();
    }

    pub fn set_error(&self, error: &str) {
        let id = self.inner.task_id();
        tracing::error!("异步任务失败: {id}: {error}");
        self.inner.set_error(error);
        self.save();
    }

    pub fn start<F>(self: Arc<Self>, f: F)
    where
        F: FnOnce(&DownloadTask, Lang) + Send + 'static,
    {
        let inner = self.inner.clone();
        let this = Arc::clone(&self);
        inner.start(move |_, lang| f(&this, lang));
        self.save();
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }
}

/// 更新任务便捷封装（额外持久化 `update_id` / `update_version` / `file_path`）。
pub struct UpdateTask {
    layout: Layout,
    inner: Arc<AsyncTask>,
    extra: Mutex<UpdateTaskState>,
}

impl UpdateTask {
    pub fn new(layout: &Layout, lang: Lang) -> Self {
        let inner = Arc::new(AsyncTask::new(
            lang,
            &message(lang, "task.preparing_update", &[]),
            &message(lang, "task.update_failed", &[]),
        ));
        let base = inner.state.lock().unwrap().clone();
        let extra = UpdateTaskState {
            base,
            update_id: inner.task_id(),
            update_version: String::new(),
            file_path: None,
        };
        let task = Self {
            layout: layout.clone(),
            inner,
            extra: Mutex::new(extra),
        };
        task.save();
        task
    }

    pub fn update_id(&self) -> String {
        self.inner.task_id()
    }

    fn save(&self) {
        let mut extra = self.extra.lock().unwrap();
        extra.base = self.inner.state.lock().unwrap().clone();
        extra.base.worker_pid = self.inner.worker_pid();
        let _ = save_update_state(&self.layout, &extra);
    }

    pub fn update_progress(&self, current: i32, description: Option<&str>) {
        self.inner.update_progress(current, description);
        self.save();
    }

    pub fn set_update_version(&self, version: &str) {
        self.extra.lock().unwrap().update_version = version.to_string();
        self.save();
    }

    pub fn set_file_path(&self, path: &str) {
        self.extra.lock().unwrap().file_path = Some(path.to_string());
        self.save();
    }

    pub fn set_completed(&self, description: Option<&str>) {
        self.inner.set_completed(description);
        self.save();
    }

    pub fn set_error(&self, error: &str) {
        let id = self.inner.task_id();
        tracing::error!("异步任务失败: {id}: {error}");
        self.inner.set_error(error);
        self.save();
    }

    pub fn start<F>(self: Arc<Self>, f: F)
    where
        F: FnOnce(&UpdateTask, Lang) + Send + 'static,
    {
        let inner = self.inner.clone();
        let this = Arc::clone(&self);
        inner.start(move |_, lang| f(&this, lang));
        self.save();
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }
}

/// 内核安装任务便捷封装（落盘字段仅 `install_id`）。
pub struct InstallCoreTask {
    layout: Layout,
    inner: Arc<AsyncTask>,
    extra: Mutex<InstallCoreTaskState>,
}

impl InstallCoreTask {
    pub fn new(layout: &Layout, lang: Lang) -> Self {
        let inner = Arc::new(AsyncTask::new(
            lang,
            &message(lang, "download.preparing", &[]),
            &message(lang, "download.failed", &[]),
        ));
        let base = inner.state.lock().unwrap().clone();
        let extra = InstallCoreTaskState {
            base,
            install_id: inner.task_id(),
        };
        let task = Self {
            layout: layout.clone(),
            inner,
            extra: Mutex::new(extra),
        };
        task.save();
        task
    }

    pub fn install_id(&self) -> String {
        self.inner.task_id()
    }

    fn save(&self) {
        let mut extra = self.extra.lock().unwrap();
        extra.base = self.inner.state.lock().unwrap().clone();
        extra.base.worker_pid = self.inner.worker_pid();
        let path = self
            .layout
            .tasks_dir("install_core")
            .join(format!("{}.json", extra.install_id));
        let _ = tasks::save_install_core(&path, &extra);
    }

    pub fn update_progress(&self, current: i32, description: Option<&str>) {
        self.inner.update_progress(current, description);
        self.save();
    }

    pub fn set_completed(&self, description: Option<&str>) {
        self.inner.set_completed(description);
        self.save();
    }

    pub fn set_error(&self, error: &str) {
        let id = self.inner.task_id();
        tracing::error!("异步任务失败: {id}: {error}");
        self.inner.set_error(error);
        self.save();
    }

    pub fn start<F>(self: Arc<Self>, f: F)
    where
        F: FnOnce(&InstallCoreTask, Lang) + Send + 'static,
    {
        let inner = self.inner.clone();
        let this = Arc::clone(&self);
        inner.start(move |_, lang| f(&this, lang));
        self.save();
    }

    pub fn layout(&self) -> &Layout {
        &self.layout
    }
}

/// 安装进程级 rustls CryptoProvider（ring），供 ureq 3 与 eui-http 共用。
pub(crate) fn ensure_crypto_provider() {
    static INIT: std::sync::Once = std::sync::Once::new();
    INIT.call_once(|| {
        #[allow(deprecated)] // 仅使用 ring；不引入 aws-lc 的跨平台构建链
        let _ = rustls::crypto::ring::default_provider().install_default();
    });
}

fn agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        ensure_crypto_provider();
        ureq::Agent::config_builder()
            .timeout_connect(Some(CONNECT_TIMEOUT))
            .timeout_per_read(Some(READ_TIMEOUT))
            .timeout_per_write(Some(READ_TIMEOUT))
            .build()
            .new_agent()
    })
}

/// 读取缓存中的代理列表（为空时回退常见镜像 + 直连）。
pub fn proxy_urls_from_cache(layout: &Layout) -> Vec<Value> {
    let cache_file = layout.data_dir().join("github_proxy.json");
    if let Ok(text) = std::fs::read_to_string(&cache_file) {
        if let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&text) {
            if let Some(sources) = obj.get("sources").and_then(|v| v.as_array()) {
                if !sources.is_empty() {
                    tracing::info!("使用缓存代理列表: {sources:?}");
                    let mut out = sources.clone();
                    if !out
                        .iter()
                        .any(|s| s.get("url").and_then(|u| u.as_str()) == Some(""))
                    {
                        out.push(json!({ "url": "" }));
                    }
                    return out;
                }
            }
        }
    }
    tracing::info!("使用缓存代理列表: 使用默认加速地址");
    vec![
        json!({ "url": "https://ghfast.top" }),
        json!({ "url": "https://gh-proxy.com" }),
        json!({ "url": "https://gh.llkk.cc" }),
        json!({ "url": "" }),
    ]
}

/// 从缓存代理列表构造下载 URL 候选（首项优先，空 URL 表示直连）。
pub fn download_url_candidates(layout: &Layout, url: &str) -> Vec<String> {
    proxy_urls_from_cache(layout)
        .iter()
        .filter_map(|item| item.get("url").and_then(|u| u.as_str()))
        .map(|proxy| {
            if proxy.is_empty() {
                url.to_string()
            } else {
                format!("{proxy}/{url}")
            }
        })
        .collect()
}

/// 从缓存代理列表中取首项拼装代理 URL（`et_app.get_download_url`）。
pub fn apply_download_proxy_with_layout(layout: &Layout, url: &str) -> String {
    download_url_candidates(layout, url)
        .into_iter()
        .next()
        .unwrap_or_else(|| url.to_string())
}

/// 带布局的 API 请求（直连优先，回退缓存中 `supports_api` 为真的代理，对齐 `github_util.get_api`）。
pub fn get_api_with_layout(layout: &Layout, url: &str) -> Result<Value, String> {
    if offline_network_enabled() {
        return Err(offline_network_error());
    }
    let mut candidates = vec![url.to_string()];
    for item in proxy_urls_from_cache(layout) {
        let proxy = item.get("url").and_then(|u| u.as_str()).unwrap_or("");
        if !proxy.is_empty()
            && item
                .get("supports_api")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        {
            candidates.push(format!("{proxy}/{url}"));
        }
    }
    let mut last = String::new();
    for candidate in candidates {
        if candidate != url {
            tracing::info!("尝试使用 API 加速地址: {candidate}");
        }
        match agent().get(&candidate).call() {
            Ok(mut resp) => {
                return resp.body_mut().read_json::<Value>().map_err(|e| {
                    tracing::error!("获取 API 数据失败: parse api json: {e}");
                    format!("parse api json: {e}")
                });
            }
            Err(e) => {
                tracing::warn!("获取 API 数据失败: {e}");
                last = e.to_string();
            }
        }
    }
    if last.is_empty() {
        tracing::error!("无可用 API 加速地址，无法获取 GitHub API 数据");
    }
    Err(last)
}

/// 带布局的原始文件下载（JSON 或文本）。
pub fn download_raw_file_with_layout(
    layout: &Layout,
    url: &str,
    timeout: Duration,
) -> Result<Value, String> {
    if offline_network_enabled() {
        return Err(offline_network_error());
    }
    let mut last = String::new();
    for candidate in download_url_candidates(layout, url) {
        match agent()
            .get(&candidate)
            .config()
            .timeout_global(Some(timeout))
            .build()
            .call()
        {
            Ok(mut resp) => {
                let ctype = resp
                    .headers()
                    .get("content-type")
                    .and_then(|v| v.to_str().ok())
                    .unwrap_or("")
                    .to_string();
                if ctype.contains("application/json") {
                    return resp
                        .body_mut()
                        .read_json::<Value>()
                        .map_err(|e| format!("parse json: {e}"));
                }
                let mut bytes = Vec::new();
                resp.into_body()
                    .into_reader()
                    .take(8 * 1024 * 1024)
                    .read_to_end(&mut bytes)
                    .map_err(|e| format!("read body: {e}"))?;
                return Ok(Value::String(String::from_utf8_lossy(&bytes).into_owned()));
            }
            Err(e) => {
                tracing::warn!("获取github文件HTTP异常: {e}");
                last = e.to_string();
            }
        }
    }
    Err(last)
}

/// 带布局的二进制下载（支持镜像故障转移 + 进度回调）。
pub fn download_release_file_with_layout<F>(
    layout: &Layout,
    url: &str,
    dest: &Path,
    desc: &str,
    mut progress: F,
) -> Result<(), String>
where
    F: FnMut(i32, &str),
{
    if offline_network_enabled() {
        return Err(offline_network_error());
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    progress(0, desc);
    let mut last = String::new();
    for candidate in download_url_candidates(layout, url) {
        tracing::info!("{desc} 单线程下载: {candidate}");
        match agent().get(&candidate).call() {
            Ok(resp) => {
                let total = resp
                    .headers()
                    .get("content-length")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse::<u64>().ok())
                    .unwrap_or(0);
                let tmp = dest.with_extension("part");
                let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
                let mut reader = resp.into_body().into_reader();
                let mut buf = [0u8; DOWNLOAD_CHUNK];
                let mut done: u64 = 0;
                loop {
                    let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
                    if n == 0 {
                        break;
                    }
                    file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                    done += n as u64;
                    if let Some(frac) = (done * 100).checked_div(total) {
                        let pct = frac.min(100) as i32;
                        progress(pct, desc);
                    }
                }
                drop(file);
                std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
                progress(100, desc);
                tracing::info!("{desc} 下载完成");
                return Ok(());
            }
            Err(e) => {
                tracing::warn!("URL 失败，切换镜像: {candidate}: {e}");
                last = e.to_string();
            }
        }
    }
    Err(last)
}

/// 将 `data` 解析为 JSON 值（兼容 JSON 字符串包装）。
pub fn parse_json_or_string(data: &Value) -> Option<Value> {
    match data {
        Value::String(s) => serde_json::from_str(s).ok(),
        other => Some(other.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn random_id_is_hex() {
        let id = random_id(12);
        assert_eq!(id.len(), 12);
        assert!(id.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn cache_state_roundtrip() {
        let dir = std::env::temp_dir().join(format!("eui-tasks-{}", random_id(8)));
        let layout = Layout::new(&dir);
        let task = DownloadTask::new(&layout, Lang::ZhCn);
        task.update_progress(42, Some("progress"));
        task.set_completed("/tmp/a.zip", "a.zip");
        let loaded = download_state(&layout, &task.download_id())
            .unwrap()
            .unwrap();
        assert_eq!(loaded.base.status, tasks::STATUS_SUCCESS);
        assert_eq!(loaded.base.current_progress, 100);
        assert_eq!(loaded.file_name.as_deref(), Some("a.zip"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn wrapper_task_state_not_overwritten_by_inner_updates() {
        let dir = std::env::temp_dir().join(format!("eui-tasks-race-{}", random_id(8)));
        let layout = Layout::new(&dir);
        let task = std::sync::Arc::new(DownloadTask::new(&layout, Lang::ZhCn));
        let id = task.download_id();
        // 新建后立即读取必须是完整 DownloadTaskState（不能是 AsyncTask 的裸 TaskState）。
        let initial = download_state(&layout, &id)
            .unwrap()
            .expect("initial state persisted");
        assert_eq!(initial.download_id, id);

        let writer = std::sync::Arc::clone(&task);
        let handle = std::thread::spawn(move || {
            for i in 0..500 {
                writer.update_progress(i % 100, Some("progress"));
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        });
        for _ in 0..200 {
            match download_state(&layout, &id) {
                Ok(Some(state)) => assert_eq!(state.download_id, id),
                other => panic!("task state unreadable during progress updates: {other:?}"),
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        handle.join().unwrap();

        // Update / InstallCore 包装类型同样必须保持完整落盘结构。
        let update = UpdateTask::new(&layout, Lang::ZhCn);
        update.update_progress(10, Some("update"));
        let loaded_update = update_state(&layout, &update.update_id())
            .unwrap()
            .expect("update state readable");
        assert_eq!(loaded_update.update_id, update.update_id());
        let install = InstallCoreTask::new(&layout, Lang::ZhCn);
        install.update_progress(20, Some("install"));
        let loaded_install = install_core_state(&layout, &install.install_id())
            .unwrap()
            .expect("install state readable");
        assert_eq!(loaded_install.install_id, install.install_id());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn interrupted_tasks_are_marked_failed_and_allow_retry() {
        let dir = std::env::temp_dir().join(format!("eui-tasks-recover-{}", random_id(8)));
        let layout = Layout::new(&dir);
        let running_base = |id: &str| TaskState {
            task_id: id.to_string(),
            total_progress: 100,
            current_progress: 50,
            description: "working".to_string(),
            status: tasks::STATUS_RUNNING,
            worker_pid: None,
        };

        // 模拟进程退出后遗留的 RUNNING 任务（无 worker_pid / worker 已消失）
        let install_path = layout.tasks_dir("install_core").join("stale.json");
        let stale = InstallCoreTaskState {
            base: running_base("stale"),
            install_id: "stale".to_string(),
        };
        tasks::save_install_core(&install_path, &stale).unwrap();
        let loaded = install_core_state(&layout, "stale").unwrap().unwrap();
        assert_eq!(loaded.base.status, tasks::STATUS_FAILED);
        assert_eq!(loaded.base.worker_pid, None);
        assert_eq!(
            tasks::load_install_core(&install_path)
                .unwrap()
                .unwrap()
                .base
                .status,
            tasks::STATUS_FAILED
        );

        // 模拟仍有存活 worker 的 RUNNING 任务：不能被误标记失败
        let live_path = layout.tasks_dir("install_core").join("live.json");
        let mut live = InstallCoreTaskState {
            base: running_base("live"),
            install_id: "live".to_string(),
        };
        live.base.worker_pid = Some(std::process::id());
        tasks::save_install_core(&live_path, &live).unwrap();
        let loaded_live = install_core_state(&layout, "live").unwrap().unwrap();
        assert_eq!(loaded_live.base.status, tasks::STATUS_RUNNING);
        assert_eq!(loaded_live.base.worker_pid, Some(std::process::id()));

        // 三类任务目录均支持中断恢复
        let download_path = layout.tasks_dir("download").join("d1.json");
        tasks::save_download(
            &download_path,
            &DownloadTaskState {
                base: running_base("d1"),
                download_id: "d1".to_string(),
                file_path: None,
                file_name: None,
            },
        )
        .unwrap();
        let update_path = layout.tasks_dir("update").join("u1.json");
        tasks::save_update(
            &update_path,
            &UpdateTaskState {
                base: running_base("u1"),
                update_id: "u1".to_string(),
                update_version: "2.7.2".to_string(),
                file_path: None,
            },
        )
        .unwrap();
        let recovered = recover_interrupted_tasks(&layout).unwrap();
        assert_eq!(recovered, 2);
        assert_eq!(
            download_state(&layout, "d1").unwrap().unwrap().base.status,
            tasks::STATUS_FAILED
        );
        assert_eq!(
            update_state(&layout, "u1").unwrap().unwrap().base.status,
            tasks::STATUS_FAILED
        );

        // 失败任务允许重新创建任务重试（旧记录保留原失败状态）
        let retry = InstallCoreTask::new(&layout, Lang::ZhCn);
        assert_ne!(retry.install_id(), "stale");
        assert!(layout
            .tasks_dir("install_core")
            .join(format!("{}.json", retry.install_id()))
            .is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn proxy_list_fallback() {
        let dir = std::env::temp_dir().join(format!("eui-proxy-{}", random_id(8)));
        let layout = Layout::new(&dir);
        let urls = download_url_candidates(&layout, "https://github.com/a.zip");
        assert!(urls.contains(&"https://github.com/a.zip".to_string()));
        assert!(urls[0].contains("ghfast.top"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
