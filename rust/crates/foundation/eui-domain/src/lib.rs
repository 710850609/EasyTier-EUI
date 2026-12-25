//! `eui-domain`：领域模型、错误、ID 与纯校验规则（无平台/IO/FFI 依赖）。

mod error;
mod instance;
mod security;

pub use error::CoreError;
pub use instance::InstanceId;
pub use security::{sanitize_filename, validate_profile};
