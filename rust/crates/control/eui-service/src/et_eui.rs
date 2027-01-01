//! EUI 版本/升级/便携包下载服务（对齐 `backend/actions/et_eui.py`）。
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use eui_config::Layout;
use eui_http::dispatcher::{ApiError, Lang};
use eui_http::download::mime_for;
use eui_http::response::Response;
use serde_json::{json, Map, Value};

use crate::config::ConfigService;
use crate::download::{
    self, download_release_file_with_layout, get_api_with_layout, DownloadTask, UpdateTask,
};
use crate::et_core::{now_ms, refresh_mode, RefreshMode};
use crate::i18n::message;
use crate::zip;

const RELEASE_CACHE_TTL_MS: i64 = 1000 * 60 * 3;
const EUI_RELEASES_API: &str =
    "https://api.github.com/repos/710850609/EasyTier-EUI/releases?per_page=100";
const EUI_REPO_API: &str = "https://api.github.com/repos/710850609/EasyTier-EUI";

static RELEASE_REFRESH_LOCK: Mutex<()> = Mutex::new(());

pub struct EtEuiService {
    layout: Layout,
}

impl EtEuiService {
    pub fn new(layout: &Layout) -> Self {
        Self {
            layout: layout.clone(),
        }
    }

    pub fn get_release_info(&self, params: &Value) -> Value {
        let no_assets = bool_param(params, "no_assets", false);
        self.release_info_for_mode(refresh_mode(params), no_assets)
    }

    fn release_info_for_mode(&self, mode: RefreshMode, no_assets: bool) -> Value {
        let release_file = self.layout.eui_release_file();
        let cached = read_json(&release_file);
        let now = now_ms();

        if let Some(info) = &cached {
            match mode {
                RefreshMode::CacheOnly => return strip_if_needed(info.clone(), no_assets),
                RefreshMode::Auto => {
                    let diff = now
                        - info
                            .get("update_time")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0);
                    if diff < RELEASE_CACHE_TTL_MS {
                        tracing::info!(
                            "上次刷新时间距离当前时间仅隔 {diff} ms, 直接返回上次刷新结果"
                        );
                        return strip_if_needed(info.clone(), no_assets);
                    }
                    tracing::info!("release 缓存已过期 {diff} ms, 同步刷新");
                }
                RefreshMode::Force => {}
            }
        }

        if cached.is_none() && mode == RefreshMode::Auto {
            tracing::info!("release 缓存不存在, 返回空数据并后台刷新");
            spawn_bg_refresh(self.layout.clone());
            return empty_release_info();
        }

        let _guard = RELEASE_REFRESH_LOCK.lock();
        if mode != RefreshMode::Force {
            if let Some(info) = read_json(&release_file) {
                match mode {
                    RefreshMode::CacheOnly => return strip_if_needed(info, no_assets),
                    RefreshMode::Auto => {
                        let diff = now_ms()
                            - info
                                .get("update_time")
                                .and_then(|v| v.as_i64())
                                .unwrap_or(0);
                        if diff < RELEASE_CACHE_TTL_MS {
                            return strip_if_needed(info, no_assets);
                        }
                    }
                    RefreshMode::Force => {}
                }
            }
        }
        let info = refresh_release_cache(&self.layout);
        strip_if_needed(info, no_assets)
    }

    pub fn get_repo_stars(&self, params: &Value) -> Value {
        self.repo_stars_for_mode(refresh_mode(params))
    }

    fn repo_stars_for_mode(&self, mode: RefreshMode) -> Value {
        let info = self.release_info_for_mode(mode, true);
        let stars = info.get("stars").and_then(|v| v.as_i64()).unwrap_or(0);
        let update_time = info
            .get("update_time")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        json!({ "stars": stars, "update_time": update_time })
    }

    pub fn update(&self, params: &Value, request_uri: &str, lang: Lang) -> Result<Value, ApiError> {
        let ver_tag = params.get("ver_tag").and_then(|v| v.as_str()).unwrap_or("");
        if ver_tag != "release" && ver_tag != "prerelease" {
            // Python raises HttpResponse(msg) -> caught by except Exception -> HTTP 500
            return Err(ApiError::new(
                500,
                message(lang, "update.invalid_version_tag", &[("ver_tag", ver_tag)]),
            ));
        }
        if request_uri.starts_with("/cgi/ThirdParty/EasyTier-EUI.User/") {
            return Err(ApiError::new(
                500,
                message(lang, "update.lite_not_supported", &[]),
            ));
        }

        let task = Arc::new(UpdateTask::new(&self.layout, lang));
        task.update_progress(0, Some(&message(lang, "update.init_task", &[])));
        let layout = self.layout.clone();
        let ver_tag = ver_tag.to_string();
        let update_id = task.update_id();
        task.start(move |t, lang| {
            if let Err(err) = do_update(&layout, t, &ver_tag, lang) {
                t.set_error(&err);
            }
        });
        Ok(json!({ "update_id": update_id }))
    }

    pub fn get_update_progress(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let id = params
            .get("update_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if id.is_empty() {
            return Err(ApiError::new(
                500,
                message(lang, "download.id_required", &[]),
            ));
        }
        match download::update_state(&self.layout, id) {
            Ok(Some(state)) => Ok(download::update_state_to_json(&state)),
            _ => Err(ApiError::new(
                500,
                message(lang, "download.task_not_found", &[]),
            )),
        }
    }

    pub fn download_easytier_eui(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let obj = params.as_object();
        if obj.map(|m| m.is_empty()).unwrap_or(true) {
            return Err(ApiError::new(
                500,
                message(lang, "download.task_not_found", &[]),
            ));
        }
        let platform = params
            .get("platform")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let arch = params
            .get("arch")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let profile = params
            .get("profile")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if platform.is_empty() || arch.is_empty() {
            return Err(ApiError::new(
                500,
                message(lang, "download.id_required", &[]),
            ));
        }

        let task = Arc::new(DownloadTask::new(&self.layout, lang));
        task.update_progress(0, Some(&message(lang, "download.init_task", &[])));
        let layout = self.layout.clone();
        let download_id = task.download_id();
        task.start(move |t, lang| {
            if let Err(err) = do_download_eui(&layout, t, &platform, &arch, &profile, lang) {
                t.set_error(&err);
            }
        });
        Ok(json!({ "download_id": download_id }))
    }

    pub fn get_download_progress(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let id = params
            .get("download_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if id.is_empty() {
            return Err(ApiError::new(
                500,
                message(lang, "download.id_required", &[]),
            ));
        }
        match download::download_state(&self.layout, id) {
            Ok(Some(state)) => {
                let mut value = download::download_state_to_json(&state);
                if let Some(obj) = value.as_object_mut() {
                    obj.remove("file_path");
                }
                Ok(value)
            }
            _ => Err(ApiError::new(
                500,
                message(lang, "download.task_not_found", &[]),
            )),
        }
    }

    pub fn download_result(&self, params: &Value, lang: Lang) -> Result<Response, ApiError> {
        let id = params
            .get("download_id")
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if id.is_empty() {
            return Err(ApiError::new(
                500,
                message(lang, "download.id_required", &[]),
            ));
        }
        let state = match download::download_state(&self.layout, id) {
            Ok(Some(s)) => s,
            _ => {
                return Err(ApiError::new(
                    500,
                    message(lang, "download.task_not_found", &[]),
                ))
            }
        };
        if state.base.status == 0 {
            return Err(ApiError::new(
                500,
                message(lang, "download.not_completed", &[]),
            ));
        }
        if state.base.status == 2 {
            return Err(ApiError::new(500, message(lang, "download.failed", &[])));
        }
        let Some(file_path) = state.file_path else {
            return Err(ApiError::new(
                500,
                message(lang, "download.file_not_found", &[]),
            ));
        };
        let path = PathBuf::from(&file_path);
        if file_path.is_empty() || !path.exists() {
            return Err(ApiError::new(
                500,
                message(lang, "download.file_not_found", &[]),
            ));
        }
        let name = state
            .file_name
            .unwrap_or_else(|| file_name_str(&path).unwrap_or_default());
        let mime = mime_for(&name).to_string();
        Ok(Response::download(path, name, mime))
    }
}

/// For `settings.sys_info` `keys=release_info` (`no_assets=true`).
pub(crate) fn cached_release_info(layout: &Layout, mode: RefreshMode) -> Value {
    EtEuiService::new(layout).release_info_for_mode(mode, true)
}

/// For `settings.sys_info` `keys=repo_stars`.
pub(crate) fn cached_repo_stars(layout: &Layout, mode: RefreshMode) -> Value {
    EtEuiService::new(layout).repo_stars_for_mode(mode)
}

fn spawn_bg_refresh(layout: Layout) {
    std::thread::spawn(move || {
        if let Ok(_guard) = RELEASE_REFRESH_LOCK.try_lock() {
            let _ = refresh_release_cache(&layout);
        }
    });
}

fn refresh_release_cache(layout: &Layout) -> Value {
    let cache_file = layout.eui_release_file();
    let cached = read_json(&cache_file);
    let mut fetched = match fetch_release_info(layout) {
        Some(info) => info,
        None => {
            tracing::info!("沿用磁盘旧缓存，避免覆盖有效数据");
            return cached.unwrap_or_else(empty_release_info);
        }
    };
    let has_data = |v: &Value| {
        v.get("latest_release")
            .and_then(|x| x.as_object())
            .map(|m| !m.is_empty())
            .unwrap_or(false)
            || v.get("latest_prerelease")
                .and_then(|x| x.as_object())
                .map(|m| !m.is_empty())
                .unwrap_or(false)
    };
    if !has_data(&fetched) {
        if let Some(c) = cached.as_ref().filter(|c| has_data(c)) {
            tracing::warn!("本次获取结果为空，保留磁盘旧缓存");
            return c.clone();
        }
        return empty_release_info();
    }
    if fetched.get("stars").and_then(|v| v.as_i64()).unwrap_or(0) == 0 {
        if let Some(stars) = cached
            .as_ref()
            .and_then(|c| c.get("stars"))
            .filter(|s| s.as_i64().map(|n| n != 0).unwrap_or(false))
        {
            tracing::info!("本次 stars 获取失败，沿用旧值 stars={stars}");
            if let Some(obj) = fetched.as_object_mut() {
                obj.insert("stars".into(), stars.clone());
            }
        }
    }
    if let Err(e) = write_pretty_json(&cache_file, &fetched) {
        tracing::warn!("写入 release 缓存失败: {e}");
    }
    fetched
}

fn release_asset_keys(filename: &str, ver: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let lower = filename.to_ascii_lowercase();
    let ver_clean = ver.trim().trim_start_matches('v').to_ascii_lowercase();
    let mut generic = lower.replace("easytier-eui-", "");
    if !ver_clean.is_empty() {
        generic = generic.replace(&format!("-{ver_clean}"), "");
    }
    generic = generic
        .replace(".tar.gz", "")
        .replace(".zip", "")
        .replace(".fpk", "")
        .replace(".apk", "");
    if !generic.is_empty() {
        keys.push(generic.clone());
    }
    if let Some(rest) = generic.strip_prefix("linux-headless-") {
        keys.push(format!("linux-musl-{rest}"));
    }
    if let Some(rest) = generic.strip_prefix("linux-glibc-") {
        keys.push(format!("linux-{rest}"));
    }
    if lower.starts_with("easytier-eui-macos-") && lower.ends_with(".zip") {
        if lower.contains("-arm64-") {
            keys.push("macos-aarch64".to_string());
        } else if lower.contains("-x64-") {
            keys.push("macos-x86_64".to_string());
        }
    }
    keys.sort();
    keys.dedup();
    keys
}

fn fetch_release_info(layout: &Layout) -> Option<Value> {
    let mut release_info = empty_release_info();
    if let Ok(repo) = get_api_with_layout(layout, EUI_REPO_API) {
        if let Some(stars) = repo.get("stargazers_count").and_then(|v| v.as_i64()) {
            if let Some(obj) = release_info.as_object_mut() {
                obj.insert("stars".into(), json!(stars));
            }
        }
    } else {
        tracing::warn!("获取仓库 stars 失败，本次仅刷新 release 信息");
    }

    let releases = match get_api_with_layout(layout, EUI_RELEASES_API) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("获取 GitHub release 信息失败: {e}");
            return None;
        }
    };
    let Some(arr) = releases.as_array() else {
        tracing::warn!("获取 GitHub release 信息失败: 返回内容不是数组");
        return None;
    };
    let mut total_download: i64 = 0;
    for item in arr {
        let is_prerelease = item
            .get("prerelease")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let need_prerelease = is_prerelease
            && release_info
                .get("latest_prerelease")
                .and_then(|v| v.as_object())
                .map(|m| m.is_empty())
                .unwrap_or(true);
        let need_release = !is_prerelease
            && release_info
                .get("latest_release")
                .and_then(|v| v.as_object())
                .map(|m| m.is_empty())
                .unwrap_or(true);
        let ver = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut assets = Map::new();
        let mut item_count: i64 = 0;
        let empty_assets = Vec::new();
        for asset in item
            .get("assets")
            .and_then(|v| v.as_array())
            .unwrap_or(&empty_assets)
        {
            let count = asset
                .get("download_count")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            item_count += count;
            total_download += count;
            if need_prerelease || need_release {
                let filename = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let asset_value = json!({
                    "download_url": asset.get("browser_download_url").cloned().unwrap_or(Value::Null),
                    "download_count": count,
                    "file_name": filename,
                });
                for key in release_asset_keys(filename, &ver) {
                    assets.insert(key, asset_value.clone());
                }
            }
        }
        if need_prerelease || need_release {
            let info = json!({
                "version": ver,
                "download_count": item_count,
                "assets": assets,
                "changelog": item.get("body").cloned().unwrap_or(Value::Null),
            });
            if let Some(obj) = release_info.as_object_mut() {
                obj.insert(
                    if need_prerelease {
                        "latest_prerelease".into()
                    } else {
                        "latest_release".into()
                    },
                    info,
                );
            }
        }
    }
    let has_release = release_info
        .get("latest_release")
        .and_then(|x| x.as_object())
        .map(|m| !m.is_empty())
        .unwrap_or(false)
        || release_info
            .get("latest_prerelease")
            .and_then(|x| x.as_object())
            .map(|m| !m.is_empty())
            .unwrap_or(false);
    if !has_release {
        tracing::warn!("获取 GitHub release 信息为空");
        return None;
    }
    if let Some(obj) = release_info.as_object_mut() {
        obj.insert("total_download".into(), json!(total_download));
        obj.insert("update_time".into(), json!(now_ms()));
    }
    Some(release_info)
}

fn empty_release_info() -> Value {
    json!({
        "update_time": 0,
        "total_download": 0,
        "stars": 0,
        "latest_release": {},
        "latest_prerelease": {},
    })
}

fn strip_if_needed(mut info: Value, no_assets: bool) -> Value {
    if no_assets {
        for key in ["latest_release", "latest_prerelease"] {
            if let Some(sub) = info.get_mut(key).and_then(|v| v.as_object_mut()) {
                sub.remove("assets");
            }
        }
    }
    info
}

fn do_update(layout: &Layout, task: &UpdateTask, ver_tag: &str, lang: Lang) -> Result<(), String> {
    task.update_progress(5, Some(&message(lang, "update.fetch_info", &[])));
    let (download_url, filename, version) =
        get_self_update_url(layout, ver_tag == "release", lang)?;
    task.set_update_version(&version);
    let download_file = layout.download_dir().join(&filename);

    if !download_file.exists() {
        let desc = message(lang, "update.downloading", &[]);
        task.update_progress(5, Some(&desc));
        let desc_for_cb = desc.clone();
        download_release_file_with_layout(
            layout,
            &download_url,
            &download_file,
            &desc,
            |percent, d| {
                let mapped = 5 + (percent as f32 * 0.66) as i32;
                let detail = if d.is_empty() {
                    format!("{percent}%")
                } else {
                    d.to_string()
                };
                task.update_progress(mapped, Some(&format!("{desc_for_cb}({detail})")));
            },
        )?;
    } else {
        task.update_progress(71, Some(&message(lang, "update.cached_skip_download", &[])));
    }

    let extract_dir = layout
        .download_temp_dir()
        .join(format!("{}", now_ms() / 1000));
    if eui_platform::env::is_openwrt() {
        return do_openwrt_update(layout, task, lang, &download_file, &version);
    }
    if eui_platform::env::is_fn_system() {
        task.update_progress(75, Some(&message(lang, "update.extracting", &[])));
        std::fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;
        extract_tar_gz(&download_file, &extract_dir)?;
        let app_dir = extract_dir.join("app");
        extract_tar_gz(&extract_dir.join("app.tgz"), &app_dir)?;

        let app_root = layout
            .core_dir()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| layout.base().to_path_buf());
        task.update_progress(85, Some(&message(lang, "update.updating_backend", &[])));
        apply_rust_fn_os_update(&app_dir, &app_root)?;
        task.set_completed(Some(&message(
            lang,
            "update.update_completed",
            &[("ver_tag", &version)],
        )));
        Ok(())
    } else if eui_platform::env::is_android() {
        task.update_progress(78, Some(&message(lang, "update.extracting", &[])));
        task.set_file_path(&download_file.to_string_lossy());
        task.set_completed(Some(&message(lang, "update.completed", &[])));
        Ok(())
    } else {
        #[cfg(target_os = "macos")]
        if product_variant() == "desktop" {
            return do_macos_desktop_update(layout, task, lang, &download_file);
        }
        task.update_progress(78, Some(&message(lang, "update.extracting", &[])));
        let is_tar_gz = filename.ends_with(".tar.gz") || filename.ends_with(".tgz");
        if is_tar_gz {
            extract_tar_gz(&download_file, &extract_dir)?;
        } else {
            zip::extract_zip(&download_file, &extract_dir).map_err(|e| e.to_string())?;
        }

        task.update_progress(90, Some(&message(lang, "update.copying_files", &[])));
        let app_path = layout
            .core_dir()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| layout.base().to_path_buf());
        #[cfg(windows)]
        {
            let app_root = find_update_root(&extract_dir)?;
            let current_exe = current_exe_name();
            let update_exe = find_update_exe(
                &app_root,
                &current_exe,
                &["eui-desktop.exe", "eui.exe", "EasyTier-EUI.exe"],
            )?;
            let update_dir = app_path.join("_update");
            if update_dir.exists() {
                std::fs::remove_dir_all(&update_dir).map_err(|e| e.to_string())?;
            }
            copy_tree(&app_root, &update_dir)?;
            let source_name = file_name_str(&update_exe).unwrap_or_else(|| current_exe.clone());
            if source_name != current_exe {
                let staged = update_dir.join(&current_exe);
                std::fs::copy(update_dir.join(&source_name), &staged).map_err(|e| e.to_string())?;
            }
            let script_path = app_path.join("upgrade.bat");
            let script =
                windows_upgrade_script(&app_path, &current_exe, windows_restart_args(&current_exe));
            std::fs::create_dir_all(&app_path).map_err(|e| e.to_string())?;
            std::fs::write(&script_path, script.replace('\n', "\r\n"))
                .map_err(|e| e.to_string())?;
            tracing::info!("执行升级脚本：{} upgrade.bat", app_path.display());

            task.update_progress(
                97,
                Some(&message(lang, "update.starting_upgrade_script", &[])),
            );
            let mut cmd = eui_process::command::hidden_command(Path::new("cmd"));
            cmd.args(["/C"])
                .arg(&script_path)
                .current_dir(&app_path)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            strip_upgrade_env(&mut cmd);
            cmd.spawn().map_err(|e| e.to_string())?;
            tracing::info!("升级脚本已脱离当前进程启动，即将退出当前进程");
            task.set_completed(Some(&message(lang, "update.completed", &[])));
            schedule_self_exit();
            Ok(())
        }
        #[cfg(not(windows))]
        {
            let app_root = find_update_root(&extract_dir)?;
            let current_exe = current_exe_name();
            let update_exe = find_update_exe(
                &app_root,
                &current_exe,
                &["eui-desktop", "eui", "EasyTier-EUI"],
            )?;
            let update_dir = app_path.join("_update");
            if update_dir.exists() {
                std::fs::remove_dir_all(&update_dir).map_err(|e| e.to_string())?;
            }
            copy_tree(&app_root, &update_dir)?;
            let source_name = file_name_str(&update_exe).unwrap_or_else(|| current_exe.clone());
            if source_name != current_exe {
                let staged = update_dir.join(&current_exe);
                std::fs::copy(update_dir.join(&source_name), &staged).map_err(|e| e.to_string())?;
            }
            let script_path = app_path.join("upgrade.sh");
            let restart_args = if current_exe == "eui" { "serve" } else { "" };
            let script = if eui_platform::env::is_docker() {
                docker_upgrade_script(&app_path, &current_exe, unsafe { libc::getppid() })
            } else {
                unix_upgrade_script(&app_path, &current_exe, restart_args)
            };
            std::fs::create_dir_all(&app_path).map_err(|e| e.to_string())?;
            std::fs::write(&script_path, script).map_err(|e| e.to_string())?;
            tracing::info!("执行升级脚本：sh {} ...", script_path.display());
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755))
                    .map_err(|e| e.to_string())?;
            }

            task.update_progress(
                97,
                Some(&message(lang, "update.starting_upgrade_script", &[])),
            );
            let mut cmd = std::process::Command::new("sh");
            cmd.arg(&script_path)
                .current_dir(&app_path)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            strip_upgrade_env(&mut cmd);
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                unsafe {
                    cmd.pre_exec(|| {
                        libc::setsid();
                        Ok(())
                    });
                }
            }
            cmd.spawn().map_err(|e| e.to_string())?;
            tracing::info!("升级脚本已脱离当前进程启动，即将退出当前进程");
            task.set_completed(Some(&message(lang, "update.completed", &[])));
            schedule_self_exit();
            Ok(())
        }
    }
}

#[cfg(target_os = "macos")]
fn macos_app_bundle_from_exe(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .find(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("app"))
                .unwrap_or(false)
        })
        .map(Path::to_path_buf)
}

#[cfg(target_os = "macos")]
fn extract_macos_app_zip(archive: &Path, dest: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let status = std::process::Command::new("ditto")
        .args(["-x", "-k"])
        .arg(archive)
        .arg(dest)
        .status()
        .map_err(|e| format!("ditto: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "extract macOS app zip failed: {}",
            archive.display()
        ))
    }
}

#[cfg(target_os = "macos")]
fn find_macos_app_bundle(root: &Path) -> Result<PathBuf, String> {
    if root
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("app"))
        .unwrap_or(false)
        && root.is_dir()
    {
        return Ok(root.to_path_buf());
    }
    let preferred = root.join("EasyTier-EUI.app");
    if preferred.is_dir() {
        return Ok(preferred);
    }
    let mut apps = Vec::new();
    for entry in std::fs::read_dir(root).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir()
            && path
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("app"))
                .unwrap_or(false)
        {
            apps.push(path);
        }
    }
    apps.sort();
    apps.into_iter()
        .next()
        .ok_or_else(|| format!("macOS update package missing .app: {}", root.display()))
}

#[cfg(target_os = "macos")]
fn verify_macos_app_bundle(app: &Path, lang: Lang) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;

    let contents = app.join("Contents");
    if !contents.join("Info.plist").is_file() {
        return Err(message(lang, "update.macos_app_not_found", &[]));
    }
    let macos_dir = contents.join("MacOS");
    let mut has_executable = false;
    if let Ok(entries) = std::fs::read_dir(&macos_dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Ok(meta) = std::fs::metadata(&path) {
                    if meta.permissions().mode() & 0o111 != 0 {
                        has_executable = true;
                        break;
                    }
                }
            }
        }
    }
    if !has_executable {
        return Err(message(lang, "update.macos_app_not_found", &[]));
    }
    let agent = macos_dir.join("eui-boot-agent");
    let agent_ok = std::fs::metadata(&agent)
        .map(|meta| meta.is_file() && meta.len() > 0 && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false);
    if !agent_ok {
        return Err(message(lang, "update.macos_agent_missing", &[]));
    }
    let output = std::process::Command::new("codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(app)
        .output()
        .map_err(|e| format!("codesign: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let detail = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(message(
            lang,
            "update.macos_invalid_signature",
            &[("error", &detail)],
        ))
    }
}

#[cfg(target_os = "macos")]
fn do_macos_desktop_update(
    layout: &Layout,
    task: &UpdateTask,
    lang: Lang,
    download_file: &Path,
) -> Result<(), String> {
    task.update_progress(80, Some(&message(lang, "update.extracting", &[])));
    let current_exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let old_app = macos_app_bundle_from_exe(&current_exe)
        .ok_or_else(|| message(lang, "update.macos_app_not_found", &[]))?;
    let parent = old_app
        .parent()
        .ok_or_else(|| message(lang, "update.macos_app_not_found", &[]))?
        .to_path_buf();
    let staging = parent.join(format!(".eui-update-{}", now_ms()));
    let prepared = (|| -> Result<PathBuf, String> {
        let _ = std::fs::remove_dir_all(&staging);
        std::fs::create_dir_all(&staging).map_err(|e| {
            message(
                lang,
                "update.macos_dir_not_writable",
                &[
                    ("path", &parent.to_string_lossy()),
                    ("error", &e.to_string()),
                ],
            )
        })?;
        extract_macos_app_zip(download_file, &staging)?;
        let new_app = find_macos_app_bundle(&staging)?;
        verify_macos_app_bundle(&new_app, lang)?;
        Ok(new_app)
    })();
    let new_app = match prepared {
        Ok(app) => app,
        Err(err) => {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(err);
        }
    };
    let script_path = layout
        .download_temp_dir()
        .join(format!("upgrade-macos-{}.sh", now_ms()));
    if let Some(dir) = script_path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let log_path = layout.base().join("logs").join("app.log");
    let exe_name = file_name_str(&current_exe).unwrap_or_else(|| "EasyTier-EUI".to_string());
    let script = macos_upgrade_script(&old_app, &new_app, &staging, &exe_name, &log_path);
    std::fs::write(&script_path, script).map_err(|e| e.to_string())?;
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script_path, std::fs::Permissions::from_mode(0o755))
            .map_err(|e| e.to_string())?;
    }
    task.update_progress(
        97,
        Some(&message(lang, "update.starting_upgrade_script", &[])),
    );
    let mut cmd = std::process::Command::new("sh");
    cmd.arg(&script_path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    strip_upgrade_env(&mut cmd);
    {
        use std::os::unix::process::CommandExt;
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    task.set_completed(Some(&message(lang, "update.completed", &[])));
    schedule_self_exit();
    Ok(())
}

#[cfg(any(target_os = "macos", test))]
fn macos_upgrade_script(
    old_app: &Path,
    new_app: &Path,
    staging_dir: &Path,
    exe_name: &str,
    log_path: &Path,
) -> String {
    format!(
        "#!/bin/sh\n\
set -e\n\
OLD_APP={old_app}\n\
NEW_APP={new_app}\n\
STAGE_DIR={stage_dir}\n\
EXE_NAME={exe_name}\n\
LOG_FILE={log_file}\n\
SCRIPT_NAME=upgrade-macos.sh\n\
mkdir -p \"$(dirname \"$LOG_FILE\")\"\n\
log() {{ echo \"$(date '+%Y-%m-%d %H:%M:%S') - [$SCRIPT_NAME] - $*\" >> \"$LOG_FILE\"; }}\n\
log \"execute macOS app update\"\n\
WAIT_SEC=0\n\
while pgrep -x \"$EXE_NAME\" >/dev/null 2>&1; do\n\
  if [ \"$WAIT_SEC\" -ge 10 ]; then\n\
    log \"wait timeout, force killing old process\"\n\
    pkill -9 -x \"$EXE_NAME\" 2>/dev/null || true\n\
    KILL_WAIT=0\n\
    while pgrep -x \"$EXE_NAME\" >/dev/null 2>&1; do\n\
      if [ \"$KILL_WAIT\" -ge 5 ]; then log \"ERROR old process still running\"; exit 1; fi\n\
      sleep 1; KILL_WAIT=$((KILL_WAIT + 1))\n\
    done\n\
    break\n\
  fi\n\
  log \"waiting old process exit... ($WAIT_SEC s)\"\n\
  sleep 1; WAIT_SEC=$((WAIT_SEC + 1))\n\
done\n\
if [ ! -x \"$NEW_APP/Contents/MacOS/$EXE_NAME\" ]; then\n\
  log \"ERROR new app executable missing: $NEW_APP/Contents/MacOS/$EXE_NAME\"\n\
  rm -rf \"$STAGE_DIR\"\n\
  open -n \"$OLD_APP\" >/dev/null 2>&1 || true\n\
  rm -f -- \"$0\"\n\
  exit 1\n\
fi\n\
BACKUP=\"${{OLD_APP}}.backup-$(date +%s)\"\n\
if ! mv \"$OLD_APP\" \"$BACKUP\"; then\n\
  log \"ERROR move old app to backup failed\"\n\
  rm -rf \"$STAGE_DIR\"\n\
  rm -f -- \"$0\"\n\
  exit 1\n\
fi\n\
if ! mv \"$NEW_APP\" \"$OLD_APP\"; then\n\
  log \"move new app failed, rolling back\"\n\
  mv \"$BACKUP\" \"$OLD_APP\" 2>/dev/null || true\n\
  open -n \"$OLD_APP\" >/dev/null 2>&1 || true\n\
  rm -rf \"$STAGE_DIR\"\n\
  rm -f -- \"$0\"\n\
  exit 1\n\
fi\n\
if ! codesign --verify --deep --strict \"$OLD_APP\" >/dev/null 2>&1; then\n\
  log \"codesign verify failed after swap, rolling back\"\n\
  FAILED=\"${{OLD_APP}}.failed-$(date +%s)\"\n\
  mv \"$OLD_APP\" \"$FAILED\" 2>/dev/null || true\n\
  mv \"$BACKUP\" \"$OLD_APP\" 2>/dev/null || true\n\
  rm -rf \"$FAILED\" \"$STAGE_DIR\"\n\
  open -n \"$OLD_APP\" >/dev/null 2>&1 || true\n\
  rm -f -- \"$0\"\n\
  exit 1\n\
fi\n\
if [ ! -x \"$OLD_APP/Contents/MacOS/$EXE_NAME\" ]; then\n\
  log \"executable bit missing after swap, rolling back\"\n\
  FAILED=\"${{OLD_APP}}.failed-$(date +%s)\"\n\
  mv \"$OLD_APP\" \"$FAILED\" 2>/dev/null || true\n\
  mv \"$BACKUP\" \"$OLD_APP\" 2>/dev/null || true\n\
  rm -rf \"$FAILED\" \"$STAGE_DIR\"\n\
  open -n \"$OLD_APP\" >/dev/null 2>&1 || true\n\
  rm -f -- \"$0\"\n\
  exit 1\n\
fi\n\
rm -rf \"$BACKUP\" \"$STAGE_DIR\"\n\
log \"restarted\"\n\
open -n \"$OLD_APP\" >/dev/null 2>&1 || nohup \"$OLD_APP/Contents/MacOS/$EXE_NAME\" >/dev/null 2>&1 &\n\
sleep 2\n\
rm -f -- \"$0\"\n",
        old_app = shell_single_quote(&old_app.to_string_lossy()),
        new_app = shell_single_quote(&new_app.to_string_lossy()),
        stage_dir = shell_single_quote(&staging_dir.to_string_lossy()),
        exe_name = shell_single_quote(exe_name),
        log_file = shell_single_quote(&log_path.to_string_lossy()),
    )
}

fn apply_rust_fn_os_update(app_dir: &Path, app_root: &Path) -> Result<(), String> {
    for sub in ["bin", "ui"] {
        let src = app_dir.join(sub);
        if src.is_dir() {
            copy_tree(&src, &app_root.join(sub))?;
        }
    }
    // 更新包来自 zip 解压，普通文件可能只有 0644；恢复可执行位，避免
    // 下次启动 `eui` 或内核时出现 Permission denied。
    for rel in [
        "bin/eui",
        "bin/easytier-core",
        "bin/easytier-cli",
        "ui/index.cgi",
    ] {
        let _ = eui_process::exec::ensure_executable(&app_root.join(rel));
    }
    Ok(())
}

fn strip_upgrade_env(cmd: &mut std::process::Command) {
    for (k, _) in std::env::vars_os() {
        let key = k.to_string_lossy().to_string();
        if key.starts_with("_PYI")
            || key.starts_with("LD_LIBRARY_PATH")
            || key.starts_with("REQUEST_")
            || key.starts_with("QUERY_")
            || key.starts_with("CONTENT_")
            || key.starts_with("HTTP_")
            || key.starts_with("SERVER_")
        {
            cmd.env_remove(&key);
        }
    }
}

fn schedule_self_exit() {
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(1200));
        std::process::exit(0);
    });
}

fn current_exe_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| file_name_str(&p))
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "eui.exe".to_string()
            } else {
                "eui".to_string()
            }
        })
}

/// 编译期产品形态：`desktop` = Windows/macOS/Linux 桌面壳；`headless` = Linux 无头/fnOS/Android 等。
fn product_variant() -> &'static str {
    if cfg!(feature = "desktop") {
        "desktop"
    } else {
        "headless"
    }
}

fn self_update_asset_keys_for(
    os: &str,
    product_variant: &str,
    arch_name: &str,
    is_fnos: bool,
) -> Vec<String> {
    if os == "windows" {
        if product_variant == "desktop" {
            vec![format!("windows-{arch_name}")]
        } else {
            Vec::new()
        }
    } else if os == "android" {
        vec![format!("android-{arch_name}")]
    } else if os == "macos" {
        if product_variant == "desktop" {
            vec![format!("macos-{arch_name}")]
        } else {
            Vec::new()
        }
    } else if is_fnos {
        vec![format!("fnos-{arch_name}")]
    } else if os == "linux" {
        if product_variant == "desktop" {
            vec![format!("linux-{arch_name}")]
        } else {
            vec![
                format!("linux-headless-{arch_name}"),
                format!("linux-musl-{arch_name}"),
            ]
        }
    } else {
        vec![format!("{os}-{arch_name}")]
    }
}

fn find_update_root(extract_dir: &Path) -> Result<PathBuf, String> {
    let preferred = extract_dir.join("EasyTier-EUI");
    if preferred.is_dir() {
        return Ok(preferred);
    }
    let mut dirs = Vec::new();
    for entry in std::fs::read_dir(extract_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_dir() {
            dirs.push(path);
        }
    }
    if dirs.len() == 1 {
        return Ok(dirs.remove(0));
    }
    Ok(extract_dir.to_path_buf())
}

fn find_update_exe(root: &Path, current_exe: &str, candidates: &[&str]) -> Result<PathBuf, String> {
    let direct = root.join(current_exe);
    if direct.is_file() {
        return Ok(direct);
    }
    for name in candidates {
        let candidate = root.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!("更新包中未找到可执行文件（期望 {current_exe}）"))
}

#[cfg(any(unix, test))]
fn shell_single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\\''"))
}

#[cfg(any(unix, test))]
fn unix_upgrade_script(app_path: &Path, exe_name: &str, restart_args: &str) -> String {
    format!(
        "#!/bin/sh\n\
set -e\n\
APP_DIR={app_dir}\n\
EXE_NAME={exe_name}\n\
RESTART_ARGS={restart_args}\n\
UPDATE_DIR=\"$APP_DIR/_update\"\n\
LOG_DIR=\"$APP_DIR/logs\"\n\
SCRIPT_NAME=upgrade.sh\n\
mkdir -p \"$LOG_DIR\"\n\
log() {{ echo \"$(date '+%Y-%m-%d %H:%M:%S') - [$SCRIPT_NAME] - $*\" >> \"$LOG_DIR/app.log\"; }}\n\
log \"execute\"\n\
WAIT_SEC=0\n\
while pgrep -x \"$EXE_NAME\" >/dev/null 2>&1; do\n\
  if [ \"$WAIT_SEC\" -ge 5 ]; then\n\
    log \"wait timeout, force killing old process\"\n\
    pkill -9 -x \"$EXE_NAME\" 2>/dev/null || true\n\
    KILL_WAIT=0\n\
    while pgrep -x \"$EXE_NAME\" >/dev/null 2>&1; do\n\
      if [ \"$KILL_WAIT\" -ge 5 ]; then log \"ERROR old process still running\"; exit 1; fi\n\
      sleep 1; KILL_WAIT=$((KILL_WAIT + 1))\n\
    done\n\
    break\n\
  fi\n\
  log \"waiting old process exit... ($WAIT_SEC s)\"\n\
  sleep 1; WAIT_SEC=$((WAIT_SEC + 1))\n\
done\n\
log \"old process exited, replacing binary\"\n\
if [ -f \"$UPDATE_DIR/$EXE_NAME\" ]; then\n\
  mv -f \"$UPDATE_DIR/$EXE_NAME\" \"$APP_DIR/$EXE_NAME\"\n\
  chmod +x \"$APP_DIR/$EXE_NAME\"\n\
else\n\
  log \"ERROR update file missing $UPDATE_DIR/$EXE_NAME\"\n\
  exit 1\n\
fi\n\
if [ -f \"$UPDATE_DIR/eui-boot-agent\" ]; then\n\
  mv -f \"$UPDATE_DIR/eui-boot-agent\" \"$APP_DIR/eui-boot-agent\"\n\
  chmod +x \"$APP_DIR/eui-boot-agent\"\n\
  log \"boot agent replaced\"\n\
fi\n\
if [ -d \"$UPDATE_DIR/core\" ]; then\n\
  mkdir -p \"$APP_DIR/core\"\n\
  for f in \"$UPDATE_DIR/core\"/*; do\n\
    [ -f \"$f\" ] || continue\n\
    if ! cp -f \"$f\" \"$APP_DIR/core/\"; then\n\
      log \"ERROR copy bundled core failed: $f\"\n\
      exit 1\n\
    fi\n\
  done\n\
  [ ! -f \"$APP_DIR/core/easytier-core\" ] || chmod +x \"$APP_DIR/core/easytier-core\"\n\
  [ ! -f \"$APP_DIR/core/easytier-cli\" ] || chmod +x \"$APP_DIR/core/easytier-cli\"\n\
fi\n\
rm -rf \"$UPDATE_DIR\"\n\
log \"restarted\"\n\
cd \"$APP_DIR\"\n\
if [ -n \"$RESTART_ARGS\" ]; then\n\
  nohup \"./$EXE_NAME\" $RESTART_ARGS >/dev/null 2>&1 &\n\
else\n\
  nohup \"./$EXE_NAME\" >/dev/null 2>&1 &\n\
fi\n\
sleep 2\n\
rm -f -- \"$0\"\n",
        app_dir = shell_single_quote(&app_path.to_string_lossy()),
        exe_name = shell_single_quote(exe_name),
        restart_args = shell_single_quote(restart_args),
    )
}

#[cfg(any(unix, test))]
fn docker_upgrade_script(app_path: &Path, exe_name: &str, server_pid: i32) -> String {
    format!(
        "#!/bin/sh\n\
set -e\n\
APP_DIR={app_dir}\n\
EXE_NAME={exe_name}\n\
SERVER_PID={server_pid}\n\
UPDATE_DIR=\"$APP_DIR/_update\"\n\
LOG_DIR=\"$APP_DIR/logs\"\n\
RESTART_FLAG=\"$APP_DIR/.eui-update-restart\"\n\
SCRIPT_NAME=upgrade.sh\n\
mkdir -p \"$LOG_DIR\"\n\
log() {{ echo \"$(date '+%Y-%m-%d %H:%M:%S') - [$SCRIPT_NAME] - $*\" >> \"$LOG_DIR/app.log\"; }}\n\
log \"execute\"\n\
touch \"$RESTART_FLAG\"\n\
cleanup() {{ rm -f \"$RESTART_FLAG\"; }}\n\
trap cleanup 0\n\
kill -TERM \"$SERVER_PID\" 2>/dev/null || true\n\
WAIT_SEC=0\n\
while kill -0 \"$SERVER_PID\" 2>/dev/null; do\n\
  if [ \"$WAIT_SEC\" -ge 10 ]; then\n\
    log \"wait timeout, force killing old process\"\n\
    kill -9 \"$SERVER_PID\" 2>/dev/null || true\n\
    sleep 1\n\
    break\n\
  fi\n\
  log \"waiting old process exit... ($WAIT_SEC s)\"\n\
  sleep 1; WAIT_SEC=$((WAIT_SEC + 1))\n\
done\n\
log \"old process exited, replacing binary\"\n\
if [ -f \"$UPDATE_DIR/$EXE_NAME\" ]; then\n\
  mv -f \"$UPDATE_DIR/$EXE_NAME\" \"$APP_DIR/$EXE_NAME\"\n\
  chmod +x \"$APP_DIR/$EXE_NAME\"\n\
else\n\
  log \"ERROR update file missing $UPDATE_DIR/$EXE_NAME\"\n\
  exit 1\n\
fi\n\
if [ -d \"$UPDATE_DIR/core\" ]; then\n\
  mkdir -p \"$APP_DIR/core\"\n\
  for f in \"$UPDATE_DIR/core\"/*; do\n\
    [ -f \"$f\" ] || continue\n\
    if ! mv -f \"$f\" \"$APP_DIR/core/\"; then\n\
      log \"ERROR copy bundled core failed: $f\"\n\
      exit 1\n\
    fi\n\
  done\n\
  [ ! -f \"$APP_DIR/core/easytier-core\" ] || chmod +x \"$APP_DIR/core/easytier-core\"\n\
  [ ! -f \"$APP_DIR/core/easytier-cli\" ] || chmod +x \"$APP_DIR/core/easytier-cli\"\n\
fi\n\
rm -rf \"$UPDATE_DIR\"\n\
log \"upgraded, supervisor will restart\"\n",
        app_dir = shell_single_quote(&app_path.to_string_lossy()),
        exe_name = shell_single_quote(exe_name),
        server_pid = server_pid,
    )
}

#[cfg(any(windows, test))]
fn windows_restart_args(exe_name: &str) -> &'static str {
    if exe_name.eq_ignore_ascii_case("eui.exe") {
        "serve"
    } else {
        ""
    }
}

#[cfg(any(windows, test))]
fn windows_upgrade_script(app_path: &Path, exe_name: &str, restart_args: &str) -> String {
    format!(
        "@echo off\n\
setlocal enabledelayedexpansion\n\
chcp 65001 >nul 2>&1\n\
set \"APP_DIR={app_dir}\"\n\
set \"EXE_NAME={exe_name}\"\n\
set \"RESTART_ARGS={restart_args}\"\n\
set \"UPDATE_DIR=%APP_DIR%\\_update\"\n\
set \"LOG_DIR=%APP_DIR%\\logs\"\n\
if not exist \"%LOG_DIR%\" mkdir \"%LOG_DIR%\"\n\
call :log \"execute\"\n\
set /a WAIT_SEC=0\n\
:wait_exit\n\
tasklist /fi \"imagename eq %EXE_NAME%\" 2>nul | find /i \"%EXE_NAME%\" >nul\n\
if errorlevel 1 goto proc_exited\n\
if !WAIT_SEC! geq 5 (\n\
    call :log \"wait timeout, force killing old process\"\n\
    taskkill /f /im \"%EXE_NAME%\" >nul 2>&1\n\
    set /a KILL_WAIT=0\n\
    goto wait_kill_exit\n\
)\n\
call :log \"waiting old process exit... (!WAIT_SEC!s)\"\n\
call :sleep 1\n\
set /a WAIT_SEC+=1\n\
goto wait_exit\n\
:wait_kill_exit\n\
tasklist /fi \"imagename eq %EXE_NAME%\" 2>nul | find /i \"%EXE_NAME%\" >nul\n\
if errorlevel 1 goto proc_exited\n\
if !KILL_WAIT! geq 5 (\n\
    call :log \"ERROR old process still running\"\n\
    exit /b 1\n\
)\n\
call :sleep 1\n\
set /a KILL_WAIT+=1\n\
goto wait_kill_exit\n\
:proc_exited\n\
call :log \"old process exited, replacing binary\"\n\
set /a RETRY=0\n\
:retry_move\n\
if exist \"%UPDATE_DIR%\\%EXE_NAME%\" (\n\
    move /y \"%UPDATE_DIR%\\%EXE_NAME%\" \"%APP_DIR%\\%EXE_NAME%\" >nul 2>&1\n\
    if not errorlevel 1 goto move_done\n\
    set /a RETRY+=1\n\
    if !RETRY! leq 10 (\n\
        call :log \"replace failed, retry !RETRY!/10\"\n\
        call :sleep 1\n\
        goto retry_move\n\
    )\n\
    call :log \"ERROR replace binary failed\"\n\
    exit /b 1\n\
) else (\n\
    call :log \"ERROR update file missing %UPDATE_DIR%\\%EXE_NAME%\"\n\
    exit /b 1\n\
)\n\
:move_done\n\
if exist \"%UPDATE_DIR%\\eui-boot-agent.exe\" (\n\
    move /y \"%UPDATE_DIR%\\eui-boot-agent.exe\" \"%APP_DIR%\\eui-boot-agent.exe\" >nul 2>&1\n\
    if errorlevel 1 (\n\
        call :log \"ERROR replace boot agent failed\"\n\
        exit /b 1\n\
    )\n\
    call :log \"boot agent replaced\"\n\
)\n\
if exist \"%UPDATE_DIR%\\core\\easytier-core.exe\" (\n\
    if not exist \"%APP_DIR%\\core\" mkdir \"%APP_DIR%\\core\"\n\
    xcopy /E /I /Y /Q \"%UPDATE_DIR%\\core\" \"%APP_DIR%\\core\\\" >nul\n\
    if errorlevel 1 (\n\
        call :log \"ERROR copy bundled core failed\"\n\
        exit /b 1\n\
    )\n\
)\n\
rmdir /s /q \"%UPDATE_DIR%\" >nul 2>&1\n\
if \"%RESTART_ARGS%\"==\"\" (\n\
    start \"\" /D \"%APP_DIR%\" \"%APP_DIR%\\%EXE_NAME%\"\n\
) else (\n\
    start \"\" /D \"%APP_DIR%\" \"%APP_DIR%\\%EXE_NAME%\" %RESTART_ARGS%\n\
)\n\
call :log \"restarted\"\n\
call :sleep 2\n\
(goto) 2>nul & del /f /q \"%~f0\"\n\
exit /b 0\n\
:log\n\
for /f \"tokens=2 delims==\" %%i in ('wmic os get localdatetime /value 2^>nul ^| find \"=\"') do set \"DT=%%i\"\n\
if defined DT (\n\
    set \"TS=%DT:~0,4%-%DT:~4,2%-%DT:~6,2% %DT:~8,2%:%DT:~10,2%:%DT:~12,2%\"\n\
) else (\n\
    set \"TS=%date% %time%\"\n\
)\n\
echo %TS% - [upgrade.bat] - %~1\n\
echo %TS% - [upgrade.bat] - %~1 >> \"%LOG_DIR%\\app.log\"\n\
goto :eof\n\
:sleep\n\
ping 127.0.0.1 -n 2 >nul\n\
goto :eof\n",
        app_dir = app_path.display(),
        exe_name = exe_name,
        restart_args = restart_args,
    )
}

fn get_self_update_url(
    layout: &Layout,
    is_release: bool,
    lang: Lang,
) -> Result<(String, String, String), String> {
    let arch_name = match std::env::consts::ARCH {
        "x86_64" | "amd64" => "x86_64",
        "x86" => "x86",
        "aarch64" => "aarch64",
        "riscv64" => "riscv64",
        "arm" => "armv7",
        other => other,
    };
    let svc = EtEuiService::new(layout);
    let info = svc.get_release_info(&json!({ "refresh": "true" }));
    let key = if is_release {
        "latest_release"
    } else {
        "latest_prerelease"
    };
    let assets = info.get(key).and_then(|v| v.get("assets"));
    let os = if eui_platform::env::is_android() {
        "android"
    } else {
        std::env::consts::OS
    };
    let keys = if eui_platform::env::is_openwrt() {
        let target = openwrt_update_target()?;
        vec![format!("openwrt-{}-{}", target.series, target.arch)]
    } else {
        self_update_asset_keys_for(
            os,
            product_variant(),
            arch_name,
            eui_platform::env::is_fn_system(),
        )
    };
    let mut download_url = String::new();
    for asset_key in &keys {
        if let Some(url) = assets
            .and_then(|a| a.get(asset_key))
            .and_then(|a| a.get("download_url"))
            .and_then(|u| u.as_str())
        {
            if !url.is_empty() {
                download_url = url.to_string();
                break;
            }
        }
    }
    if download_url.is_empty() {
        return Err(message(lang, "download.no_url", &[]));
    }
    let filename = download_url
        .rsplit('/')
        .next()
        .unwrap_or(&download_url)
        .to_string();
    let version = info
        .get(key)
        .and_then(|v| v.get("version"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    Ok((download_url, filename, version))
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct OpenWrtUpdateTarget {
    series: String,
    arch: String,
    package_manager: &'static str,
}

fn parse_openwrt_release(text: &str) -> (Option<String>, Option<String>) {
    let mut release = None;
    let mut arch = None;
    for line in text.lines() {
        let line = line.trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value
            .trim()
            .trim_matches(|c| c == '\'' || c == '"')
            .to_string();
        if value.is_empty() {
            continue;
        }
        match key.trim() {
            "DISTRIB_RELEASE" => release = Some(value),
            "DISTRIB_ARCH" => arch = Some(value),
            _ => {}
        }
    }
    (release, arch)
}

fn openwrt_series_from_release(release: &str) -> Option<String> {
    let mut parts = release.split('.');
    let major = parts.next()?;
    let minor = parts.next()?;
    if major.chars().all(|c| c.is_ascii_digit())
        && minor.chars().all(|c| c.is_ascii_digit())
        && !major.is_empty()
        && !minor.is_empty()
    {
        Some(format!("{major}.{minor}"))
    } else {
        None
    }
}

fn normalize_openwrt_arch(arch: &str) -> String {
    let value = arch.trim();
    if value == "x86_64" {
        "x86_64".to_string()
    } else if value.starts_with("aarch64") {
        "aarch64_generic".to_string()
    } else if value.starts_with("mipsel") {
        "mipsel_24kc".to_string()
    } else if value.starts_with("mips") {
        "mips_24kc".to_string()
    } else {
        value.to_string()
    }
}

fn executable_in_path(name: &str) -> bool {
    let Some(paths) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&paths).any(|dir| dir.join(name).is_file())
}

fn openwrt_update_target() -> Result<OpenWrtUpdateTarget, String> {
    let release_text = std::fs::read_to_string("/etc/openwrt_release").unwrap_or_default();
    let (release, raw_arch) = parse_openwrt_release(&release_text);
    let has_apk = executable_in_path("apk");
    let has_opkg = executable_in_path("opkg");
    if !has_apk && !has_opkg {
        return Err("OpenWrt 未找到 opkg/apk 包管理器".to_string());
    }
    let fallback_series = if has_apk { "25.12" } else { "24.10" };
    let series = release
        .as_deref()
        .and_then(openwrt_series_from_release)
        .unwrap_or_else(|| fallback_series.to_string());
    if series != "24.10" && series != "25.12" {
        return Err(format!("不支持的 OpenWrt 版本: {series}"));
    }
    let package_manager = if series == "25.12" { "apk" } else { "opkg" };
    if !executable_in_path(package_manager) {
        return Err(format!("OpenWrt 缺少 {package_manager} 命令"));
    }
    let arch = raw_arch
        .map(|a| normalize_openwrt_arch(&a))
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "无法从 /etc/openwrt_release 读取 DISTRIB_ARCH".to_string())?;
    Ok(OpenWrtUpdateTarget {
        series,
        arch,
        package_manager,
    })
}

fn collect_openwrt_packages(root: &Path, ext: &str) -> Result<Vec<PathBuf>, String> {
    fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) -> Result<(), String> {
        for entry in std::fs::read_dir(dir).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let path = entry.path();
            if path.is_dir() {
                if path.file_name().and_then(|n| n.to_str()) == Some("optional") {
                    continue;
                }
                walk(&path, ext, out)?;
            } else if path.extension().and_then(|e| e.to_str()) == Some(ext) {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(root, ext, &mut out)?;
    out.sort();
    Ok(out)
}

fn do_openwrt_update(
    layout: &Layout,
    task: &UpdateTask,
    lang: Lang,
    download_file: &Path,
    version: &str,
) -> Result<(), String> {
    let target = openwrt_update_target()?;
    task.update_progress(75, Some(&message(lang, "update.extracting", &[])));
    let extract_dir = layout
        .download_temp_dir()
        .join(format!("openwrt-{}", now_ms()));
    let _ = std::fs::remove_dir_all(&extract_dir);
    std::fs::create_dir_all(&extract_dir).map_err(|e| e.to_string())?;
    zip::extract_zip(download_file, &extract_dir).map_err(|e| e.to_string())?;
    let ext = if target.package_manager == "apk" {
        "apk"
    } else {
        "ipk"
    };
    let packages = collect_openwrt_packages(&extract_dir, ext)?;
    if packages.is_empty() {
        return Err(format!("OpenWrt 更新包中未找到 .{ext} 安装包"));
    }
    let has_main = packages.iter().any(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .map(|n| {
                let lower = n.to_ascii_lowercase();
                lower.starts_with("eui") && !lower.starts_with("luci")
            })
            .unwrap_or(false)
    });
    if !has_main {
        return Err("OpenWrt 更新包中未找到 eui 主包".to_string());
    }

    task.update_progress(85, Some(&message(lang, "update.updating_backend", &[])));
    let mut cmd = std::process::Command::new(target.package_manager);
    if target.package_manager == "apk" {
        cmd.arg("add").arg("--allow-untrusted");
    } else {
        cmd.arg("install");
    }
    cmd.args(&packages);
    let output = cmd
        .output()
        .map_err(|e| format!("执行 {} 失败: {e}", target.package_manager))?;
    if !output.status.success() {
        let detail = format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        return Err(format!("OpenWrt 更新安装失败: {}", detail.trim()));
    }

    task.update_progress(
        95,
        Some(&message(lang, "update.starting_upgrade_script", &[])),
    );
    let restart = std::process::Command::new("/etc/init.d/easytier-eui")
        .arg("restart")
        .output()
        .map_err(|e| format!("重启 EasyTier-EUI 服务失败: {e}"))?;
    if !restart.status.success() {
        let detail = format!(
            "{}{}",
            String::from_utf8_lossy(&restart.stdout),
            String::from_utf8_lossy(&restart.stderr)
        );
        return Err(format!("重启 EasyTier-EUI 服务失败: {}", detail.trim()));
    }
    task.set_completed(Some(&message(
        lang,
        "update.update_completed",
        &[("ver_tag", version)],
    )));
    Ok(())
}

fn do_download_eui(
    layout: &Layout,
    task: &DownloadTask,
    platform: &str,
    arch: &str,
    profile: &str,
    lang: Lang,
) -> Result<(), String> {
    // `linux-musl` was the historical headless Linux platform key; keep it
    // as an alias for the unified `linux-headless` asset while old frontends
    // still send it.
    let platform = if platform == "linux-musl" {
        "linux-headless"
    } else {
        platform
    };
    task.update_progress(5, Some(&message(lang, "download.fetching_version", &[])));
    let info = EtEuiService::new(layout).get_release_info(&json!({ "refresh": "false" }));
    let latest = info.get("latest_release");
    let version = latest
        .and_then(|v| v.get("version"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let assets = latest.and_then(|v| v.get("assets"));
    let mut asset_keys = vec![format!("{platform}-{arch}")];
    if platform == "linux-headless" {
        asset_keys.push(format!("linux-musl-{arch}"));
    }
    let mut download_url = String::new();
    for asset_key in &asset_keys {
        if let Some(url) = assets
            .and_then(|a| a.get(asset_key))
            .and_then(|a| a.get("download_url"))
            .and_then(|u| u.as_str())
        {
            if !url.is_empty() {
                download_url = url.to_string();
                break;
            }
        }
    }
    if version.is_empty() || download_url.is_empty() {
        return Err(message(
            lang,
            "download.resource_not_found",
            &[("url", &download_url)],
        ));
    }
    task.update_progress(
        10,
        Some(&format!(
            "{} ({version})",
            message(lang, "download.preparing", &[])
        )),
    );

    let download_file = get_eui_package(
        layout,
        platform,
        arch,
        &version,
        &download_url,
        lang,
        |percent| {
            task.update_progress(
                10 + (percent as f32 * 0.80) as i32,
                Some(&message(
                    lang,
                    "download.progress",
                    &[("percent", &percent.to_string())],
                )),
            );
        },
    )?;

    if platform == "fnos" || platform == "android" || platform == "macos" {
        task.update_progress(95, Some(&message(lang, "download.preparing", &[])));
        let name = file_name_str(&download_file).unwrap_or_default();
        task.set_completed(&download_file.to_string_lossy(), &name);
        return Ok(());
    }

    let name = file_name_str(&download_file).unwrap_or_default();
    if platform == "linux" || platform == "linux-headless" || platform == "linux-musl" {
        if profile.is_empty() {
            task.update_progress(95, Some(&message(lang, "download.preparing", &[])));
            task.set_completed(&download_file.to_string_lossy(), &name);
            return Ok(());
        }
        task.update_progress(90, Some(&message(lang, "download.merging_package", &[])));
        let merge_name = if let Some(stripped) = name.strip_suffix(".tar.gz") {
            format!("{stripped}_merge.tar.gz")
        } else {
            format!("{name}_merge.tar.gz")
        };
        let output_file = layout.download_temp_dir().join(&merge_name);
        merge_lite_tar_gz(layout, profile, &download_file, &output_file)?;
        task.update_progress(95, Some(&message(lang, "download.merging_package", &[])));
        task.set_completed(&output_file.to_string_lossy(), &name);
        return Ok(());
    }

    task.update_progress(90, Some(&message(lang, "download.merging_package", &[])));
    let merge_name = name.replace(".zip", "_merge.zip");
    let output_file = layout.download_temp_dir().join(&merge_name);
    merge_lite_package(layout, profile, &download_file, &output_file)?;
    task.update_progress(95, Some(&message(lang, "download.merging_package", &[])));
    task.set_completed(&output_file.to_string_lossy(), &name);
    Ok(())
}

fn get_eui_package<F>(
    layout: &Layout,
    platform: &str,
    arch: &str,
    version: &str,
    download_url: &str,
    lang: Lang,
    mut progress: F,
) -> Result<PathBuf, String>
where
    F: FnMut(i32),
{
    let platform = if platform == "linux-musl" {
        "linux-headless"
    } else {
        platform
    };
    let platforms = [
        "windows",
        "linux",
        "linux-headless",
        "macos",
        "fnos",
        "android",
    ];
    if !platforms.contains(&platform) {
        return Err(message(
            lang,
            "download.platform_not_supported",
            &[
                ("platform", platform),
                ("list_str", &py_list_str(&platforms)),
            ],
        ));
    }
    let arches = [
        "x86_64", "aarch64", "riscv64", "armv7", "arm64", "arm", "x86",
    ];
    if !arches.contains(&arch) {
        return Err(message(
            lang,
            "download.arch_not_supported",
            &[("arch", arch), ("list_str", &py_list_str(&arches))],
        ));
    }
    let url_name = download_url
        .rsplit('/')
        .next()
        .filter(|name| !name.is_empty())
        .unwrap_or("");
    let file_name = if !url_name.is_empty() {
        url_name.to_string()
    } else if platform == "macos" {
        format!(
            "EasyTier-EUI-macos-{}-{version}.zip",
            if arch == "aarch64" || arch == "arm64" {
                "arm64"
            } else {
                "x64"
            }
        )
    } else {
        let mut fallback = format!("EasyTier-EUI-{platform}-{arch}-{version}.zip");
        if platform == "fnos" {
            fallback = fallback.replace(".zip", ".fpk");
        } else if platform == "android" {
            fallback = fallback.replace(".zip", ".apk");
        } else if platform == "linux" || platform == "linux-headless" || platform == "linux-musl" {
            fallback = fallback.replace(".zip", ".tar.gz");
        }
        fallback
    };
    let download_file = layout.download_dir().join(&file_name);
    if download_file.exists() {
        tracing::debug!("已存在缓存:{}", download_file.display());
        return Ok(download_file);
    }
    let url = if download_url.is_empty() {
        format!("https://github.com/710850609/EasyTier-EUI/releases/download/{version}/{file_name}")
    } else {
        download_url.to_string()
    };
    tracing::debug!("不存在缓存，开始下载 {url}");
    download_release_file_with_layout(layout, &url, &download_file, &file_name, |p, _d| {
        progress(p);
    })?;
    tracing::debug!("已下载： {}", download_file.display());
    Ok(download_file)
}

fn merge_lite_tar_gz(
    layout: &Layout,
    profile: &str,
    lite_package: &Path,
    output_file: &Path,
) -> Result<(), String> {
    let temp_dir = layout
        .download_temp_dir()
        .join(format!("tar-merge-{}", now_ms()));
    let _ = std::fs::remove_dir_all(&temp_dir);
    tracing::info!("解压: {} -> {}", lite_package.display(), temp_dir.display());
    extract_tar_gz(lite_package, &temp_dir)?;
    let root = find_update_root(&temp_dir)?;
    if !profile.is_empty() {
        tracing::info!("内置配置文件：{profile}");
        let cfg = ConfigService::new(layout);
        let tmp_copy = cfg.share_config_path(profile).map_err(|e| e.to_string())?;
        let target = root.join("config").join(profile);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        tracing::info!("复制: {}  ->  {}", tmp_copy.display(), target.display());
        std::fs::copy(&tmp_copy, &target).map_err(|e| e.to_string())?;
    } else {
        tracing::info!("未指定profile，不内置配置文件");
    }
    tracing::info!("开始打包: {}", output_file.display());
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(&temp_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        entries.push(entry.file_name());
    }
    if entries.is_empty() {
        return Err("empty update package".to_string());
    }
    if let Some(parent) = output_file.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut cmd = eui_process::command::hidden_command(Path::new("tar"));
    cmd.arg("-czf").arg(output_file).arg("-C").arg(&temp_dir);
    for entry in &entries {
        cmd.arg(entry);
    }
    let status = cmd.status().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&temp_dir);
    if status.success() {
        Ok(())
    } else {
        Err(format!("pack {} failed", output_file.display()))
    }
}

fn merge_lite_package(
    layout: &Layout,
    profile: &str,
    lite_package: &Path,
    output_file: &Path,
) -> Result<(), String> {
    let unzip_temp_dir = layout
        .download_temp_dir()
        .join(format!("{}", now_ms() / 1000));
    let _ = std::fs::remove_dir_all(&unzip_temp_dir);
    tracing::info!(
        "解压: {} -> {}",
        lite_package.display(),
        unzip_temp_dir.display()
    );
    zip::extract_zip(lite_package, &unzip_temp_dir).map_err(|e| e.to_string())?;
    if !profile.is_empty() {
        tracing::info!("内置配置文件：{profile}");
        let cfg = ConfigService::new(layout);
        let tmp_copy = cfg.share_config_path(profile).map_err(|e| e.to_string())?;
        let target = unzip_temp_dir
            .join("EasyTier-EUI")
            .join("config")
            .join(profile);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        tracing::info!("复制: {}  ->  {}", tmp_copy.display(), target.display());
        std::fs::copy(&tmp_copy, &target).map_err(|e| e.to_string())?;
    } else {
        tracing::info!("未指定profile，不内置配置文件");
    }
    tracing::info!("开始打包: {}", output_file.display());
    let entries = zip::collect_files(&unzip_temp_dir);
    zip::write_zip_deflated(output_file, &entries).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&unzip_temp_dir);
    Ok(())
}

fn extract_tar_gz(archive: &Path, dest: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let status = eui_process::command::hidden_command(Path::new("tar"))
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(dest)
        .status()
        .map_err(|e| e.to_string())?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("extract {} failed", archive.display()))
    }
}

pub(crate) fn copy_tree(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_tree(&from, &to)?;
        } else {
            std::fs::copy(&from, &to).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

pub(crate) fn py_list_str(items: &[&str]) -> String {
    let inner: Vec<String> = items.iter().map(|s| format!("'{s}'")).collect();
    format!("[{}]", inner.join(", "))
}

fn file_name_str(path: &Path) -> Option<String> {
    path.file_name().map(|s| s.to_string_lossy().to_string())
}

fn bool_param(params: &Value, key: &str, default: bool) -> bool {
    match params.get(key) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.eq_ignore_ascii_case("true"),
        _ => default,
    }
}

fn read_json(path: &Path) -> Option<Value> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!("读取本地缓存失败, 忽略缓存文件 {}: {e}", path.display());
            }
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            tracing::warn!("解析本地缓存失败, 忽略缓存文件 {}: {e}", path.display());
            None
        }
    }
}

fn write_pretty_json(path: &Path, value: &Value) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let text = serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string());
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_str_matches_python_repr() {
        assert_eq!(py_list_str(&["windows", "linux"]), "['windows', 'linux']");
    }

    #[test]
    fn cache_only_returns_stale_cache_without_refresh() {
        let dir = std::env::temp_dir().join(format!(
            "eui-et-eui-refresh-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        std::fs::create_dir_all(dir.join("data")).unwrap();
        let layout = Layout::new(&dir);
        std::fs::write(
            layout.eui_release_file(),
            serde_json::to_vec(&json!({
                "update_time": 1,
                "stars": 10,
                "total_download": 20,
                "latest_release": {"version": "v1.0.0", "assets": {}},
                "latest_prerelease": {}
            }))
            .unwrap(),
        )
        .unwrap();
        let svc = EtEuiService::new(&layout);
        let info = svc.get_release_info(&json!({"refresh": false, "no_assets": true}));
        assert_eq!(info["update_time"], json!(1));
        assert_eq!(info["latest_release"]["version"], json!("v1.0.0"));
        assert!(info["latest_release"].get("assets").is_none());
        let stars = svc.get_repo_stars(&json!({"refresh": false}));
        assert_eq!(stars["stars"], json!(10));
        assert_eq!(stars["update_time"], json!(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn strip_assets_preserves_other_fields() {
        let mut v = json!({
            "latest_release": {"version": "1.0.0", "assets": {"a": {}}},
            "latest_prerelease": {},
        });
        v = strip_if_needed(v, true);
        assert_eq!(v["latest_release"]["version"], "1.0.0");
        assert!(v["latest_release"].get("assets").is_none());
    }

    #[test]
    fn release_asset_keys_cover_current_artifacts() {
        let ver = "2.7.020701-957009";
        let keys = release_asset_keys(
            &format!("EasyTier-EUI-linux-headless-x86_64-{ver}.tar.gz"),
            ver,
        );
        assert!(keys.contains(&"linux-headless-x86_64".to_string()));
        assert!(keys.contains(&"linux-musl-x86_64".to_string()));
        let keys = release_asset_keys(&format!("EasyTier-EUI-linux-x86_64-{ver}.tar.gz"), ver);
        assert!(keys.contains(&"linux-x86_64".to_string()));
        let keys = release_asset_keys(&format!("EasyTier-EUI-linux-aarch64-{ver}.tar.gz"), ver);
        assert!(keys.contains(&"linux-aarch64".to_string()));
        let keys = release_asset_keys(&format!("EasyTier-EUI-linux-riscv64-{ver}.tar.gz"), ver);
        assert!(keys.contains(&"linux-riscv64".to_string()));
        // Historical glibc artifact names keep mapping to the generic linux key.
        let keys = release_asset_keys(
            &format!("EasyTier-EUI-linux-glibc-aarch64-{ver}.tar.gz"),
            ver,
        );
        assert!(keys.contains(&"linux-aarch64".to_string()));
        let keys = release_asset_keys(&format!("EasyTier-EUI-windows-x86_64-{ver}.zip"), ver);
        assert!(keys.contains(&"windows-x86_64".to_string()));
        let keys = release_asset_keys(&format!("EasyTier-EUI-macos-arm64-{ver}.zip"), ver);
        assert!(keys.contains(&"macos-aarch64".to_string()));
        let keys = release_asset_keys(&format!("EasyTier-EUI-macos-x64-{ver}.zip"), ver);
        assert!(keys.contains(&"macos-x86_64".to_string()));
        let keys = release_asset_keys(&format!("EasyTier-EUI-fnos-x86_64-{ver}.fpk"), ver);
        assert!(keys.contains(&"fnos-x86_64".to_string()));
        let keys = release_asset_keys(&format!("EasyTier-EUI-android-aarch64-{ver}.apk"), ver);
        assert!(keys.contains(&"android-aarch64".to_string()));
    }

    #[test]
    fn self_update_asset_keys_match_platforms() {
        assert_eq!(
            self_update_asset_keys_for("windows", "desktop", "x86_64", false),
            vec!["windows-x86_64"]
        );
        assert!(self_update_asset_keys_for("windows", "headless", "x86_64", false).is_empty());
        assert_eq!(
            self_update_asset_keys_for("macos", "desktop", "aarch64", false),
            vec!["macos-aarch64"]
        );
        assert_eq!(
            self_update_asset_keys_for("macos", "desktop", "x86_64", false),
            vec!["macos-x86_64"]
        );
        assert!(self_update_asset_keys_for("macos", "headless", "aarch64", false).is_empty());
        assert_eq!(
            self_update_asset_keys_for("linux", "desktop", "x86_64", false),
            vec!["linux-x86_64"]
        );
        assert_eq!(
            self_update_asset_keys_for("linux", "desktop", "aarch64", false),
            vec!["linux-aarch64"]
        );
        assert_eq!(
            self_update_asset_keys_for("linux", "desktop", "riscv64", false),
            vec!["linux-riscv64"]
        );
        assert_eq!(
            self_update_asset_keys_for("linux", "headless", "x86_64", false),
            vec!["linux-headless-x86_64", "linux-musl-x86_64"]
        );
        assert_eq!(
            self_update_asset_keys_for("linux", "headless", "aarch64", false),
            vec!["linux-headless-aarch64", "linux-musl-aarch64"]
        );
        assert_eq!(
            self_update_asset_keys_for("linux", "headless", "x86_64", true),
            vec!["fnos-x86_64"]
        );
        assert_eq!(
            self_update_asset_keys_for("android", "headless", "aarch64", false),
            vec!["android-aarch64"]
        );
    }

    #[test]
    fn macos_upgrade_script_replaces_bundle_and_rolls_back() {
        let script = macos_upgrade_script(
            Path::new("/Applications/EasyTier-EUI.app"),
            Path::new("/Applications/.eui-update-1/EasyTier-EUI.app"),
            Path::new("/Applications/.eui-update-1"),
            "EasyTier-EUI",
            Path::new("/Users/demo/Library/Application Support/EasyTier-EUI/logs/app.log"),
        );
        assert!(script.contains("OLD_APP='/Applications/EasyTier-EUI.app'"));
        assert!(script.contains("NEW_APP='/Applications/.eui-update-1/EasyTier-EUI.app'"));
        assert!(script.contains("codesign --verify --deep --strict"));
        assert!(script.contains("mv \"$OLD_APP\" \"$BACKUP\""));
        assert!(script.contains("rolling back"));
        assert!(script.contains("rm -f -- \"$0\""));
        assert!(script.contains("open -n \"$OLD_APP\""));
    }

    #[test]
    fn windows_update_root_and_exe_resolution() {
        let dir = std::env::temp_dir().join(format!(
            "eui-update-root-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let legacy = dir.join("EasyTier-EUI");
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(legacy.join("eui-desktop.exe"), b"new").unwrap();
        assert_eq!(find_update_root(&dir).unwrap(), legacy);
        assert_eq!(
            find_update_exe(
                &legacy,
                "eui-desktop.exe",
                &["eui-desktop.exe", "eui.exe", "EasyTier-EUI.exe"]
            )
            .unwrap(),
            legacy.join("eui-desktop.exe")
        );
        assert_eq!(
            find_update_exe(
                &legacy,
                "EasyTier-EUI.exe",
                &["eui-desktop.exe", "eui.exe", "EasyTier-EUI.exe"]
            )
            .unwrap(),
            legacy.join("eui-desktop.exe")
        );

        let single = dir.join("single");
        let linux_pkg = single.join("EasyTier-EUI-linux-headless-aarch64-2.7.020701-957009");
        std::fs::create_dir_all(&linux_pkg).unwrap();
        std::fs::write(linux_pkg.join("eui"), b"new").unwrap();
        assert_eq!(find_update_root(&single).unwrap(), linux_pkg);
        assert_eq!(
            find_update_exe(&linux_pkg, "eui", &["eui-desktop", "eui", "EasyTier-EUI"]).unwrap(),
            linux_pkg.join("eui")
        );

        let desktop = dir.join("desktop").join("EasyTier-EUI");
        std::fs::create_dir_all(&desktop).unwrap();
        std::fs::write(desktop.join("eui-desktop"), b"new").unwrap();
        assert_eq!(
            find_update_exe(
                &desktop,
                "eui-desktop",
                &["eui-desktop", "eui", "EasyTier-EUI"]
            )
            .unwrap(),
            desktop.join("eui-desktop")
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn windows_upgrade_script_contains_target_and_restart_args() {
        let script = windows_upgrade_script(
            Path::new(r"C:\Users\demo\AppData\Local\EasyTier-EUI"),
            "eui-desktop.exe",
            "",
        );
        assert!(script.contains(r#"set "APP_DIR=C:\Users\demo\AppData\Local\EasyTier-EUI""#));
        assert!(script.contains(r#"set "EXE_NAME=eui-desktop.exe""#));
        assert!(script.contains("taskkill /f /im"));
        assert!(script.contains(r#"start "" /D "%APP_DIR%" "%APP_DIR%\%EXE_NAME%""#));
        assert!(script.contains(r#"xcopy /E /I /Y /Q "%UPDATE_DIR%\core" "%APP_DIR%\core\" >nul"#));
        assert!(script.contains(
            r#"move /y "%UPDATE_DIR%\eui-boot-agent.exe" "%APP_DIR%\eui-boot-agent.exe""#
        ));
        let headless = windows_upgrade_script(Path::new(r"C:\eui"), "eui.exe", "serve");
        assert!(headless.contains(r#"set "RESTART_ARGS=serve""#));
        assert_eq!(windows_restart_args("eui.exe"), "serve");
        assert_eq!(windows_restart_args("eui-desktop.exe"), "");
    }

    #[test]
    fn unix_upgrade_script_contains_target_and_restart_args() {
        let script = unix_upgrade_script(Path::new("/opt/easytier-eui"), "eui", "serve");
        assert!(script.contains("APP_DIR='/opt/easytier-eui'"));
        assert!(script.contains("EXE_NAME='eui'"));
        assert!(script.contains("RESTART_ARGS='serve'"));
        assert!(script.contains("pgrep -x \"$EXE_NAME\""));
        assert!(script.contains("pkill -9 -x \"$EXE_NAME\""));
        assert!(script.contains("nohup \"./$EXE_NAME\" $RESTART_ARGS"));
        assert!(script.contains("$UPDATE_DIR/core"));
        assert!(script.contains("cp -f \"$f\" \"$APP_DIR/core/\""));
        assert!(script.contains("if [ -f \"$UPDATE_DIR/eui-boot-agent\" ]; then"));
        assert!(script.contains("mv -f \"$UPDATE_DIR/eui-boot-agent\" \"$APP_DIR/eui-boot-agent\""));
        assert!(script.contains("chmod +x \"$APP_DIR/eui-boot-agent\""));
        let desktop = unix_upgrade_script(Path::new("/opt/EasyTier-EUI"), "eui-desktop", "");
        assert!(desktop.contains("EXE_NAME='eui-desktop'"));
        assert!(desktop.contains("RESTART_ARGS=''"));
        assert!(desktop.contains("chmod +x \"$APP_DIR/core/easytier-core\""));
        assert_eq!(shell_single_quote("a'b"), "'a'\\''b'");
    }

    #[test]
    fn fnos_rust_update_copies_bin_and_ui_only() {
        let dir = std::env::temp_dir().join(format!(
            "eui-fnos-update-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let app_dir = dir.join("app");
        let app_root = dir.join("target");
        for (sub, file) in [
            ("bin", "eui"),
            ("bin", "easytier-core"),
            ("ui", "index.cgi"),
        ] {
            let d = app_dir.join(sub);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join(file), b"new").unwrap();
        }
        apply_rust_fn_os_update(&app_dir, &app_root).unwrap();
        assert_eq!(
            std::fs::read_to_string(app_root.join("bin/eui")).unwrap(),
            "new"
        );
        assert!(app_root.join("bin/easytier-core").is_file());
        assert!(app_root.join("ui/index.cgi").is_file());
        assert!(!app_root.join("frontend").exists());
        assert!(!app_root.join("backend").exists());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            for rel in ["bin/eui", "bin/easytier-core", "ui/index.cgi"] {
                let mode = std::fs::metadata(app_root.join(rel))
                    .unwrap()
                    .permissions()
                    .mode();
                assert_eq!(mode & 0o111, 0o111, "missing execute bits: {rel}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn docker_upgrade_script_uses_sentinel_and_supervisor_restart() {
        let script = docker_upgrade_script(Path::new("/app"), "eui", 42);
        assert!(script.contains("APP_DIR='/app'"));
        assert!(script.contains("EXE_NAME='eui'"));
        assert!(script.contains("SERVER_PID=42"));
        assert!(script.contains("RESTART_FLAG=\"$APP_DIR/.eui-update-restart\""));
        assert!(script.contains("touch \"$RESTART_FLAG\""));
        assert!(script.contains("kill -TERM \"$SERVER_PID\""));
        assert!(script.contains("mv -f \"$UPDATE_DIR/$EXE_NAME\" \"$APP_DIR/$EXE_NAME\""));
        assert!(!script.contains("nohup"));
    }

    #[test]
    fn openwrt_release_parsing_and_arch_normalization() {
        let (release, arch) = parse_openwrt_release(
            "DISTRIB_ID='OpenWrt'\nDISTRIB_RELEASE='24.10.8'\nDISTRIB_ARCH='mips_24kc'\n",
        );
        assert_eq!(release.as_deref(), Some("24.10.8"));
        assert_eq!(arch.as_deref(), Some("mips_24kc"));
        assert_eq!(
            openwrt_series_from_release("24.10.8").as_deref(),
            Some("24.10")
        );
        assert_eq!(
            openwrt_series_from_release("25.12.7").as_deref(),
            Some("25.12")
        );
        assert_eq!(
            normalize_openwrt_arch("aarch64_cortex-a53"),
            "aarch64_generic"
        );
        assert_eq!(normalize_openwrt_arch("mipsel_24kc"), "mipsel_24kc");
        assert_eq!(normalize_openwrt_arch("x86_64"), "x86_64");
    }
}
