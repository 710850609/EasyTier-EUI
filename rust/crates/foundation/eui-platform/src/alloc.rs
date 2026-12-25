//! 内存分配器调优（对齐 `backend/utils/mem_util.py`）。

/// glibc malloc arena 调优（仅 Linux glibc；其它平台跳过）。
/// `mallopt(M_ARENA_MAX, 2)`：压缩 arena 数量，抑制多线程下 malloc 内存膨胀。
/// 必须在创建任何线程前调用。
pub fn tune_allocator() {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    unsafe {
        // M_ARENA_MAX = -8（musl / Android bionic 无 mallopt，跳过）
        libc::mallopt(-8, 2);
    }
}
