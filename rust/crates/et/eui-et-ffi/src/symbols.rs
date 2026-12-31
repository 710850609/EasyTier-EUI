//! FFI 符号声明 + 能力探测（对齐 `ffi_adapter.py` 的 `REQUIRED_SYMBOLS` / 可选符号）。

use std::ffi::{c_char, c_int, c_void};

use eui_domain::CoreError;

use crate::abi::KeyValuePair;

pub type FnParseConfig = unsafe extern "C-unwind" fn(*const c_char) -> c_int;
pub type FnRunNetworkInstance = unsafe extern "C-unwind" fn(*const c_char) -> c_int;
pub type FnRetainNetworkInstance =
    unsafe extern "C-unwind" fn(*const *const c_char, usize) -> c_int;
pub type FnCollectNetworkInfos = unsafe extern "C-unwind" fn(*mut KeyValuePair, usize) -> c_int;
pub type FnSetTunFd = unsafe extern "C-unwind" fn(*const c_char, c_int) -> c_int;
pub type FnGetErrorMsg = unsafe extern "C-unwind" fn(*mut *mut c_char);
pub type FnFreeString = unsafe extern "C-unwind" fn(*mut c_void);
pub type FnCallJsonRpc = unsafe extern "C-unwind" fn(
    *const c_char,
    *const c_char,
    *const c_char,
    *const c_char,
    *mut *mut c_char,
) -> c_int;

/// 必需符号：缺失则加载失败。
pub const REQUIRED_SYMBOLS: &[&str] = &[
    "parse_config",
    "run_network_instance",
    "retain_network_instance",
    "collect_network_infos",
    "set_tun_fd",
    "get_error_msg",
    "free_string",
];

/// 可选符号：缺失记能力位，对应接口返回"版本不支持"。
pub const OPTIONAL_SYMBOLS: &[&str] = &[
    "call_json_rpc",
    "start_config_server_client",
    "stop_config_server_client",
    "is_config_server_client_connected",
];

#[derive(Debug, Clone, Default)]
pub struct Capabilities {
    pub call_json_rpc: bool,
    pub config_server_client: bool,
}

pub struct Symbols {
    pub capabilities: Capabilities,
    pub parse_config: FnParseConfig,
    pub run_network_instance: FnRunNetworkInstance,
    pub retain_network_instance: FnRetainNetworkInstance,
    pub collect_network_infos: FnCollectNetworkInfos,
    pub set_tun_fd: FnSetTunFd,
    pub get_error_msg: FnGetErrorMsg,
    pub free_string: FnFreeString,
    pub call_json_rpc: Option<FnCallJsonRpc>,
}

impl Symbols {
    pub fn load(lib: &libloading::Library) -> Result<Self, CoreError> {
        unsafe {
            macro_rules! required {
                ($name:literal, $ty:ty) => {
                    *lib.get::<$ty>($name.as_bytes())
                        .map_err(|_| CoreError::FfiSymbolMissing($name.to_string()))?
                };
            }
            macro_rules! optional {
                ($name:literal, $ty:ty) => {
                    lib.get::<$ty>($name.as_bytes()).ok().map(|s| *s)
                };
            }

            let call_json_rpc: Option<FnCallJsonRpc> = optional!("call_json_rpc", FnCallJsonRpc);
            let has_config_server = lib
                .get::<unsafe extern "C-unwind" fn() -> c_int>(b"start_config_server_client")
                .is_ok();

            Ok(Self {
                capabilities: Capabilities {
                    call_json_rpc: call_json_rpc.is_some(),
                    config_server_client: has_config_server,
                },
                parse_config: required!("parse_config", FnParseConfig),
                run_network_instance: required!("run_network_instance", FnRunNetworkInstance),
                retain_network_instance: required!(
                    "retain_network_instance",
                    FnRetainNetworkInstance
                ),
                collect_network_infos: required!("collect_network_infos", FnCollectNetworkInfos),
                set_tun_fd: required!("set_tun_fd", FnSetTunFd),
                get_error_msg: required!("get_error_msg", FnGetErrorMsg),
                free_string: required!("free_string", FnFreeString),
                call_json_rpc,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn required_symbol_list_matches_python() {
        assert_eq!(
            REQUIRED_SYMBOLS,
            &[
                "parse_config",
                "run_network_instance",
                "retain_network_instance",
                "collect_network_infos",
                "set_tun_fd",
                "get_error_msg",
                "free_string",
            ]
        );
    }
}
