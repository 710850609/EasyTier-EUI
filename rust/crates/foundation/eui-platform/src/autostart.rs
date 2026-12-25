//! 桌面开机自启动：Windows HKCU Run 注册表 / macOS LaunchAgents / Linux XDG autostart `.desktop`。
//!
//! 文件型后端支持注入 `base_dir` 以便测试隔离，不会触碰用户真实配置目录。

use std::io;
use std::path::Path;
#[cfg(not(windows))]
use std::path::PathBuf;

pub fn quote_windows_command(exe: &Path, args: &[String]) -> String {
    let mut parts = Vec::with_capacity(args.len() + 1);
    parts.push(quote_windows_arg(&exe.to_string_lossy()));
    for arg in args {
        parts.push(quote_windows_arg(arg));
    }
    parts.join(" ")
}

pub fn quote_windows_arg(s: &str) -> String {
    if !s.is_empty() && !s.contains(' ') && !s.contains('\t') && !s.contains('"') {
        return s.to_string();
    }
    let mut out = String::from("\"");
    let mut backslashes = 0usize;
    for ch in s.chars() {
        if ch == '\\' {
            backslashes += 1;
        } else if ch == '"' {
            for _ in 0..(backslashes * 2 + 1) {
                out.push('\\');
            }
            out.push('"');
            backslashes = 0;
        } else {
            for _ in 0..backslashes {
                out.push('\\');
            }
            backslashes = 0;
            out.push(ch);
        }
    }
    for _ in 0..(backslashes * 2) {
        out.push('\\');
    }
    out.push('"');
    out
}

pub fn desktop_entry(name: &str, exe: &Path, args: &[String]) -> String {
    let mut exec = format!("\"{}\"", exe.display());
    for a in args {
        exec.push_str(&format!(" \"{a}\""));
    }
    format!(
        "[Desktop Entry]\nType=Application\nName={name}\nExec={exec}\nHidden=false\nNoDisplay=false\nX-GNOME-Autostart-enabled=true\n"
    )
}

pub fn launch_agent_plist(label: &str, exe: &Path, args: &[String]) -> String {
    let mut strs = format!("<string>{}</string>", xml_escape(&exe.to_string_lossy()));
    for a in args {
        strs.push_str(&format!("<string>{}</string>", xml_escape(a)));
    }
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>Label</key><string>{}</string><key>ProgramArguments</key><array>{strs}</array><key>RunAtLoad</key><true/></dict></plist>\n",
        xml_escape(label)
    )
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(target_os = "linux")]
fn unix_autostart_path(base_dir: &Path, name: &str) -> PathBuf {
    base_dir.join(format!("{name}.desktop"))
}

#[cfg(target_os = "macos")]
fn unix_autostart_path(base_dir: &Path, name: &str) -> PathBuf {
    base_dir.join(format!("{name}.plist"))
}

/// 文件型自启（Linux/macOS）或注册表自启（Windows）统一入口。
pub fn is_enabled(name: &str) -> bool {
    #[cfg(windows)]
    {
        windows_autostart::get_value(name).ok().flatten().is_some()
    }
    #[cfg(not(windows))]
    {
        default_autostart_file(name)
            .map(|p| p.exists())
            .unwrap_or(false)
    }
}

pub fn set_enabled(name: &str, exe: &Path, args: &[String], enabled: bool) -> io::Result<()> {
    #[cfg(windows)]
    {
        if enabled {
            windows_autostart::set_value(name, &quote_windows_command(exe, args))
        } else {
            windows_autostart::delete_value(name)
        }
    }
    #[cfg(not(windows))]
    {
        let path = default_autostart_file(name)?;
        set_autostart_file(&path, name, exe, args, enabled)
    }
}

pub fn set_autostart_file(
    path: &Path,
    name: &str,
    exe: &Path,
    args: &[String],
    enabled: bool,
) -> io::Result<()> {
    if !enabled {
        return match std::fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        };
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    #[cfg(target_os = "macos")]
    let content = launch_agent_plist(name, exe, args);
    #[cfg(not(target_os = "macos"))]
    let content = desktop_entry(name, exe, args);
    std::fs::write(path, content)
}

#[cfg(not(windows))]
fn default_autostart_file(name: &str) -> io::Result<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME not set"))?;
        let dir = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".config"))
            .join("autostart");
        Ok(unix_autostart_path(&dir, name))
    }
    #[cfg(target_os = "macos")]
    {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME not set"))?;
        Ok(unix_autostart_path(
            &home.join("Library/LaunchAgents"),
            name,
        ))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        let _ = name;
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "autostart unsupported on this platform",
        ))
    }
}

#[cfg(windows)]
pub mod windows_autostart {
    use super::*;
    use std::ptr;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, KEY_WRITE, REG_SZ,
    };

    const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn open_or_create(subkey: &str) -> io::Result<HKEY> {
        unsafe {
            let mut key: HKEY = ptr::null_mut();
            let path = wide(subkey);
            let ret = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                ptr::null(),
                0,
                KEY_READ | KEY_WRITE,
                ptr::null(),
                &mut key,
                ptr::null_mut(),
            );
            if ret != 0 {
                return Err(io::Error::from_raw_os_error(ret as i32));
            }
            Ok(key)
        }
    }

    pub fn get_value_in(subkey: &str, name: &str) -> io::Result<Option<String>> {
        unsafe {
            let mut key: HKEY = ptr::null_mut();
            let path = wide(subkey);
            if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_READ, &mut key) != 0 {
                return Ok(None);
            }
            let vname = wide(name);
            let mut ty: u32 = 0;
            let mut size: u32 = 0;
            let r = RegQueryValueExW(
                key,
                vname.as_ptr(),
                ptr::null(),
                &mut ty,
                ptr::null_mut(),
                &mut size,
            );
            if r != 0 || ty != REG_SZ {
                RegCloseKey(key);
                return Ok(None);
            }
            let mut buf = vec![0u16; (size as usize) / 2 + 1];
            let r2 = RegQueryValueExW(
                key,
                vname.as_ptr(),
                ptr::null(),
                &mut ty,
                buf.as_mut_ptr() as *mut u8,
                &mut size,
            );
            RegCloseKey(key);
            if r2 != 0 {
                return Ok(None);
            }
            let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            Ok(Some(String::from_utf16_lossy(&buf[..end])))
        }
    }

    pub fn set_value_in(subkey: &str, name: &str, value: &str) -> io::Result<()> {
        unsafe {
            let key = open_or_create(subkey)?;
            let vname = wide(name);
            let data = wide(value);
            let ret = RegSetValueExW(
                key,
                vname.as_ptr(),
                0,
                REG_SZ,
                data.as_ptr() as *const u8,
                (data.len() * 2) as u32,
            );
            RegCloseKey(key);
            if ret != 0 {
                return Err(io::Error::from_raw_os_error(ret as i32));
            }
            Ok(())
        }
    }

    pub fn delete_value_in(subkey: &str, name: &str) -> io::Result<()> {
        unsafe {
            let mut key: HKEY = ptr::null_mut();
            let path = wide(subkey);
            if RegOpenKeyExW(HKEY_CURRENT_USER, path.as_ptr(), 0, KEY_SET_VALUE, &mut key) != 0 {
                return Ok(());
            }
            let vname = wide(name);
            let ret = RegDeleteValueW(key, vname.as_ptr());
            RegCloseKey(key);
            // ERROR_FILE_NOT_FOUND = 2 视为成功（幂等）
            if ret != 0 && ret != 2 {
                return Err(io::Error::from_raw_os_error(ret as i32));
            }
            Ok(())
        }
    }

    pub fn delete_subkey_if_empty(subkey: &str) -> io::Result<()> {
        use windows_sys::Win32::System::Registry::RegDeleteKeyW;
        unsafe {
            let path = wide(subkey);
            let ret = RegDeleteKeyW(HKEY_CURRENT_USER, path.as_ptr());
            if ret != 0 && ret != 2 {
                return Err(io::Error::from_raw_os_error(ret as i32));
            }
            Ok(())
        }
    }

    pub fn get_value(name: &str) -> io::Result<Option<String>> {
        get_value_in(RUN_SUBKEY, name)
    }

    pub fn set_value(name: &str, value: &str) -> io::Result<()> {
        set_value_in(RUN_SUBKEY, name, value)
    }

    pub fn delete_value(name: &str) -> io::Result<()> {
        delete_value_in(RUN_SUBKEY, name)
    }
}
