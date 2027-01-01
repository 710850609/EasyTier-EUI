//! 系统级开机任务注册：Windows 计划任务 / macOS LaunchDaemon / Linux systemd oneshot。
//!
//! 这些函数会写入系统目录或调用系统服务管理器，只能由已提权进程调用。
//! `eui-boot-agent service install|uninstall --home <绝对数据目录>` 是固定提权入口；
//! 注册命令只执行 agent 本身与固定参数 `--home`，不保存任意命令。

use std::io;
#[cfg(any(
    target_os = "macos",
    all(target_os = "linux", not(target_os = "android"))
))]
use std::path::Path;
use std::path::PathBuf;

pub const WINDOWS_TASK_NAME: &str = "EasyTier-EUI Boot Agent";
pub const MACOS_LABEL: &str = "com.easytier.eui.bootagent";
pub const MACOS_PLIST_PATH: &str = "/Library/LaunchDaemons/com.easytier.eui.bootagent.plist";
pub const LINUX_UNIT_NAME: &str = "easytier-eui-boot-agent.service";
pub const LINUX_UNIT_PATH: &str = "/etc/systemd/system/easytier-eui-boot-agent.service";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BootServiceSpec {
    pub agent: PathBuf,
    pub home: PathBuf,
}

impl BootServiceSpec {
    pub fn new(agent: impl Into<PathBuf>, home: impl Into<PathBuf>) -> io::Result<Self> {
        let agent = agent.into();
        let home = home.into();
        if !agent.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("agent path must be absolute: {}", agent.display()),
            ));
        }
        if !home.is_absolute() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("home path must be absolute: {}", home.display()),
            ));
        }
        if !agent.is_file() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("agent binary not found: {}", agent.display()),
            ));
        }
        Ok(Self { agent, home })
    }

    pub fn home_string(&self) -> String {
        self.home.to_string_lossy().into_owned()
    }
}

/// 当前平台是否支持系统级启动代理注册。
pub fn is_supported() -> bool {
    cfg!(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", not(target_os = "android"))
    ))
}

/// 当前平台是否已注册系统级启动代理（非提权只读检查）。
pub fn is_installed() -> bool {
    #[cfg(windows)]
    {
        windows_is_installed()
    }
    #[cfg(target_os = "macos")]
    {
        Path::new(MACOS_PLIST_PATH).is_file()
    }
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        Path::new(LINUX_UNIT_PATH).is_file()
    }
    #[cfg(not(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", not(target_os = "android"))
    )))]
    {
        false
    }
}

/// 当前已注册的系统任务是否与给定 agent/home 一致。
///
/// 用于检测程序目录移动、agent 路径变化或任务被手工删除等情况；与仅检查任务是否存在的
/// `is_installed` 区分，状态查询不应对已失效的旧路径误报为已安装。
pub fn installed_matches(spec: &BootServiceSpec) -> bool {
    #[cfg(windows)]
    {
        windows_task_matches(spec)
    }
    #[cfg(target_os = "macos")]
    {
        std::fs::read_to_string(MACOS_PLIST_PATH)
            .map(|content| task_content_matches(&content, spec))
            .unwrap_or(false)
    }
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        std::fs::read_to_string(LINUX_UNIT_PATH)
            .map(|content| task_content_matches(&content, spec))
            .unwrap_or(false)
    }
    #[cfg(not(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", not(target_os = "android"))
    )))]
    {
        let _ = spec;
        false
    }
}

/// 判断系统任务文件/输出内容是否与给定注册参数一致。
#[cfg(any(
    windows,
    target_os = "macos",
    all(target_os = "linux", not(target_os = "android"))
))]
fn task_content_matches(content: &str, spec: &BootServiceSpec) -> bool {
    task_content_matches_impl(content, spec)
}

#[cfg(windows)]
fn task_content_matches_impl(content: &str, spec: &BootServiceSpec) -> bool {
    let haystack = content.to_lowercase();
    let contains_path = |path: &std::path::Path| {
        let raw = path.to_string_lossy();
        let escaped = xml_escape(&raw);
        [raw.to_string(), escaped]
            .iter()
            .any(|needle| haystack.contains(&needle.to_lowercase()))
    };
    contains_path(&spec.agent) && contains_path(&spec.home)
}

#[cfg(target_os = "macos")]
fn task_content_matches_impl(content: &str, spec: &BootServiceSpec) -> bool {
    content == macos_plist(MACOS_LABEL, spec)
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn task_content_matches_impl(content: &str, spec: &BootServiceSpec) -> bool {
    content == linux_unit(spec)
}

/// 以当前（应为已提权）进程身份注册开机任务。
pub fn install(spec: &BootServiceSpec) -> io::Result<()> {
    if !is_supported() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "当前平台不支持系统级开机自启",
        ));
    }
    if !crate::privilege::is_admin() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "注册系统级开机自启需要管理员权限",
        ));
    }
    #[cfg(windows)]
    {
        windows_install(spec)
    }
    #[cfg(target_os = "macos")]
    {
        macos_install(spec)
    }
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        linux_install(spec)
    }
    #[cfg(not(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", not(target_os = "android"))
    )))]
    {
        let _ = spec;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "当前平台不支持系统级开机自启",
        ))
    }
}

/// 以当前（应为已提权）进程身份卸载开机任务（幂等）。
pub fn uninstall() -> io::Result<()> {
    if !is_supported() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "当前平台不支持系统级开机自启",
        ));
    }
    if !crate::privilege::is_admin() {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            "卸载系统级开机自启需要管理员权限",
        ));
    }
    #[cfg(windows)]
    {
        windows_uninstall()
    }
    #[cfg(target_os = "macos")]
    {
        macos_uninstall()
    }
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    {
        linux_uninstall()
    }
    #[cfg(not(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", not(target_os = "android"))
    )))]
    {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "当前平台不支持系统级开机自启",
        ))
    }
}

/// Windows 计划任务执行参数（`schtasks /TR` 值）。
pub fn windows_task_command(spec: &BootServiceSpec) -> String {
    crate::autostart::quote_windows_command(
        &spec.agent,
        &[
            "--home".to_string(),
            spec.home.to_string_lossy().into_owned(),
        ],
    )
}

/// macOS LaunchDaemon plist 内容。
pub fn macos_plist(label: &str, spec: &BootServiceSpec) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\"><dict>\n\
  <key>Label</key><string>{}</string>\n\
  <key>ProgramArguments</key><array><string>{}</string><string>--home</string><string>{}</string></array>\n\
  <key>RunAtLoad</key><true/>\n\
</dict></plist>\n",
        xml_escape(label),
        xml_escape(&spec.agent.to_string_lossy()),
        xml_escape(&spec.home.to_string_lossy()),
    )
}

/// Linux systemd oneshot unit 内容。
pub fn linux_unit(spec: &BootServiceSpec) -> String {
    format!(
        "[Unit]\n\
Description=EasyTier-EUI Boot Agent\n\
After=network-online.target\n\
Wants=network-online.target\n\
\n\
[Service]\n\
Type=oneshot\n\
ExecStart={} --home {}\n\
\n\
[Install]\n\
WantedBy=multi-user.target\n",
        systemd_quote(&spec.agent.to_string_lossy()),
        systemd_quote(&spec.home.to_string_lossy()),
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// systemd `ExecStart` 参数引用：处理空格/引号/反斜杠与 `%`/`$` 说明符。
fn systemd_quote(raw: &str) -> String {
    let mut escaped = String::with_capacity(raw.len());
    for ch in raw.chars() {
        match ch {
            '%' => escaped.push_str("%%"),
            '$' => escaped.push_str("$$"),
            other => escaped.push(other),
        }
    }
    if !escaped.is_empty()
        && escaped.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | '+' | ':' | '@')
        })
    {
        return escaped;
    }
    let mut out = String::with_capacity(escaped.len() + 2);
    out.push('"');
    for ch in escaped.chars() {
        if matches!(ch, '\\' | '"') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('"');
    out
}

#[cfg(any(
    windows,
    target_os = "macos",
    all(target_os = "linux", not(target_os = "android"))
))]
fn hidden_command(program: &str) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut cmd = std::process::Command::new(program);
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        cmd
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new(program)
    }
}

#[cfg(any(
    windows,
    target_os = "macos",
    all(target_os = "linux", not(target_os = "android"))
))]
fn run_checked(program: &str, args: &[&str]) -> io::Result<()> {
    let output = hidden_command(program)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| io::Error::new(e.kind(), format!("执行 {program} 失败: {e}")))?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let detail = if !stderr.is_empty() { stderr } else { stdout };
    Err(io::Error::other(if detail.is_empty() {
        format!("{program} 退出码: {:?}", output.status.code())
    } else {
        format!("{program} 执行失败: {detail}")
    }))
}

#[cfg(windows)]
fn windows_is_installed() -> bool {
    hidden_command("schtasks")
        .args(["/Query", "/TN", WINDOWS_TASK_NAME])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|status| status.success())
        .unwrap_or(false)
}

#[cfg(windows)]
fn windows_task_matches(spec: &BootServiceSpec) -> bool {
    let output = hidden_command("schtasks")
        .args(["/Query", "/TN", WINDOWS_TASK_NAME, "/XML"])
        .stdin(std::process::Stdio::null())
        .output();
    let Ok(output) = output else {
        return false;
    };
    if !output.status.success() {
        return false;
    }
    let content = decode_windows_output(&output.stdout);
    task_content_matches(&content, spec)
}

/// 解码 `schtasks` 重定向输出：优先 UTF-8，失败时按系统 OEM 代码页解码。
#[cfg(windows)]
fn decode_windows_output(bytes: &[u8]) -> String {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return text.to_string();
    }
    if bytes.is_empty() {
        return String::new();
    }
    use windows_sys::Win32::Globalization::{GetOEMCP, MultiByteToWideChar};
    let cp = unsafe { GetOEMCP() };
    let len = unsafe {
        MultiByteToWideChar(
            cp,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            std::ptr::null_mut(),
            0,
        )
    };
    if len <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    let mut buf = vec![0u16; len as usize];
    let written = unsafe {
        MultiByteToWideChar(
            cp,
            0,
            bytes.as_ptr(),
            bytes.len() as i32,
            buf.as_mut_ptr(),
            len,
        )
    };
    if written <= 0 {
        return String::from_utf8_lossy(bytes).into_owned();
    }
    String::from_utf16_lossy(&buf[..written as usize])
}

#[cfg(windows)]
fn windows_install(spec: &BootServiceSpec) -> io::Result<()> {
    let task_cmd = windows_task_command(spec);
    run_checked(
        "schtasks",
        &[
            "/Create",
            "/F",
            "/TN",
            WINDOWS_TASK_NAME,
            "/SC",
            "ONSTART",
            "/RU",
            "SYSTEM",
            "/RL",
            "HIGHEST",
            "/TR",
            &task_cmd,
        ],
    )?;
    if !windows_is_installed() {
        return Err(io::Error::other(
            "计划任务创建后校验失败：未找到 EasyTier-EUI Boot Agent",
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn windows_uninstall() -> io::Result<()> {
    if !windows_is_installed() {
        return Ok(());
    }
    run_checked("schtasks", &["/Delete", "/TN", WINDOWS_TASK_NAME, "/F"])?;
    if windows_is_installed() {
        return Err(io::Error::other("计划任务删除后仍存在"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_install(spec: &BootServiceSpec) -> io::Result<()> {
    let plist_path = Path::new(MACOS_PLIST_PATH);
    if let Some(parent) = plist_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    write_root_file(plist_path, macos_plist(MACOS_LABEL, spec).as_bytes())?;
    // 重装/更新时先卸载旧任务，忽略尚未加载的错误。
    let _ = hidden_command("launchctl")
        .args(["bootout", &format!("system/{MACOS_LABEL}")])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if let Err(e) = run_checked("launchctl", &["bootstrap", "system", MACOS_PLIST_PATH]) {
        let _ = std::fs::remove_file(plist_path);
        return Err(e);
    }
    if !Path::new(MACOS_PLIST_PATH).is_file() {
        return Err(io::Error::other("LaunchDaemon plist 写入校验失败"));
    }
    Ok(())
}

#[cfg(target_os = "macos")]
fn macos_uninstall() -> io::Result<()> {
    let plist_path = Path::new(MACOS_PLIST_PATH);
    let _ = hidden_command("launchctl")
        .args(["bootout", &format!("system/{MACOS_LABEL}")])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    match std::fs::remove_file(plist_path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn systemd_available() -> bool {
    Path::new("/run/systemd/system").is_dir() && command_exists("systemctl")
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn command_exists(name: &str) -> bool {
    let Some(path_env) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path_env).any(|dir| dir.join(name).is_file())
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn linux_install(spec: &BootServiceSpec) -> io::Result<()> {
    if !systemd_available() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "当前系统未运行 systemd，无法注册开机自启服务",
        ));
    }
    let unit_path = Path::new(LINUX_UNIT_PATH);
    if let Some(parent) = unit_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    write_root_file(unit_path, linux_unit(spec).as_bytes())?;
    if let Err(e) = run_checked("systemctl", &["daemon-reload"]) {
        let _ = std::fs::remove_file(unit_path);
        return Err(e);
    }
    if let Err(e) = run_checked("systemctl", &["enable", LINUX_UNIT_NAME]) {
        let _ = std::fs::remove_file(unit_path);
        let _ = run_checked("systemctl", &["daemon-reload"]);
        return Err(e);
    }
    if !unit_path.is_file() {
        return Err(io::Error::other("systemd unit 写入校验失败"));
    }
    Ok(())
}

#[cfg(all(target_os = "linux", not(target_os = "android")))]
fn linux_uninstall() -> io::Result<()> {
    let unit_path = Path::new(LINUX_UNIT_PATH);
    let had_unit = unit_path.exists();
    let systemd = systemd_available();
    if had_unit && systemd {
        let _ = run_checked("systemctl", &["disable", LINUX_UNIT_NAME]);
    }
    match std::fs::remove_file(unit_path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    if had_unit && systemd {
        let _ = run_checked("systemctl", &["daemon-reload"]);
    }
    if unit_path.exists() {
        return Err(io::Error::other("systemd unit 删除后仍存在"));
    }
    Ok(())
}

#[cfg(any(
    target_os = "macos",
    all(target_os = "linux", not(target_os = "android"))
))]
fn write_root_file(path: &Path, content: &[u8]) -> io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(parent)?;
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("tmp");
    let tmp = parent.join(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, content)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o644)) {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
    }
    if let Err(e) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_agent(tag: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!(
            "eui-boot-service-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let agent = dir.join(if cfg!(windows) {
            "eui-boot-agent.exe"
        } else {
            "eui-boot-agent"
        });
        std::fs::write(&agent, b"agent").unwrap();
        (dir, agent)
    }

    #[test]
    fn spec_rejects_relative_and_missing_agent() {
        let (dir, agent) = temp_agent("spec");
        let valid = BootServiceSpec::new(&agent, &dir).unwrap();
        assert!(valid.agent.is_absolute());
        assert!(BootServiceSpec::new(&agent, "relative/home").is_err());
        assert!(BootServiceSpec::new("relative-agent", &dir).is_err());
        assert!(BootServiceSpec::new(dir.join("missing"), &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn generated_commands_only_use_fixed_agent_and_home() {
        let (dir, agent) = temp_agent("content");
        let home = dir.join("data dir % $x");
        let spec = BootServiceSpec::new(&agent, &home).unwrap();

        let win = windows_task_command(&spec);
        assert!(win.contains("--home"));
        assert!(win.contains("eui-boot-agent"));
        assert!(!win.contains("cmd /c"));

        let plist = macos_plist(MACOS_LABEL, &spec);
        assert!(plist.contains("<key>RunAtLoad</key><true/>"));
        assert!(plist.contains(MACOS_LABEL));
        assert!(plist.contains("--home"));
        assert!(plist.contains("data dir % $x"));

        let unit = linux_unit(&spec);
        assert!(unit.contains("Type=oneshot"));
        assert!(unit.contains("WantedBy=multi-user.target"));
        assert!(unit.contains(&format!(
            "ExecStart={} --home {}",
            systemd_quote(&agent.to_string_lossy()),
            systemd_quote(&home.to_string_lossy())
        )));
        assert!(unit.contains("%%"));
        assert!(unit.contains("$$"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn plist_escapes_xml_special_characters() {
        let spec = BootServiceSpec {
            agent: PathBuf::from("/tmp/a&b<agent>"),
            home: PathBuf::from("/tmp/home\"x"),
        };
        let plist = macos_plist("label", &spec);
        assert!(plist.contains("/tmp/a&amp;b&lt;agent&gt;"));
        assert!(plist.contains("/tmp/home&quot;x"));
    }

    #[test]
    fn systemd_quote_keeps_plain_paths_and_quotes_specials() {
        assert_eq!(
            systemd_quote("/opt/EasyTier-EUI/agent"),
            "/opt/EasyTier-EUI/agent"
        );
        assert_eq!(systemd_quote("/tmp/a b\"c\\d"), "\"/tmp/a b\\\"c\\\\d\"");
        assert_eq!(systemd_quote("/tmp/100%$"), "\"/tmp/100%%$$\"");
    }

    #[test]
    #[cfg(any(
        windows,
        target_os = "macos",
        all(target_os = "linux", not(target_os = "android"))
    ))]
    fn task_content_matches_expected_paths_and_detects_changes() {
        let (dir, agent) = temp_agent("match");
        let home = dir.join("data");
        let spec = BootServiceSpec::new(&agent, &home).unwrap();
        let content = if cfg!(windows) {
            format!(
                "<Task><Actions><Exec><Command>{}</Command><Arguments>--home &quot;{}&quot;</Arguments></Exec></Actions></Task>",
                xml_escape(&agent.to_string_lossy()),
                xml_escape(&home.to_string_lossy())
            )
        } else if cfg!(target_os = "macos") {
            macos_plist(MACOS_LABEL, &spec)
        } else {
            linux_unit(&spec)
        };
        assert!(task_content_matches(&content, &spec));
        let moved = BootServiceSpec::new(&agent, dir.join("other-home")).unwrap();
        assert!(!task_content_matches(&content, &moved));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
