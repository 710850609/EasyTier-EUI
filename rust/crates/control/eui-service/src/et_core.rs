//! 内核版本与安装服务（对齐 `backend/actions/et_core.py`）。

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use eui_config::settings::AppSettings;
use eui_config::Layout;
use eui_domain::InstanceId;
use eui_et::CoreBackend;
use eui_et::EtFacade;
use eui_http::dispatcher::{ApiError, Lang};
use serde_json::{json, Map, Value};

use crate::download::{self, InstallCoreTask};
use crate::i18n::message;
use crate::service::InstanceService;
use crate::zip;

const ET_RELEASE_CACHE_TTL_MS: i64 = 1000 * 60 * 3;
const ET_RELEASES_API: &str =
    "https://api.github.com/repos/EasyTier/EasyTier/releases?per_page=100";

static ET_RELEASE_REFRESH_LOCK: Mutex<()> = Mutex::new(());

/// `refresh` 参数三态：缺省按 TTL 自动控制，`true` 强制刷新，`false` 仅读缓存（无缓存才请求）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RefreshMode {
    Auto,
    Force,
    CacheOnly,
}

pub(crate) fn refresh_mode(params: &Value) -> RefreshMode {
    match params.get("refresh") {
        Some(Value::Bool(true)) => RefreshMode::Force,
        Some(Value::Bool(false)) => RefreshMode::CacheOnly,
        Some(Value::String(s)) => {
            let s = s.trim();
            if s.eq_ignore_ascii_case("true") || s == "1" {
                RefreshMode::Force
            } else if s.eq_ignore_ascii_case("false") || s == "0" {
                RefreshMode::CacheOnly
            } else {
                RefreshMode::Auto
            }
        }
        Some(Value::Number(n)) => match n.as_i64() {
            Some(0) => RefreshMode::CacheOnly,
            Some(_) => RefreshMode::Force,
            None => RefreshMode::Auto,
        },
        _ => RefreshMode::Auto,
    }
}

pub struct EtCoreService {
    layout: Layout,
    facade: Arc<EtFacade>,
}

impl EtCoreService {
    pub fn new(layout: &Layout, facade: &Arc<EtFacade>) -> Self {
        Self {
            layout: layout.clone(),
            facade: facade.clone(),
        }
    }

    pub fn get_release_info(&self, params: &Value) -> Value {
        let mode = refresh_mode(params);
        let release_file = self.layout.et_release_file();
        let release_info = read_json(&release_file);
        let now = now_ms();
        if let Some(info) = &release_info {
            match mode {
                RefreshMode::CacheOnly => return info.clone(),
                RefreshMode::Auto => {
                    let cur_diff = now
                        - info
                            .get("update_time")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0);
                    if cur_diff < ET_RELEASE_CACHE_TTL_MS {
                        tracing::info!(
                            "上次刷新时间距离当前时间仅隔 {cur_diff} ms, 直接返回上次刷新结果"
                        );
                        return info.clone();
                    }
                    tracing::info!("内核 release 缓存已过期 {cur_diff} ms, 同步刷新");
                }
                RefreshMode::Force => {}
            }
        }

        if release_info.is_none() && mode == RefreshMode::Auto {
            tracing::info!("内核 release 缓存不存在, 返回空数据并后台刷新");
            let layout = self.layout.clone();
            std::thread::spawn(move || {
                if let Ok(_guard) = ET_RELEASE_REFRESH_LOCK.try_lock() {
                    let _ = refresh_et_release_cache(&layout);
                }
            });
            return empty_et_release_info();
        }

        let _guard = ET_RELEASE_REFRESH_LOCK.lock();
        if mode != RefreshMode::Force {
            if let Some(info) = read_json(&release_file) {
                match mode {
                    RefreshMode::CacheOnly => return info,
                    RefreshMode::Auto => {
                        let cur_diff = now_ms()
                            - info
                                .get("update_time")
                                .and_then(|v| v.as_i64())
                                .unwrap_or(0);
                        if cur_diff < ET_RELEASE_CACHE_TTL_MS {
                            return info;
                        }
                    }
                    RefreshMode::Force => {}
                }
            }
        }
        refresh_et_release_cache(&self.layout)
    }

    pub fn version_list(&self, params: &Value) -> Value {
        let mut info = self.get_release_info(params);
        if let Some(versions) = info.get_mut("versions").and_then(|v| v.as_array_mut()) {
            for ver in versions {
                if let Some(obj) = ver.as_object_mut() {
                    obj.remove("assets");
                    obj.remove("changelog");
                }
            }
        }
        info
    }

    pub fn version_changelog(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let select_ver = not_empty_str(params, "version")
            .ok_or_else(|| ApiError::biz(message(lang, "validate.version_required", &[])))?;
        let info = self.get_release_info(&json!({}));
        let mut changelog = Value::String(String::new());
        if let Some(versions) = info.get("versions").and_then(|v| v.as_array()) {
            for ver in versions {
                if ver.get("version").and_then(|v| v.as_str()) == Some(select_ver.as_str()) {
                    changelog = ver.get("changelog").cloned().unwrap_or(Value::Null);
                    break;
                }
            }
        }
        Ok(changelog)
    }

    pub fn install(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let version = params
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if version.is_empty() {
            return Err(ApiError::biz(message(lang, "download.id_required", &[])));
        }
        let arch = get_arch();
        let platform = core_platform();

        let task = Arc::new(InstallCoreTask::new(&self.layout, lang));
        task.update_progress(0, Some(&message(lang, "download.preparing", &[])));
        let facade = self.facade.clone();
        let layout = self.layout.clone();
        let install_id = task.install_id();
        task.start(move |t, lang| {
            if let Err(err) = do_install(&layout, &facade, t, &version, &arch, &platform, lang) {
                t.set_error(&err);
            }
        });
        Ok(json!({ "install_id": install_id }))
    }

    pub fn get_install_progress(&self, params: &Value, lang: Lang) -> Result<Value, ApiError> {
        let id = str_param(params, "install_id").unwrap_or_default();
        if id.is_empty() {
            return Err(ApiError::biz(message(lang, "download.id_required", &[])));
        }
        match download::install_core_state(&self.layout, id) {
            Ok(Some(state)) => Ok(download::install_core_state_to_json(&state)),
            Ok(None) => Err(ApiError::biz(message(lang, "download.task_not_found", &[]))),
            Err(_) => Err(ApiError::biz(message(lang, "download.task_not_found", &[]))),
        }
    }
}

fn refresh_et_release_cache(layout: &Layout) -> Value {
    let release_file = layout.et_release_file();
    let has_versions = |v: &Value| {
        v.get("versions")
            .and_then(|x| x.as_array())
            .map(|a| !a.is_empty())
            .unwrap_or(false)
    };
    let cached = read_json(&release_file);
    let fetched = match fetch_et_release_info(layout) {
        Some(info) => info,
        None => {
            if let Some(c) = cached.as_ref().filter(|c| has_versions(c)) {
                tracing::info!("沿用磁盘旧缓存，避免覆盖有效数据");
                return c.clone();
            }
            return empty_et_release_info();
        }
    };
    if !has_versions(&fetched) {
        if let Some(c) = cached.as_ref().filter(|c| has_versions(c)) {
            tracing::warn!("本次获取结果为空，保留磁盘旧缓存");
            return c.clone();
        }
    }
    if let Err(e) = write_pretty_json(&release_file, &fetched) {
        tracing::warn!("写入内核 release 缓存失败: {e}");
    }
    fetched
}

fn fetch_et_release_info(layout: &Layout) -> Option<Value> {
    let releases = match download::get_api_with_layout(layout, ET_RELEASES_API) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("获取内核 GitHub release 信息失败: {e}");
            return None;
        }
    };
    let arr = releases.as_array()?;
    let mut total_download: i64 = 0;
    let mut versions: Vec<Value> = Vec::new();
    for item in arr {
        let mut item_download: i64 = 0;
        let mut assets = Map::new();
        let ver = item
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let mut info = json!({
            "version": ver,
            "prerelease": item.get("prerelease").and_then(|v| v.as_bool()).unwrap_or(false),
            "download_count": 0,
            "assets": {},
            "changelog": item.get("body").cloned().unwrap_or(Value::Null),
        });
        let empty_assets = Vec::new();
        for asset in item
            .get("assets")
            .and_then(|v| v.as_array())
            .unwrap_or(&empty_assets)
        {
            let download_count = asset
                .get("download_count")
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            item_download += download_count;
            total_download += download_count;
            let filename = asset.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let download_url = asset
                .get("browser_download_url")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let need_platform = ["linux", "windows", "macos"];
            let need_arch = ["x86_64", "x86", "aarch64", "armv7", "riscv64"];
            if filename.starts_with("easytier-") && filename.ends_with(".zip") {
                let platform_arch = filename
                    .replace("easytier-", "")
                    .replace(".zip", "")
                    .replace(&format!("-{ver}"), "");
                let parts: Vec<&str> = platform_arch.split('-').collect();
                if parts.len() >= 2
                    && need_platform.contains(&parts[0])
                    && need_arch.contains(&parts[1])
                {
                    assets.insert(
                        platform_arch,
                        json!({ "download_url": download_url, "download_count": download_count }),
                    );
                }
            } else if filename.starts_with("app-") && filename.ends_with("-release.apk") {
                let platform_arch = filename.replace("app-", "").replace("release.", "");
                assets.insert(
                    platform_arch,
                    json!({ "download_url": download_url, "download_count": download_count }),
                );
            } else if filename.starts_with("easytier-gui") {
                let rel_ver = ver.replace('v', "");
                let platform_arch = filename
                    .replace(&format!("easytier-gui_{rel_ver}_"), "")
                    .replace(&format!("easytier-gui-{rel_ver}-1."), "")
                    .replace("-setup", "")
                    .replace('.', "-");
                assets.insert(
                    platform_arch,
                    json!({ "download_url": download_url, "download_count": download_count }),
                );
            }
        }
        if let Some(obj) = info.as_object_mut() {
            obj.insert("assets".into(), Value::Object(assets));
            obj.insert("download_count".into(), json!(item_download));
        }
        versions.push(info);
    }
    if versions.is_empty() {
        return None;
    }
    Some(json!({
        "update_time": now_ms(),
        "total_download": total_download,
        "versions": versions,
    }))
}

fn empty_et_release_info() -> Value {
    json!({ "update_time": 0, "total_download": 0, "versions": [] })
}

fn read_json(path: &Path) -> Option<Value> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => {
            if e.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!("读取 JSON 文件失败 {}: {e}", path.display());
            }
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(v) => Some(v),
        Err(e) => {
            tracing::warn!("解析 JSON 文件失败 {}: {e}", path.display());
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

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn str_param<'a>(params: &'a Value, key: &str) -> Option<&'a str> {
    params.get(key).and_then(|v| v.as_str())
}

fn not_empty_str(params: &Value, key: &str) -> Option<String> {
    let value = params.get(key)?;
    let ok = match value {
        Value::String(s) => !s.trim().is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        Value::Null => false,
        _ => true,
    };
    if ok {
        Some(match value {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
    } else {
        None
    }
}

fn get_arch() -> String {
    match std::env::consts::ARCH {
        "x86_64" => "x86_64".into(),
        "aarch64" => "aarch64".into(),
        "x86" => "x86".into(),
        "arm" => "armv7".into(),
        other => other.to_string(),
    }
}

fn core_platform() -> String {
    if eui_platform::env::is_android() {
        "android".into()
    } else if cfg!(target_os = "windows") {
        "windows".into()
    } else if cfg!(target_os = "macos") {
        "macos".into()
    } else {
        "linux".into()
    }
}

fn do_install(
    layout: &Layout,
    facade: &Arc<EtFacade>,
    task: &InstallCoreTask,
    et_version: &str,
    arch: &str,
    platform: &str,
    lang: Lang,
) -> Result<(), String> {
    if facade.backend() == CoreBackend::Ffi {
        install_ffi(layout, facade, task, et_version, arch, platform, lang)?;
    } else {
        install_core_package(layout, facade, task, et_version, arch, platform, lang)?;
    }
    task.set_completed(Some(&message(lang, "download.install_completed", &[])));
    Ok(())
}

fn install_core_package(
    layout: &Layout,
    facade: &Arc<EtFacade>,
    task: &InstallCoreTask,
    et_version: &str,
    arch: &str,
    platform: &str,
    lang: Lang,
) -> Result<(), String> {
    let mut url = format!(
        "https://github.com/easyTier/easytier/releases/download/{et_version}/easytier-{platform}-{arch}-{et_version}.zip"
    );
    let svc = EtCoreService::new(layout, facade);
    let info = svc.get_release_info(&json!({}));
    if let Some(versions) = info.get("versions").and_then(|v| v.as_array()) {
        for ver in versions {
            if ver.get("version").and_then(|v| v.as_str()) != Some(et_version) {
                continue;
            }
            let assets = ver.get("assets");
            let mut found = String::new();
            if et_version != "Nightly" {
                found = assets
                    .and_then(|a| a.get(format!("{platform}-{arch}")))
                    .and_then(|a| a.get("download_url"))
                    .and_then(|u| u.as_str())
                    .unwrap_or("")
                    .to_string();
            } else if let Some(obj) = assets.and_then(|a| a.as_object()) {
                for (key, val) in obj {
                    if key.starts_with(&format!("{platform}-{arch}")) {
                        found = val
                            .get("download_url")
                            .and_then(|u| u.as_str())
                            .unwrap_or("")
                            .to_string();
                        break;
                    }
                }
            }
            if !found.is_empty() {
                url = found;
            }
            break;
        }
    }

    let zip_file = layout
        .download_dir()
        .join(format!("easytier-{platform}-{arch}-{et_version}.zip"));
    tracing::info!("内核下载地址: {url}");
    task.update_progress(5, Some(&message(lang, "download.downloading_core", &[])));
    download::download_release_file_with_layout(
        layout,
        &url,
        &zip_file,
        &message(lang, "download.downloading_core", &[]),
        |percent, desc| {
            let mapped = 5 + (percent as f32 * 0.75) as i32;
            task.update_progress(
                mapped,
                Some(&format!(
                    "{} ({})",
                    message(lang, "download.downloading_core", &[]),
                    if desc.is_empty() {
                        format!("{percent}%")
                    } else {
                        desc.to_string()
                    }
                )),
            );
        },
    )?;

    task.update_progress(80, Some(&message(lang, "download.merging_package", &[])));
    let temp_root = layout.download_temp_dir();
    std::fs::create_dir_all(&temp_root).map_err(|e| e.to_string())?;
    let extract_dir = temp_root.join(format!("{}", now_ms() / 1000));
    let _ = std::fs::remove_dir_all(&extract_dir);
    tracing::info!("解压: {} -> {}", zip_file.display(), extract_dir.display());
    zip::extract_zip(&zip_file, &extract_dir).map_err(|e| e.to_string())?;
    tracing::info!(
        "解压完成: {} -> {}",
        zip_file.display(),
        extract_dir.display()
    );

    let svc = InstanceService::new(layout, facade);
    tracing::info!("停止所有服务");
    let stop_profiles = svc.stop_all().map_err(|e| e.to_string())?;

    task.update_progress(90, Some(&message(lang, "download.merging_package", &[])));
    let src_dir = extract_dir.join(format!("easytier-{platform}-{arch}"));
    let core_dir = layout.core_dir();
    merge_core_directory(&src_dir, &core_dir)?;
    let _ = std::fs::remove_file(&zip_file);
    let _ = std::fs::remove_dir_all(&extract_dir);

    let mut settings = AppSettings::load(&layout.setting_file()).unwrap_or_default();
    settings.et_version = if et_version == "Nightly" {
        Some(et_version.to_string())
    } else {
        None
    };
    settings
        .save(&layout.setting_file())
        .map_err(|e| e.to_string())?;
    tracing::info!("安装 {et_version} 版本成功");

    for profile in stop_profiles {
        if let Ok(id) = InstanceId::from_profile(&profile) {
            tracing::info!("启动配置：{profile}");
            let _ = svc.start(&id);
        }
    }
    Ok(())
}

fn install_ffi(
    layout: &Layout,
    facade: &Arc<EtFacade>,
    task: &InstallCoreTask,
    et_version: &str,
    arch: &str,
    platform: &str,
    lang: Lang,
) -> Result<(), String> {
    let svc = InstanceService::new(layout, facade);
    let _ = svc.stop_all();
    let ffi_dir = layout.core_dir();
    task.update_progress(5, Some(&message(lang, "download.downloading_core", &[])));
    // 对齐 Python `__install_ffi`：选择与内置 FFI 同版本时无需下载，删除手动安装库并清空覆盖版本。
    let builtin = facade.get_version().unwrap_or_default();
    if should_use_builtin_ffi(&builtin, et_version) {
        tracing::info!("选择内置 FFI 版本：{et_version}，无需下载，已删除旧 FFI 文件。重启后生效");
        let manual_lib = ffi_dir.join(ffi_lib_name());
        if manual_lib.exists() {
            let _ = std::fs::remove_file(&manual_lib);
        }
        let mut settings = AppSettings::load(&layout.setting_file()).unwrap_or_default();
        settings.et_version = None;
        settings
            .save(&layout.setting_file())
            .map_err(|e| e.to_string())?;
        task.update_progress(95, Some(&message(lang, "download.merging_package", &[])));
        return Ok(());
    }
    let mut ffi_version = et_version.to_string();
    if ffi_version == "Nightly" {
        ffi_version = ffi_version.to_lowercase();
    }
    let url = format!(
        "https://github.com/710850609/easytier-ffi/releases/download/{ffi_version}/easytier-ffi-{platform}-{arch}-{ffi_version}.tar.gz"
    );
    tracing::info!("FFI 下载地址: {url}");
    let download_file = layout
        .download_dir()
        .join(format!("easytier-ffi-{platform}.tar.gz"));
    tracing::info!("FFI 保存路径: {}", download_file.display());
    let _ = std::fs::remove_file(&download_file);
    download::download_release_file_with_layout(
        layout,
        &url,
        &download_file,
        &message(lang, "download.downloading_core", &[]),
        |percent, _desc| {
            let mapped = 5 + (percent as f32 * 0.75) as i32;
            task.update_progress(
                mapped,
                Some(&format!(
                    "{} ({percent}%)",
                    message(lang, "download.downloading_core", &[])
                )),
            );
        },
    )?;
    if std::fs::metadata(&download_file)
        .map(|m| m.len())
        .unwrap_or(0)
        == 0
    {
        let _ = std::fs::remove_file(&download_file);
        return Err(message(lang, "download.failed", &[]));
    }

    let lib_name = ffi_lib_name();
    std::fs::create_dir_all(&ffi_dir).map_err(|e| e.to_string())?;
    task.update_progress(80, Some(&message(lang, "download.merging_package", &[])));
    // 纯 Rust 解包 .tar.gz（Android 无外部 tar 可执行文件）。
    let result = (|| -> Result<(), String> {
        let Some(lib_bytes) = extract_tar_gz_entry(&download_file, &lib_name)
            .map_err(|e| format!("extract ffi tar.gz failed: {e}"))?
        else {
            return Err(format!("FFI .tar.gz 中未找到 {lib_name}"));
        };
        let dest = ffi_dir.join(&lib_name);
        tracing::info!("解压完成，找到: {}", dest.display());
        if dest.exists() {
            let _ = std::fs::remove_file(&dest);
        }
        std::fs::write(&dest, &lib_bytes).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o555));
        }
        Ok(())
    })();
    let _ = std::fs::remove_file(&download_file);
    result?;

    let mut settings = AppSettings::load(&layout.setting_file()).unwrap_or_default();
    settings.et_version = Some(et_version.to_string());
    settings
        .save(&layout.setting_file())
        .map_err(|e| e.to_string())?;
    tracing::info!("FFI {et_version} 安装成功，重启后生效");
    Ok(())
}

/// 从 gzip 压缩的 tar 中按文件名（basename）提取第一个匹配的普通文件内容。
/// 支持 ustar prefix 与 GNU longname（typeflag `L`）；不依赖外部 `tar` 命令（Android 必需）。
fn extract_tar_gz_entry(archive: &Path, target_name: &str) -> Result<Option<Vec<u8>>, String> {
    use flate2::read::GzDecoder;
    use std::io::{self, Read};

    fn read_exact_or_eof<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<bool> {
        let mut done = 0;
        while done < buf.len() {
            match r.read(&mut buf[done..]) {
                Ok(0) => {
                    return if done == 0 {
                        Ok(false)
                    } else {
                        Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "truncated tar header",
                        ))
                    };
                }
                Ok(n) => done += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
        Ok(true)
    }

    fn read_exact<R: Read>(r: &mut R, buf: &mut [u8]) -> io::Result<()> {
        r.read_exact(buf)
    }

    fn skip_bytes<R: Read>(r: &mut R, mut len: u64) -> io::Result<()> {
        let mut buf = [0u8; 8192];
        while len > 0 {
            let take = len.min(buf.len() as u64) as usize;
            r.read_exact(&mut buf[..take])?;
            len -= take as u64;
        }
        Ok(())
    }

    fn cstr(bytes: &[u8]) -> String {
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        String::from_utf8_lossy(&bytes[..end]).into_owned()
    }

    fn parse_octal(bytes: &[u8]) -> u64 {
        // GNU base-256 encoding for large sizes.
        if !bytes.is_empty() && (bytes[0] & 0x80) != 0 {
            let mut value: u64 = 0;
            for b in &bytes[1..] {
                value = value.saturating_mul(256).saturating_add(*b as u64);
            }
            return value;
        }
        let s = cstr(bytes);
        let s = s.trim();
        if s.is_empty() {
            return 0;
        }
        u64::from_str_radix(s, 8).unwrap_or(0)
    }

    let file = std::fs::File::open(archive).map_err(|e| e.to_string())?;
    let mut dec = GzDecoder::new(file);
    let mut long_name: Option<String> = None;
    let mut header = [0u8; 512];
    loop {
        if !read_exact_or_eof(&mut dec, &mut header).map_err(|e| e.to_string())? {
            return Ok(None);
        }
        if header.iter().all(|b| *b == 0) {
            return Ok(None);
        }
        let size = parse_octal(&header[124..136]);
        let typeflag = header[156];
        let padded = size.div_ceil(512) * 512;
        if typeflag == b'L' {
            let mut data = vec![0u8; size as usize];
            read_exact(&mut dec, &mut data).map_err(|e| e.to_string())?;
            skip_bytes(&mut dec, padded - size).map_err(|e| e.to_string())?;
            long_name = Some(cstr(&data));
            continue;
        }
        let name = if let Some(n) = long_name.take() {
            n
        } else {
            let name = cstr(&header[0..100]);
            let prefix = cstr(&header[345..500]);
            if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            }
        };
        let is_regular = typeflag == b'0' || typeflag == 0;
        if is_regular
            && Path::new(&name)
                .file_name()
                .and_then(|n| n.to_str())
                .map(|n| n == target_name)
                .unwrap_or(false)
        {
            let mut data = vec![0u8; size as usize];
            if size > 0 {
                read_exact(&mut dec, &mut data).map_err(|e| e.to_string())?;
            }
            return Ok(Some(data));
        }
        skip_bytes(&mut dec, padded).map_err(|e| e.to_string())?;
    }
}

fn ffi_lib_name() -> String {
    ffi_lib_name_for(std::env::consts::OS)
}

fn should_use_builtin_ffi(builtin: &str, requested: &str) -> bool {
    let builtin = builtin.trim();
    let requested = requested.trim();
    if builtin.is_empty() || builtin.eq_ignore_ascii_case("unknown") || requested.is_empty() {
        return false;
    }
    eui_et::mapping::normalize_version(builtin) == eui_et::mapping::normalize_version(requested)
}

pub fn ffi_lib_name_for(os: &str) -> String {
    match os {
        "linux" | "android" => "libeasytier_ffi.so".to_string(),
        "windows" => "easytier_ffi.dll".to_string(),
        _ => "libeasytier_ffi.dylib".to_string(),
    }
}

fn move_entry(src: &Path, dst: &Path) -> Result<(), String> {
    if let Some(parent) = dst.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    if src.is_dir() {
        std::fs::create_dir_all(dst).map_err(|e| e.to_string())?;
        for entry in std::fs::read_dir(src).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            move_entry(&entry.path(), &dst.join(entry.file_name()))?;
        }
        std::fs::remove_dir_all(src).map_err(|e| e.to_string())
    } else {
        std::fs::copy(src, dst).map_err(|e| e.to_string())?;
        std::fs::remove_file(src).map_err(|e| e.to_string())
    }
}

/// 将解压目录中的 core 文件合并到 `core/`：覆盖同名新文件，同时保留
/// 带编号的旧核心文件、未知缓存及 wintun/Packet/WinDivert 等运行库。
fn merge_core_directory(src_dir: &Path, core_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(core_dir).map_err(|e| e.to_string())?;
    for entry in std::fs::read_dir(src_dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let dst = core_dir.join(entry.file_name());
        tracing::info!("移动: {}", entry.file_name().to_string_lossy());
        move_entry(&entry.path(), &dst)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(meta) = std::fs::metadata(&dst) {
                let mut perm = meta.permissions();
                perm.set_mode(perm.mode() | 0o111);
                let _ = std::fs::set_permissions(&dst, perm);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_mode_is_tri_state() {
        assert_eq!(refresh_mode(&json!({})), RefreshMode::Auto);
        assert_eq!(refresh_mode(&json!({"refresh": ""})), RefreshMode::Auto);
        assert_eq!(
            refresh_mode(&json!({"refresh": "true"})),
            RefreshMode::Force
        );
        assert_eq!(refresh_mode(&json!({"refresh": true})), RefreshMode::Force);
        assert_eq!(refresh_mode(&json!({"refresh": 1})), RefreshMode::Force);
        assert_eq!(
            refresh_mode(&json!({"refresh": "false"})),
            RefreshMode::CacheOnly
        );
        assert_eq!(
            refresh_mode(&json!({"refresh": false})),
            RefreshMode::CacheOnly
        );
        assert_eq!(
            refresh_mode(&json!({"refresh": "0"})),
            RefreshMode::CacheOnly
        );
    }

    fn tar_header(name: &str, size: usize, typeflag: u8) -> [u8; 512] {
        let mut h = [0u8; 512];
        h[..name.len()].copy_from_slice(name.as_bytes());
        h[100..107].copy_from_slice(b"0000644");
        h[108..115].copy_from_slice(b"0000000");
        h[116..123].copy_from_slice(b"0000000");
        let size_oct = format!("{size:011o}");
        h[124..135].copy_from_slice(size_oct.as_bytes());
        h[136..147].copy_from_slice(b"00000000000");
        h[156] = typeflag;
        h[257..263].copy_from_slice(b"ustar\0");
        h[263..265].copy_from_slice(b"00");
        let sum: u32 = h.iter().map(|b| *b as u32).sum();
        let cksum = format!("{sum:06o}\0 ");
        h[148..156].copy_from_slice(cksum.as_bytes());
        h
    }

    fn make_tar_gz(entries: &[(&str, &[u8], u8)]) -> Vec<u8> {
        use flate2::write::GzEncoder;
        use flate2::Compression;
        use std::io::Write;
        let mut tar = Vec::new();
        for (name, data, tf) in entries {
            if name.len() > 100 {
                let long_name = format!("{name}\0");
                tar.extend_from_slice(&tar_header("././@LongLink", long_name.len(), b'L'));
                tar.extend_from_slice(long_name.as_bytes());
                let pad = (512 - long_name.len() % 512) % 512;
                tar.extend_from_slice(&vec![0u8; pad]);
            }
            let short_name: String = name.chars().take(100).collect();
            tar.extend_from_slice(&tar_header(&short_name, data.len(), *tf));
            tar.extend_from_slice(data);
            let pad = (512 - data.len() % 512) % 512;
            tar.extend_from_slice(&vec![0u8; pad]);
        }
        tar.extend_from_slice(&[0u8; 1024]);
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&tar).unwrap();
        enc.finish().unwrap()
    }

    fn temp_file(tag: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "eui-targz-{tag}-{}-{}",
            std::process::id(),
            now_ms()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("archive.tar.gz");
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn ffi_lib_name_for_android_and_desktop() {
        assert_eq!(ffi_lib_name_for("android"), "libeasytier_ffi.so");
        assert_eq!(ffi_lib_name_for("linux"), "libeasytier_ffi.so");
        assert_eq!(ffi_lib_name_for("windows"), "easytier_ffi.dll");
        assert_eq!(ffi_lib_name_for("macos"), "libeasytier_ffi.dylib");
    }

    #[test]
    fn builtin_ffi_version_matches_only_same_normalized_version() {
        assert!(should_use_builtin_ffi("2.7.1-0d9c52b1", "2.7.1"));
        assert!(should_use_builtin_ffi("v2.7.1-0d9c52b1", "v2.7.1"));
        assert!(!should_use_builtin_ffi("2.7.1-0d9c52b1", "Nightly"));
        assert!(!should_use_builtin_ffi("2.7.1", "2.7.2"));
        assert!(!should_use_builtin_ffi("unknown", "2.7.1"));
        assert!(!should_use_builtin_ffi("", "2.7.1"));
    }

    #[test]
    fn merge_core_preserves_numbered_and_unknown_files() {
        let root = std::env::temp_dir().join(format!(
            "eui-core-merge-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let src = root.join("src");
        let core = root.join("core");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&core).unwrap();

        // 旧 core 目录：旧同名核心、带编号核心、运行库与未知缓存
        std::fs::write(core.join("easytier-core"), b"old-core").unwrap();
        std::fs::write(core.join("easytier-core-2.6.4"), b"numbered-core").unwrap();
        std::fs::write(core.join("easytier-web-2.6.4.exe"), b"web").unwrap();
        std::fs::write(core.join("wintun.dll"), b"wintun").unwrap();
        std::fs::write(core.join("unknown.cache"), b"cache").unwrap();

        // 新 release 解压内容：只覆盖同名 core/cli
        std::fs::write(src.join("easytier-core"), b"new-core").unwrap();
        std::fs::write(src.join("easytier-cli"), b"new-cli").unwrap();

        merge_core_directory(&src, &core).unwrap();

        assert_eq!(
            std::fs::read(core.join("easytier-core")).unwrap(),
            b"new-core"
        );
        assert_eq!(
            std::fs::read(core.join("easytier-cli")).unwrap(),
            b"new-cli"
        );
        assert_eq!(
            std::fs::read(core.join("easytier-core-2.6.4")).unwrap(),
            b"numbered-core"
        );
        assert_eq!(
            std::fs::read(core.join("easytier-web-2.6.4.exe")).unwrap(),
            b"web"
        );
        assert_eq!(std::fs::read(core.join("wintun.dll")).unwrap(), b"wintun");
        assert_eq!(std::fs::read(core.join("unknown.cache")).unwrap(), b"cache");
        assert!(!src.join("easytier-core").exists());
        assert!(!src.join("easytier-cli").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn extract_tar_gz_entry_handles_nested_and_longname() {
        let bytes = make_tar_gz(&[
            ("easytier-ffi/bin/", b"", b'5'),
            (
                "easytier-ffi/android/libeasytier_ffi.so",
                b"ELF-verify",
                b'0',
            ),
        ]);
        let path = temp_file("nested", &bytes);
        let data = extract_tar_gz_entry(&path, "libeasytier_ffi.so")
            .unwrap()
            .expect("entry found");
        assert_eq!(data, b"ELF-verify");
        assert!(extract_tar_gz_entry(&path, "missing.so").unwrap().is_none());
        if let Some(dir) = path.parent() {
            let safe = dir.parent() == Some(std::env::temp_dir().as_path())
                && dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(|s| s.starts_with("eui-targz-"))
                    .unwrap_or(false);
            if safe {
                let _ = std::fs::remove_dir_all(dir);
            }
        }

        // GNU longname（typeflag 'L'）后跟实际文件条目。
        let long = "very/deep/nested/path/libeasytier_ffi.so";
        let bytes2 = make_tar_gz(&[(long, b"ELF-long", b'0')]);
        let path2 = temp_file("long", &bytes2);
        let data2 = extract_tar_gz_entry(&path2, "libeasytier_ffi.so")
            .unwrap()
            .expect("longname entry found");
        assert_eq!(data2, b"ELF-long");
        if let Some(dir) = path2.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }
}
