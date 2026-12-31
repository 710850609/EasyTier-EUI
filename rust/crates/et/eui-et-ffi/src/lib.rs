//! `eui-et-ffi`：EasyTier FFI 实现（libloading + C ABI）。
//!
//! `unsafe` 集中在此 crate；`catch_unwind` 捕获 panic，字符串复制后立即 `free_string`。

pub use adapter::builtin_version;
pub mod abi;
pub mod actor;
pub mod adapter;
pub mod metadata;
pub mod symbols;

use std::collections::{BTreeMap, HashSet};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::ptr::null_mut;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use eui_domain::CoreError;
use serde_json::Value;

use abi::KeyValuePair;
use symbols::{Capabilities, Symbols};

/// `collect_network_infos` 固定数组容量（对齐 `_MAX_INSTANCE_COUNT`）。
const MAX_INSTANCE_COUNT: usize = 20;

/// FFI 运行态（对齐 `ffi_adapter.py` 的 `_instance_set` 等）。
#[derive(Default)]
struct FfiState {
    instances: HashSet<String>,
}

/// `_ffi_cache` 有效期（契约 §4：TTL 1s，run/retain/版本切换后失效）。
pub const FFI_CACHE_TTL: Duration = Duration::from_secs(1);

pub struct FfiAdapter {
    _lib: Option<libloading::Library>,
    symbols: Symbols,
    state: Mutex<FfiState>,
    collect_cache: Mutex<Option<(Instant, BTreeMap<String, Value>)>>,
}

impl FfiAdapter {
    pub fn load(path: &Path) -> Result<Self, CoreError> {
        tracing::info!("Using FFI By Path: {}", path.display());
        let lib = load_library(path)?;
        let symbols = Symbols::load(&lib)?;
        tracing::info!("Loaded EasyTier FFI: {}", path.display());
        Ok(Self {
            _lib: Some(lib),
            symbols,
            state: Mutex::new(FfiState::default()),
            collect_cache: Mutex::new(None),
        })
    }

    /// 按候选顺序尝试加载动态库（非 Android：手动安装目录 → 内置目录）。
    pub fn load_first(candidates: &[std::path::PathBuf]) -> Result<Self, CoreError> {
        let mut last_err = None;
        for p in candidates {
            if !p.exists() {
                continue;
            }
            match Self::load(p) {
                Ok(a) => return Ok(a),
                Err(e) => last_err = Some(e),
            }
        }
        Err(last_err
            .unwrap_or_else(|| CoreError::FfiCallFailed("no ffi library candidate found".into())))
    }

    pub fn invalidate_cache(&self) {
        if let Ok(mut c) = self.collect_cache.lock() {
            *c = None;
        }
    }

    pub fn capabilities(&self) -> &Capabilities {
        &self.symbols.capabilities
    }

    pub fn parse_config(&self, toml: &str) -> Result<(), CoreError> {
        let c = cstring(toml)?;
        let ret = catch_unwind(|| unsafe { (self.symbols.parse_config)(c.as_ptr()) })
            .map_err(|_| CoreError::FfiCallFailed("parse_config panicked".into()))?;
        check(ret, || self.last_error()).inspect_err(|e| {
            tracing::error!("parse_config failed: {e}");
        })
    }

    pub fn run_network_instance(&self, toml: &str) -> Result<(), CoreError> {
        let c = cstring(toml)?;
        let ret = catch_unwind(|| unsafe { (self.symbols.run_network_instance)(c.as_ptr()) })
            .map_err(|_| CoreError::FfiCallFailed("run_network_instance panicked".into()))?;
        if ret == 0 {
            self.invalidate_cache();
        }
        check(ret, || self.last_error())
    }

    pub fn retain_network_instance(&self, names: &[String]) -> Result<(), CoreError> {
        let c_names: Vec<CString> = names
            .iter()
            .map(|n| {
                CString::new(n.as_str()).map_err(|_| CoreError::FfiCallFailed("nul in name".into()))
            })
            .collect::<Result<_, _>>()?;
        let ptrs: Vec<*const c_char> = c_names.iter().map(|c| c.as_ptr()).collect();
        let ret = catch_unwind(|| unsafe {
            (self.symbols.retain_network_instance)(ptrs.as_ptr(), ptrs.len())
        })
        .map_err(|_| CoreError::FfiCallFailed("retain_network_instance panicked".into()))?;
        if ret == 0 {
            self.invalidate_cache();
        }
        check(ret, || self.last_error()).inspect_err(|e| {
            tracing::error!("_retain_instances failed: {e}");
        })
    }

    pub fn set_tun_fd(&self, instance: &str, fd: c_int) -> Result<(), CoreError> {
        tracing::info!("set_tun_fd {instance} {fd}");
        let c = cstring(instance)?;
        let ret = catch_unwind(|| unsafe { (self.symbols.set_tun_fd)(c.as_ptr(), fd) })
            .map_err(|_| CoreError::FfiCallFailed("set_tun_fd panicked".into()))?;
        check(ret, || self.last_error()).inspect_err(|e| {
            tracing::warn!("set_tun_fd runtime error for {instance}: {e}");
        })
    }

    /// 带 1s TTL 缓存的 `collect_network_infos`（契约 `_ffi_cache`）。
    pub fn collect_network_infos(&self) -> Result<BTreeMap<String, Value>, CoreError> {
        if let Ok(c) = self.collect_cache.lock() {
            if let Some((at, map)) = c.as_ref() {
                if at.elapsed() < FFI_CACHE_TTL {
                    return Ok(map.clone());
                }
            }
        }
        let fresh = self.collect_network_infos_raw()?;
        if let Ok(mut c) = self.collect_cache.lock() {
            *c = Some((Instant::now(), fresh.clone()));
        }
        Ok(fresh)
    }

    /// 不经过缓存的 `collect_network_infos`：返回 `{实例名: NetworkInstanceInfo JSON}` 并 `free_string`。
    pub fn collect_network_infos_raw(&self) -> Result<BTreeMap<String, Value>, CoreError> {
        let mut arr: Vec<KeyValuePair> = (0..MAX_INSTANCE_COUNT)
            .map(|_| KeyValuePair {
                key: null_mut(),
                value: null_mut(),
            })
            .collect();

        let ret = catch_unwind(|| unsafe {
            (self.symbols.collect_network_infos)(arr.as_mut_ptr(), arr.len())
        })
        .map_err(|_| CoreError::FfiCallFailed("collect_network_infos panicked".into()))?;
        // 真实 FFI 契约：成功返回写入的实例条数（>= 0），失败返回负数（通常 -1）。
        if ret < 0 {
            let err = self.last_error();
            tracing::error!("_collect_via_raw_ffi failed: {err}");
            return Err(err);
        }
        let count = (ret as usize).min(arr.len());

        let mut out = BTreeMap::new();
        for pair in arr.into_iter().take(count) {
            if pair.key.is_null() {
                continue;
            }
            // 复制为 Rust 拥有，再释放 C 侧。
            let key = unsafe { CStr::from_ptr(pair.key as *const c_char) }
                .to_string_lossy()
                .into_owned();
            let val = if pair.value.is_null() {
                String::new()
            } else {
                unsafe { CStr::from_ptr(pair.value as *const c_char) }
                    .to_string_lossy()
                    .into_owned()
            };
            unsafe {
                (self.symbols.free_string)(pair.key);
                if !pair.value.is_null() {
                    (self.symbols.free_string)(pair.value);
                }
            }
            out.insert(key, serde_json::from_str(&val).unwrap_or(Value::Null));
        }
        Ok(out)
    }

    /// 可选 `call_json_rpc`（v2.7.0+）。
    pub fn call_json_rpc(
        &self,
        service: &str,
        method: &str,
        domain: &str,
        payload: &str,
    ) -> Result<String, CoreError> {
        let f = self
            .symbols
            .call_json_rpc
            .ok_or_else(|| CoreError::Unsupported("call_json_rpc not available".into()))?;
        let svc = cstring(service)?;
        let mtd = cstring(method)?;
        let dom = cstring(domain)?;
        let pld = cstring(payload)?;
        let mut out: *mut c_char = null_mut();
        let ret = catch_unwind(|| unsafe {
            f(
                svc.as_ptr(),
                mtd.as_ptr(),
                dom.as_ptr(),
                pld.as_ptr(),
                &mut out,
            )
        })
        .map_err(|_| CoreError::FfiCallFailed("call_json_rpc panicked".into()))?;
        if ret != 0 {
            let err = self.last_error();
            tracing::error!("call_json_rpc runtime error: {err}");
            return Err(err);
        }
        if out.is_null() {
            return Ok(String::new());
        }
        unsafe {
            let s = CStr::from_ptr(out).to_string_lossy().into_owned();
            (self.symbols.free_string)(out as *mut c_void);
            Ok(s)
        }
    }

    /// 读取并释放 FFI 最后错误消息。
    pub fn last_error(&self) -> CoreError {
        unsafe {
            let mut ptr: *mut c_char = null_mut();
            (self.symbols.get_error_msg)(&mut ptr);
            if ptr.is_null() {
                return CoreError::FfiCallFailed("unknown ffi error".into());
            }
            let msg = CStr::from_ptr(ptr).to_string_lossy().into_owned();
            (self.symbols.free_string)(ptr as *mut c_void);
            CoreError::FfiCallFailed(msg)
        }
    }
}

fn cstring(s: &str) -> Result<CString, CoreError> {
    CString::new(s).map_err(|_| CoreError::FfiCallFailed("nul byte in string".into()))
}

/// 加载动态库。Windows 用 `LOAD_WITH_ALTERED_SEARCH_PATH`，使库能解析同目录依赖
/// （如 `packet.dll`、`easytier-web.dll`）。
#[cfg(windows)]
fn load_library(path: &Path) -> Result<libloading::Library, CoreError> {
    use libloading::os::windows::LOAD_WITH_ALTERED_SEARCH_PATH;
    unsafe {
        libloading::os::windows::Library::load_with_flags(path, LOAD_WITH_ALTERED_SEARCH_PATH)
            .map(Into::into)
            .map_err(|e| CoreError::FfiCallFailed(format!("load lib {}: {e}", path.display())))
    }
}

#[cfg(not(windows))]
fn load_library(path: &Path) -> Result<libloading::Library, CoreError> {
    unsafe {
        libloading::Library::new(path)
            .map_err(|e| CoreError::FfiCallFailed(format!("load lib {}: {e}", path.display())))
    }
}

fn check(ret: c_int, err: impl FnOnce() -> CoreError) -> Result<(), CoreError> {
    if ret != 0 {
        Err(err())
    } else {
        Ok(())
    }
}

fn catch_unwind<F: FnOnce() -> c_int>(f: F) -> Result<c_int, ()> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::{c_char, c_int, c_void};
    use symbols::Capabilities;

    // 同一模块（同一 std/panic 运行时）内的 C-unwind 符号 panic：验证 FfiAdapter 的 catch_unwind 包装。
    unsafe extern "C-unwind" fn panic_i32(_p: *const c_char) -> c_int {
        panic!("unit-test parse/run panic");
    }
    unsafe extern "C-unwind" fn panic_retain(_p: *const *const c_char, _n: usize) -> c_int {
        panic!("unit-test retain panic");
    }
    unsafe extern "C-unwind" fn panic_collect(_a: *mut KeyValuePair, _n: usize) -> c_int {
        panic!("unit-test collect panic");
    }
    unsafe extern "C-unwind" fn panic_tun(_p: *const c_char, _fd: c_int) -> c_int {
        panic!("unit-test tun panic");
    }
    unsafe extern "C-unwind" fn noop_err(out: *mut *mut c_char) {
        if !out.is_null() {
            *out = null_mut();
        }
    }
    unsafe extern "C-unwind" fn noop_free(_p: *mut c_void) {}
    unsafe extern "C-unwind" fn panic_rpc(
        _s: *const c_char,
        _m: *const c_char,
        _d: *const c_char,
        _p: *const c_char,
        _out: *mut *mut c_char,
    ) -> c_int {
        panic!("unit-test rpc panic");
    }

    #[test]
    fn ffi_adapter_catch_unwind_converts_local_panics_to_errors() {
        let symbols = Symbols {
            capabilities: Capabilities {
                call_json_rpc: true,
                config_server_client: false,
            },
            parse_config: panic_i32,
            run_network_instance: panic_i32,
            retain_network_instance: panic_retain,
            collect_network_infos: panic_collect,
            set_tun_fd: panic_tun,
            get_error_msg: noop_err,
            free_string: noop_free,
            call_json_rpc: Some(panic_rpc),
        };
        let adapter = FfiAdapter {
            _lib: None,
            symbols,
            state: Mutex::new(FfiState::default()),
            collect_cache: Mutex::new(None),
        };

        assert!(matches!(
            adapter.parse_config("instance_name = \"x\""),
            Err(CoreError::FfiCallFailed(_))
        ));
        assert!(matches!(
            adapter.run_network_instance("instance_name = \"x\""),
            Err(CoreError::FfiCallFailed(_))
        ));
        assert!(matches!(
            adapter.retain_network_instance(&["x".to_string()]),
            Err(CoreError::FfiCallFailed(_))
        ));
        assert!(matches!(
            adapter.set_tun_fd("x", 1),
            Err(CoreError::FfiCallFailed(_))
        ));
        assert!(matches!(
            adapter.collect_network_infos_raw(),
            Err(CoreError::FfiCallFailed(_))
        ));
        assert!(matches!(
            adapter.call_json_rpc("s", "m", "d", "{}"),
            Err(CoreError::FfiCallFailed(_))
        ));
        // collect 缓存路径同样返回 Err 而不 panic 外泄。
        assert!(adapter.collect_network_infos().is_err());
        assert_eq!(
            adapter.last_error().to_string(),
            "ffi call failed: unknown ffi error"
        );
    }

    #[test]
    fn catch_unwind_catches_c_unwind_panic_in_same_runtime() {
        unsafe extern "C-unwind" fn boom() -> c_int {
            panic!("simulated ffi panic");
        }
        let r = catch_unwind(|| unsafe { boom() });
        assert_eq!(r, Err(()));
    }

    #[test]
    fn ffi_error_paths_map_to_core_error_variants() {
        // 非零返回映射 last_error；NUL 输入拒绝不进入 C ABI。
        let err = cstring("a\0b").unwrap_err();
        assert!(matches!(err, CoreError::FfiCallFailed(_)));
    }
}
