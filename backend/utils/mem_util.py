#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""内存分配器调优。

仅针对 glibc 系统（Debian/Ubuntu/fnOS 等）生效，用于抑制
``ThreadingMixIn`` 每请求一线程模型下的 malloc arena 膨胀。

背景
----
glibc 默认允许 ``8 × CPU 核数`` 个 per-thread arena。每个线程退出后
其 arena 不会归还 OS，而会被后续线程复用并继续扩张。实测在 4 核机器上
（arena 上限 32）长时间轮询后单个 arena 可涨到 5MB，累计 26MB 常驻内存，
使服务端 RSS 从 35MB 涨到 63MB。

``mallopt(M_ARENA_MAX, 2)`` 把 arena 数量压到 2 个，碎片集中到少数
arena 中，实测压测后 arena 内存从 3.9MB 降到 0.5MB。

平台差异
--------
============================  ==========================  ==========
平台                          分配器                       是否处理
============================  ==========================  ==========
Linux + glibc                 glibc malloc                是
Linux + musl（Alpine）        musl                         否，无 arena 机制
Windows                       NT Heap                      否，无 arena 机制
macOS                         libmalloc                    否，无 arena 机制
Android                       bionic (scudo/jemalloc)      否，无 mallopt
============================  ==========================  ==========

因此本模块在非 glibc 平台直接跳过，不做任何兜底尝试——这些平台的
分配器不存在本模块要解决的问题。

调用时机
--------
必须在创建任何线程之前调用。glibc 在 ``pthread_create`` 时按需分配
arena，已存在的 arena 无法通过后续 ``mallopt`` 收回。进程启动早期
（HTTP 服务、监控线程、下载线程启动前）调用即可。
"""
import ctypes
import logging
import os
import sys
from typing import Optional

logger = logging.getLogger(__name__)

# glibc <malloc.h> 中的 mallopt 参数（负数，来自 glibc 源码 malloc/malloc.h）
_M_ARENA_MAX = -8
_M_TRIM_THRESHOLD = -1

# 是否已执行过调优，避免重复调用
_applied = False

# 调优结果 (ok, detail)，供 log_result() 在日志就绪后补发
_result: Optional[tuple] = None


def _load_glibc() -> Optional[ctypes.CDLL]:
    """加载 glibc 并确认 mallopt 可用；非 glibc 平台返回 None。

    三重判定，任一不满足即视为非 glibc：

    1. 平台必须是 linux（排除 Windows/macOS）
    2. ``libc.so.6`` 必须能加载（musl 只有 ``ld-musl-*.so.1``，
       Android bionic 只有 ``libc.so``，两者都会 OSError）
    3. ``gnu_get_libc_version`` 必须存在（glibc 专有符号，bionic 没有）

    用符号探测而不是 ``sys.platform``，因为 Alpine 容器的 ``sys.platform``
    同样是 ``linux``，但它既没有 arena 机制也没有 mallopt。
    """
    if not sys.platform.startswith('linux'):
        return None
    try:
        libc = ctypes.CDLL('libc.so.6')
    except OSError:
        # musl 系统没有 libc.so.6（是 ld-musl-*.so.1）
        # Android bionic 只有 libc.so
        return None
    if not hasattr(libc, 'mallopt'):
        return None
    # gnu_get_libc_version 是 glibc 专有，可排除其他实现同名符号的情况
    if not hasattr(libc, 'gnu_get_libc_version'):
        return None
    return libc


def _detect_glibc_version() -> str:
    """尽力获取 glibc 版本，仅用于日志。"""
    try:
        libc = ctypes.CDLL('libc.so.6')
        libc.gnu_get_libc_version.restype = ctypes.c_char_p
        raw = libc.gnu_get_libc_version()
        return raw.decode('utf-8', 'replace') if raw else ''
    except Exception:
        return ''


def tune_allocator(arena_max: int = 2, trim_threshold: Optional[int] = None) -> bool:
    """调优 glibc 内存分配器，仅 glibc 生效。

    :param arena_max: arena 数量上限，默认 2。设为 1 会完全串行化 malloc，
        高并发下锁竞争明显；2 是内存与吞吐的平衡点。
    :param trim_threshold: 可选，动态调整 mmap 阈值（字节）。默认不改动，
        因为实测对 arena 碎片无帮助（大块分配本就走 mmap 并在 free 时归还）。
    :return: 是否实际应用了调优。
    """
    global _applied
    if _applied:
        return True

    libc = _load_glibc()
    if libc is None:
        logger.debug(
            '内存分配器调优跳过：非 glibc 平台（platform=%s, IS_ANDROID=%s）',
            sys.platform, 'ANDROID_ROOT' in os.environ)
        _applied = True
        return False

    version = _detect_glibc_version()
    try:
        rc_arena = libc.mallopt(_M_ARENA_MAX, int(arena_max))
    except Exception as e:
        logger.warning('mallopt(M_ARENA_MAX) 调用失败，跳过调优: %s', e)
        _applied = True
        return False

    detail = f'glibc {version or "?"}: mallopt(M_ARENA_MAX, {arena_max})={rc_arena}'
    if trim_threshold:
        try:
            rc_trim = libc.mallopt(_M_TRIM_THRESHOLD, int(trim_threshold))
            detail += f', mallopt(M_TRIM_THRESHOLD, {trim_threshold})={rc_trim}'
        except Exception as e:
            detail += f', M_TRIM_THRESHOLD 失败: {e}'

    global _result
    _result = (bool(rc_arena), detail)
    if rc_arena:
        logger.info('内存分配器调优已生效：%s', detail)
    else:
        # mallopt 返回 0 表示参数被拒绝（例如 arena_max 非法）
        logger.warning('mallopt 返回失败，arena 限制未生效：%s', detail)

    _applied = True
    return bool(rc_arena)


def log_result() -> None:
    """补发调优结果。

    ``tune_allocator()`` 通常在 ``log_util.setup_log()`` 之前被调用
    （必须早于线程创建），此时日志 handler 尚未挂上，日志会丢失。
    各入口在 setup_log 之后调用本函数，把结果补写到日志里。
    """
    if _result is None:
        return
    ok, detail = _result
    if ok:
        logger.info('内存分配器调优已生效：%s', detail)
    else:
        logger.warning('内存分配器调优未生效：%s', detail)


def trim_heap() -> bool:
    """把 glibc 主堆顶部的空闲页归还 OS。

    注意：实测对 arena 碎片几乎无效（< 1MB），仅建议在大文件下载/解压
    完成后调用一次，用于归还大块 mmap 残留。不要定时轮询调用。
    """
    libc = _load_glibc()
    if libc is None or not hasattr(libc, 'malloc_trim'):
        return False
    try:
        return bool(libc.malloc_trim(0))
    except Exception:
        return False
