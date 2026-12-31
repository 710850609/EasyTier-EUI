//! 内存分配器调优（对齐 `backend/utils/mem_util.py`）。

/// glibc malloc arena 调优（仅 Linux glibc；其它平台跳过）。
/// `mallopt(M_ARENA_MAX, 2)`：压缩 arena 数量，抑制多线程下 malloc 内存膨胀。
/// 必须在创建任何线程前调用。
pub fn tune_allocator() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // M_ARENA_MAX = -8（musl / Android bionic 无 mallopt，跳过）
        let ret = unsafe { libc::mallopt(-8, 2) };
        if ret == 0 {
            tracing::warn!("mallopt(M_ARENA_MAX) 调用失败，跳过调优");
        } else {
            tracing::info!("内存分配器调优已生效：M_ARENA_MAX=2");
        }
    }
}
