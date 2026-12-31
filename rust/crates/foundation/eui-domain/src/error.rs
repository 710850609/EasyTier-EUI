//! 统一错误类型（对齐 `docs/plans/rust/10-implementation-contract.md` §1）。

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("profile not found: {0}")]
    ProfileNotFound(String),
    #[error("profile invalid: {0}")]
    ProfileInvalid(String),
    #[error("core not running: {0}")]
    CoreNotRunning(String),
    #[error("rpc not ready: {0}")]
    RpcNotReady(String),
    #[error("start failed: {0}")]
    StartFailed(String),
    #[error("cli failed: {0}")]
    CliFailed(String),
    #[error("ffi symbol missing: {0}")]
    FfiSymbolMissing(String),
    #[error("ffi call failed: {0}")]
    FfiCallFailed(String),
    #[error("unsupported: {0}")]
    Unsupported(String),
    #[error("path traversal")]
    PathTraversal,
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
