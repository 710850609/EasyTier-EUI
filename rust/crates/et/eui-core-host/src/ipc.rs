//! 本地 IPC 传输层（契约 §5）：Windows named pipe / Unix domain socket。
//!
//! 分帧与信封类型统一复用 `eui_et::ipc`（4 字节大端长度前缀 + JSON）。

use std::io::{self, Read, Write};
use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

pub use eui_et::ipc::{
    encode_frame, read_frame, read_frame_opt, read_json_frame, unix_socket_path, write_frame,
    write_json_frame, HostOp, IpcErrorBody, IpcRequest, IpcResponse, MAX_FRAME_BYTES,
    SOCKET_REL_PATH, WINDOWS_PIPE_NAME,
};

/// 本地 IPC 端点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Endpoint {
    #[cfg(windows)]
    NamedPipe(String),
    #[cfg(unix)]
    UnixSocket(PathBuf),
}

impl Endpoint {
    /// 默认端点：Windows `\\.\pipe\easytier-eui-core-host`；Unix `<data_dir>/runtime/core-host.sock`。
    pub fn for_data_dir(data_dir: &Path) -> Self {
        #[cfg(windows)]
        {
            let _ = data_dir;
            Endpoint::NamedPipe(WINDOWS_PIPE_NAME.to_string())
        }
        #[cfg(unix)]
        {
            Endpoint::UnixSocket(unix_socket_path(data_dir))
        }
    }

    #[cfg(windows)]
    pub fn named_pipe(name: impl Into<String>) -> Self {
        Endpoint::NamedPipe(name.into())
    }

    #[cfg(unix)]
    pub fn unix_socket(path: impl Into<PathBuf>) -> Self {
        Endpoint::UnixSocket(path.into())
    }

    /// 测试隔离用随机端点，避免并行测试共享默认管道名。
    pub fn test_endpoint(tag: &str) -> Self {
        let r: u32 = rand::random();
        #[cfg(windows)]
        {
            Endpoint::NamedPipe(format!(r"\\.\pipe\easytier-eui-test-{tag}-{r}"))
        }
        #[cfg(unix)]
        {
            let _ = tag;
            Endpoint::UnixSocket(std::env::temp_dir().join(format!("eui-ch-{r}.sock")))
        }
    }
}

/// 双向字节流。
pub enum Stream {
    #[cfg(windows)]
    Pipe(std::fs::File),
    #[cfg(unix)]
    Unix(std::os::unix::net::UnixStream),
}

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            #[cfg(windows)]
            Stream::Pipe(f) => f.read(buf),
            #[cfg(unix)]
            Stream::Unix(s) => s.read(buf),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            #[cfg(windows)]
            Stream::Pipe(f) => f.write(buf),
            #[cfg(unix)]
            Stream::Unix(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            #[cfg(windows)]
            Stream::Pipe(f) => f.flush(),
            #[cfg(unix)]
            Stream::Unix(s) => s.flush(),
        }
    }
}

pub fn connect(endpoint: &Endpoint) -> io::Result<Stream> {
    match endpoint {
        #[cfg(windows)]
        Endpoint::NamedPipe(name) => win_imp::connect_pipe(name).map(Stream::Pipe),
        #[cfg(unix)]
        Endpoint::UnixSocket(path) => {
            std::os::unix::net::UnixStream::connect(path).map(Stream::Unix)
        }
    }
}

/// 快速探测 endpoint 上是否有服务在监听（不重试、不阻塞）。
pub fn endpoint_available(endpoint: &Endpoint) -> bool {
    match endpoint {
        #[cfg(windows)]
        Endpoint::NamedPipe(name) => {
            use std::os::windows::ffi::OsStrExt;
            use std::ptr::{null, null_mut};
            use windows_sys::Win32::Foundation::{
                CloseHandle, GetLastError, ERROR_PIPE_BUSY, INVALID_HANDLE_VALUE,
            };
            use windows_sys::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
            use windows_sys::Win32::Storage::FileSystem::{CreateFileW, OPEN_EXISTING};
            let wide: Vec<u16> = std::ffi::OsStr::new(name)
                .encode_wide()
                .chain(Some(0))
                .collect();
            unsafe {
                let h = CreateFileW(
                    wide.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    null(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                );
                if h != INVALID_HANDLE_VALUE && !h.is_null() {
                    CloseHandle(h);
                    true
                } else {
                    GetLastError() == ERROR_PIPE_BUSY
                }
            }
        }
        #[cfg(unix)]
        Endpoint::UnixSocket(path) => {
            use std::os::unix::fs::FileTypeExt;
            std::fs::symlink_metadata(path)
                .map(|m| m.file_type().is_socket())
                .unwrap_or(false)
        }
    }
}

#[cfg(windows)]
mod win_imp {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{FromRawHandle, RawHandle};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_FILE_NOT_FOUND, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED,
        GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{CreateFileW, OPEN_EXISTING, PIPE_ACCESS_DUPLEX};
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, WaitNamedPipeW,
        PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES,
    };

    const PIPE_BUFFER: u32 = 256 * 1024;

    fn wide(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(Some(0))
            .collect()
    }

    fn create_instance(name: &str) -> io::Result<*mut core::ffi::c_void> {
        let w = wide(name);
        unsafe {
            let h = CreateNamedPipeW(
                w.as_ptr(),
                PIPE_ACCESS_DUPLEX,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE,
                PIPE_UNLIMITED_INSTANCES,
                PIPE_BUFFER,
                PIPE_BUFFER,
                0,
                null(),
            );
            if h == INVALID_HANDLE_VALUE || h.is_null() {
                Err(io::Error::last_os_error())
            } else {
                Ok(h)
            }
        }
    }

    pub fn connect_pipe(name: &str) -> io::Result<std::fs::File> {
        let w = wide(name);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        loop {
            unsafe {
                let h = CreateFileW(
                    w.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    0,
                    null(),
                    OPEN_EXISTING,
                    0,
                    null_mut(),
                );
                if h != INVALID_HANDLE_VALUE && !h.is_null() {
                    return Ok(std::fs::File::from_raw_handle(h as RawHandle));
                }
                let err = GetLastError();
                if std::time::Instant::now() >= deadline {
                    return Err(io::Error::from_raw_os_error(err as i32));
                }
                if err == ERROR_PIPE_BUSY {
                    WaitNamedPipeW(w.as_ptr(), 200);
                } else if err == ERROR_FILE_NOT_FOUND {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                } else {
                    return Err(io::Error::from_raw_os_error(err as i32));
                }
            }
        }
    }

    pub struct Listener {
        name: String,
        handle: *mut core::ffi::c_void,
    }

    unsafe impl Send for Listener {}

    impl Listener {
        pub fn bind(endpoint: &Endpoint) -> io::Result<Self> {
            let Endpoint::NamedPipe(name) = endpoint;
            let h = create_instance(name)?;
            Ok(Self {
                name: name.clone(),
                handle: h,
            })
        }

        pub fn accept(&mut self) -> io::Result<Stream> {
            unsafe {
                let ok = ConnectNamedPipe(self.handle, null_mut());
                if ok == 0 {
                    let err = GetLastError();
                    if err != ERROR_PIPE_CONNECTED {
                        return Err(io::Error::from_raw_os_error(err as i32));
                    }
                }
                // 先预创建下一个实例再交出旧句柄，避免管道名短暂消失导致客户端连接失败。
                let next = create_instance(&self.name)?;
                let old = std::mem::replace(&mut self.handle, next);
                Ok(Stream::Pipe(std::fs::File::from_raw_handle(
                    old as RawHandle,
                )))
            }
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            unsafe {
                if !self.handle.is_null() {
                    DisconnectNamedPipe(self.handle);
                    CloseHandle(self.handle);
                    self.handle = null_mut();
                }
            }
        }
    }
}

#[cfg(unix)]
mod unix_imp {
    use super::*;
    use std::os::unix::fs::{FileTypeExt, PermissionsExt};
    use std::os::unix::net::UnixListener;

    pub struct Listener {
        inner: UnixListener,
        path: PathBuf,
    }

    impl Listener {
        pub fn bind(endpoint: &Endpoint) -> io::Result<Self> {
            let Endpoint::UnixSocket(path) = endpoint;
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            if let Ok(meta) = std::fs::symlink_metadata(path) {
                if meta.file_type().is_socket() {
                    std::fs::remove_file(path)?;
                }
            }
            let inner = UnixListener::bind(path)?;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
            inner.set_nonblocking(true)?;
            Ok(Self {
                inner,
                path: path.clone(),
            })
        }

        pub fn accept(&mut self) -> io::Result<Stream> {
            let (s, _) = self.inner.accept()?;
            s.set_nonblocking(false)?;
            Ok(Stream::Unix(s))
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            if let Ok(meta) = std::fs::symlink_metadata(&self.path) {
                if meta.file_type().is_socket() {
                    let _ = std::fs::remove_file(&self.path);
                }
            }
        }
    }
}

#[cfg(unix)]
pub use unix_imp::Listener;
#[cfg(windows)]
pub use win_imp::Listener;
