//! C ABI 类型（对齐 `ffi_adapter.py` 的 `KeyValuePair`）。

use std::ffi::c_void;

#[repr(C)]
pub struct KeyValuePair {
    pub key: *mut c_void,
    pub value: *mut c_void,
}
