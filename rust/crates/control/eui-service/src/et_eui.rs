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
use crate::et_core::now_ms;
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
        let refresh = bool_param(params, "refresh", false);
        let release_file = self.layout.eui_release_file();
        let cached = read_json(&release_file);
        let now = now_ms();

        if let Some(info) = &cached {
            let diff = now
                - info
                    .get("update_time")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
            if !refresh {
                if diff < RELEASE_CACHE_TTL_MS {
                    return strip_if_needed(info.clone(), no_assets);
                }
                spawn_bg_refresh(self.layout.clone());
                return strip_if_needed(info.clone(), no_assets);
            }
        }

        if !refresh {
            spawn_bg_refresh(self.layout.clone());
            return empty_release_info();
        }

        let _guard = RELEASE_REFRESH_LOCK.lock();
        let info = refresh_release_cache(&self.layout);
        strip_if_needed(info, no_assets)
    }

    pub fn get_repo_stars(&self) -> Value {
        let info = self.get_release_info(&json!({ "no_assets": "true" }));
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
pub fn cached_release_info(layout: &Layout) -> Value {
    EtEuiService::new(layout).get_release_info(&json!({ "refresh": "false", "no_assets": "true" }))
}

/// For `settings.sys_info` `keys=repo_stars`.
pub fn cached_repo_stars(layout: &Layout) -> Value {
    EtEuiService::new(layout).get_repo_stars()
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
            return c.clone();
        }
    }
    if fetched.get("stars").and_then(|v| v.as_i64()).unwrap_or(0) == 0 {
        if let Some(stars) = cached
            .as_ref()
            .and_then(|c| c.get("stars"))
            .filter(|s| s.as_i64().map(|n| n != 0).unwrap_or(false))
        {
            if let Some(obj) = fetched.as_object_mut() {
                obj.insert("stars".into(), stars.clone());
            }
        }
    }
    let _ = write_pretty_json(&cache_file, &fetched);
    fetched
}

fn fetch_release_info(layout: &Layout) -> Option<Value> {
    let mut release_info = empty_release_info();
    if let Some(obj) = release_info.as_object_mut() {
        obj.insert("update_time".into(), json!(now_ms()));
    }
    if let Ok(repo) = get_api_with_layout(layout, EUI_REPO_API) {
        if let Some(stars) = repo.get("stargazers_count").and_then(|v| v.as_i64()) {
            if let Some(obj) = release_info.as_object_mut() {
                obj.insert("stars".into(), json!(stars));
            }
        }
    }

    let releases = get_api_with_layout(layout, EUI_RELEASES_API).ok()?;
    let arr = releases.as_array()?;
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
                let platform_arch = filename
                    .replace("EasyTier-EUI-", "")
                    .replace(&format!("-{ver}"), "")
                    .replace(".zip", "")
                    .replace(".fpk", "")
                    .replace(".apk", "");
                assets.insert(
                    platform_arch,
                    json!({
                        "download_url": asset.get("browser_download_url").cloned().unwrap_or(Value::Null),
                        "download_count": count,
                    }),
                );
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
    if let Some(obj) = release_info.as_object_mut() {
        obj.insert("total_download".into(), json!(total_download));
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
        let backend_path = app_root.join("backend");
        let frontend_path = app_root.join("frontend");
        task.update_progress(85, Some(&message(lang, "update.updating_backend", &[])));
        copy_tree(&app_dir.join("backend"), &backend_path)?;
        task.update_progress(92, Some(&message(lang, "update.updating_frontend", &[])));
        copy_tree(&app_dir.join("frontend"), &frontend_path)?;
        task.update_progress(97, Some(&message(lang, "update.installing_deps", &[])));
        let pip = backend_path.join(".venv").join("bin").join("pip");
        let wheels = backend_path.join("wheels");
        let reqs = backend_path.join("requirements-base.txt");
        let _ = eui_process::command::run_cmd(
            &pip.to_string_lossy(),
            &[
                "install",
                "--no-index",
                &format!("--find-links={}", wheels.to_string_lossy()),
                "-r",
                &reqs.to_string_lossy(),
            ],
        );
        task.set_completed(Some(&message(
            lang,
            "update.update_completed",
            &[("ver_tag", ver_tag)],
        )));
        Ok(())
    } else if eui_platform::env::is_android() {
        task.update_progress(78, Some(&message(lang, "update.extracting", &[])));
        task.set_file_path(&download_file.to_string_lossy());
        task.set_completed(Some(&message(lang, "update.completed", &[])));
        Ok(())
    } else {
        task.update_progress(78, Some(&message(lang, "update.extracting", &[])));
        zip::extract_zip(&download_file, &extract_dir).map_err(|e| e.to_string())?;

        task.update_progress(90, Some(&message(lang, "update.copying_files", &[])));
        let app_path = layout
            .core_dir()
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| layout.base().to_path_buf());
        #[cfg(windows)]
        {
            let app_root = find_windows_update_root(&extract_dir)?;
            let current_exe = current_exe_name();
            let update_exe = find_windows_update_exe(&app_root, &current_exe)?;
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

            task.update_progress(
                97,
                Some(&message(lang, "update.starting_upgrade_script", &[])),
            );
            let mut cmd = std::process::Command::new("cmd");
            cmd.args(["/C"])
                .arg(&script_path)
                .current_dir(&app_path)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null());
            // Strip CGI/CGI-like env vars (aligned with `_clean_env_for_upgrade`).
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
            cmd.spawn().map_err(|e| e.to_string())?;
            task.set_completed(Some(&message(lang, "update.completed", &[])));
            // Exit after the progress file is flushed so upgrade.bat can replace
            // the running executable and start the new version.
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_millis(1200));
                std::process::exit(0);
            });
            Ok(())
        }
        #[cfg(not(windows))]
        {
            copy_tree(&extract_dir.join("EasyTier-EUI"), &app_path.join("_update"))?;
            let upgrade_script = layout.upgrade_script_path();
            if upgrade_script.exists() {
                let script_name =
                    file_name_str(&upgrade_script).unwrap_or_else(|| "upgrade.sh".into());
                let persistent = app_path.join(&script_name);
                std::fs::create_dir_all(&app_path).map_err(|e| e.to_string())?;
                std::fs::copy(&upgrade_script, &persistent).map_err(|e| e.to_string())?;

                task.update_progress(
                    97,
                    Some(&message(lang, "update.starting_upgrade_script", &[])),
                );
                let mut cmd = std::process::Command::new("sh");
                cmd.arg(&persistent);
                cmd.arg(&app_path)
                    .current_dir(&app_path)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null());
                // Strip PyInstaller/CGI env vars (aligned with `_clean_env_for_upgrade`).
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
                cmd.spawn().map_err(|e| e.to_string())?;
            }
            task.set_completed(Some(&message(lang, "update.completed", &[])));
            Ok(())
        }
    }
}

fn current_exe_name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| file_name_str(&p))
        .unwrap_or_else(|| "eui.exe".to_string())
}

fn self_update_asset_keys_for(
    os: &str,
    exe_name: &str,
    sys_name: &str,
    arch_name: &str,
) -> Vec<String> {
    if os == "windows" {
        if exe_name.eq_ignore_ascii_case("eui.exe") {
            vec![
                format!("windows-headless-{arch_name}"),
                format!(
                    "eui-windows-{}",
                    if arch_name == "x86_64" {
                        "x64"
                    } else {
                        arch_name
                    }
                ),
                format!("windows-{arch_name}"),
            ]
        } else {
            vec![format!("windows-{arch_name}")]
        }
    } else {
        vec![format!("{sys_name}-{arch_name}")]
    }
}

#[cfg(any(windows, test))]
fn find_windows_update_root(extract_dir: &Path) -> Result<PathBuf, String> {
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

#[cfg(any(windows, test))]
fn find_windows_update_exe(root: &Path, current_exe: &str) -> Result<PathBuf, String> {
    let direct = root.join(current_exe);
    if direct.is_file() {
        return Ok(direct);
    }
    for name in ["eui-desktop.exe", "eui.exe", "EasyTier-EUI.exe"] {
        let candidate = root.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!("更新包中未找到可执行文件（期望 {current_exe}）"))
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
    let mut sys_name = if eui_platform::env::is_android() {
        "android".to_string()
    } else if cfg!(target_os = "windows") {
        "windows".into()
    } else if cfg!(target_os = "macos") {
        "macos".into()
    } else {
        "linux".into()
    };
    let arch_name = match std::env::consts::ARCH {
        "x86_64" | "amd64" => "x86_64",
        "x86" => "x86",
        "aarch64" => "aarch64",
        "riscv64" => "riscv64",
        "arm" => "armv7",
        other => other,
    };
    if eui_platform::env::is_fn_system() {
        sys_name = "fnos".into();
    }
    if eui_platform::env::is_musl() {
        sys_name = format!("{sys_name}-musl");
    }
    let svc = EtEuiService::new(layout);
    let info = svc.get_release_info(&json!({ "refresh": "true" }));
    let key = if is_release {
        "latest_release"
    } else {
        "latest_prerelease"
    };
    let assets = info.get(key).and_then(|v| v.get("assets"));
    let keys = self_update_asset_keys_for(
        std::env::consts::OS,
        &current_exe_name(),
        &sys_name,
        arch_name,
    );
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

fn do_download_eui(
    layout: &Layout,
    task: &DownloadTask,
    platform: &str,
    arch: &str,
    profile: &str,
    lang: Lang,
) -> Result<(), String> {
    task.update_progress(5, Some(&message(lang, "download.fetching_version", &[])));
    let info = EtEuiService::new(layout).get_release_info(&json!({ "refresh": "false" }));
    let latest = info.get("latest_release");
    let version = latest
        .and_then(|v| v.get("version"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let asset_key = format!("{platform}-{arch}");
    let download_url = latest
        .and_then(|v| v.get("assets"))
        .and_then(|a| a.get(&asset_key))
        .and_then(|a| a.get("download_url"))
        .and_then(|u| u.as_str())
        .unwrap_or("")
        .to_string();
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

    if platform == "fnos" || platform == "android" {
        task.update_progress(95, Some(&message(lang, "download.preparing", &[])));
        let name = file_name_str(&download_file).unwrap_or_default();
        task.set_completed(&download_file.to_string_lossy(), &name);
        return Ok(());
    }

    task.update_progress(90, Some(&message(lang, "download.merging_package", &[])));
    let name = file_name_str(&download_file).unwrap_or_default();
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
    let platforms = ["windows", "linux", "linux-musl", "macos", "fnos", "android"];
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
    let mut file_name = format!("EasyTier-EUI-{platform}-{arch}-{version}.zip");
    if platform == "fnos" {
        file_name = file_name.replace(".zip", ".fpk");
    } else if platform == "android" {
        file_name = file_name.replace(".zip", ".apk");
    }
    let download_file = layout.download_dir().join(&file_name);
    if download_file.exists() {
        return Ok(download_file);
    }
    let url = if download_url.is_empty() {
        format!("https://github.com/710850609/EasyTier-EUI/releases/download/{version}/{file_name}")
    } else {
        download_url.to_string()
    };
    download_release_file_with_layout(layout, &url, &download_file, &file_name, |p, _d| {
        progress(p);
    })?;
    Ok(download_file)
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
    zip::extract_zip(lite_package, &unzip_temp_dir).map_err(|e| e.to_string())?;
    if !profile.is_empty() {
        let cfg = ConfigService::new(layout);
        let tmp_copy = cfg.share_config_path(profile).map_err(|e| e.to_string())?;
        let target = unzip_temp_dir
            .join("EasyTier-EUI")
            .join("config")
            .join(profile);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&tmp_copy, &target).map_err(|e| e.to_string())?;
    }
    let entries = zip::collect_files(&unzip_temp_dir);
    zip::write_zip_deflated(output_file, &entries).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&unzip_temp_dir);
    Ok(())
}

fn extract_tar_gz(archive: &Path, dest: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dest).map_err(|e| e.to_string())?;
    let status = std::process::Command::new("tar")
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
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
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
    fn self_update_asset_keys_match_windows_desktop_and_headless() {
        assert_eq!(
            self_update_asset_keys_for("windows", "eui-desktop.exe", "windows", "x86_64"),
            vec!["windows-x86_64"]
        );
        assert_eq!(
            self_update_asset_keys_for("windows", "EasyTier-EUI.exe", "windows", "x86_64"),
            vec!["windows-x86_64"]
        );
        assert_eq!(
            self_update_asset_keys_for("windows", "eui.exe", "windows", "x86_64"),
            vec![
                "windows-headless-x86_64",
                "eui-windows-x64",
                "windows-x86_64"
            ]
        );
        assert_eq!(
            self_update_asset_keys_for("linux", "eui", "linux-musl", "aarch64"),
            vec!["linux-musl-aarch64"]
        );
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
        assert_eq!(find_windows_update_root(&dir).unwrap(), legacy);
        assert_eq!(
            find_windows_update_exe(&legacy, "eui-desktop.exe").unwrap(),
            legacy.join("eui-desktop.exe")
        );
        assert_eq!(
            find_windows_update_exe(&legacy, "EasyTier-EUI.exe").unwrap(),
            legacy.join("eui-desktop.exe")
        );

        let single = dir.join("single");
        let headless = single.join("eui-windows-x64");
        std::fs::create_dir_all(&headless).unwrap();
        std::fs::write(headless.join("eui.exe"), b"new").unwrap();
        assert_eq!(find_windows_update_root(&single).unwrap(), headless);
        assert_eq!(
            find_windows_update_exe(&headless, "eui.exe").unwrap(),
            headless.join("eui.exe")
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
        let headless = windows_upgrade_script(Path::new(r"C:\eui"), "eui.exe", "serve");
        assert!(headless.contains(r#"set "RESTART_ARGS=serve""#));
        assert_eq!(windows_restart_args("eui.exe"), "serve");
        assert_eq!(windows_restart_args("eui-desktop.exe"), "");
    }
}
