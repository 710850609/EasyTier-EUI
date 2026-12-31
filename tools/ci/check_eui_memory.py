#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Linux 下测量 Rust `eui serve` 空闲 VmRSS 并执行内存门禁（默认 ≤17 MB）。

用法:
  python3 tools/ci/check_eui_memory.py --bin rust/target/release/eui --max-rss-mb 17 --idle 2
"""

import argparse
import json
import os
import re
import select
import shutil
import socket
import subprocess
import sys
import tempfile
import time


def free_port():
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def read_status(pid):
    rss_kb = hwm_kb = None
    with open("/proc/%d/status" % pid, "r", encoding="utf-8") as fh:
        for line in fh:
            if line.startswith("VmRSS:"):
                rss_kb = int(line.split()[1])
            elif line.startswith("VmHWM:"):
                hwm_kb = int(line.split()[1])
    return rss_kb, hwm_kb


def main():
    ap = argparse.ArgumentParser(description="Rust eui serve 内存门禁")
    ap.add_argument("--bin", required=True, help="eui 可执行文件（建议 release）")
    ap.add_argument("--max-rss-mb", type=float, default=17.0)
    ap.add_argument("--idle", type=float, default=2.0, help="就绪后空闲观察秒数")
    ap.add_argument("--timeout", type=float, default=15.0)
    args = ap.parse_args()

    bin_path = os.path.abspath(args.bin)
    if not os.path.isfile(bin_path):
        print("[mem-gate] 二进制不存在: %s" % bin_path, file=sys.stderr)
        return 1
    if not os.path.exists("/proc/self/status"):
        print("[mem-gate] 仅支持 Linux (/proc)", file=sys.stderr)
        return 2

    work = tempfile.mkdtemp(prefix="eui-mem-gate-")
    env = os.environ.copy()
    env["EUI_HOME"] = work
    env["EUI_HOST"] = "127.0.0.1"
    env["EUI_PORT"] = str(free_port())
    env["EUI_LOG_LEVEL"] = "warn"
    env["RUST_BACKTRACE"] = "0"

    proc = subprocess.Popen(
        [bin_path, "serve"],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        env=env,
    )
    ready = False
    logs = []
    try:
        deadline = time.time() + args.timeout
        while time.time() < deadline:
            if proc.poll() is not None:
                break
            ready_fds, _, _ = select.select([proc.stdout], [], [], 0.2)
            if not ready_fds:
                continue
            line = proc.stdout.readline()
            if not line:
                continue
            logs.append(line.rstrip())
            if "listening on" in line:
                ready = True
                break
        if not ready:
            print("[mem-gate] eui serve 未就绪: %s" % "\n".join(logs), file=sys.stderr)
            return 1
        time.sleep(args.idle)
        rss_kb, hwm_kb = read_status(proc.pid)
        if rss_kb is None:
            print("[mem-gate] 无法读取 /proc/%d/status" % proc.pid, file=sys.stderr)
            return 1
        rss_mb = rss_kb / 1024.0
        hwm_mb = (hwm_kb or rss_kb) / 1024.0
        result = {
            "pid": proc.pid,
            "VmRSS_kB": rss_kb,
            "VmHWM_kB": hwm_kb or rss_kb,
            "VmRSS_MB": round(rss_mb, 2),
            "VmHWM_MB": round(hwm_mb, 2),
            "max_rss_mb": args.max_rss_mb,
            "within_budget": rss_mb <= args.max_rss_mb,
        }
        print("[mem-gate] " + json.dumps(result, ensure_ascii=False))
        if rss_mb > args.max_rss_mb:
            print(
                "[mem-gate] FAIL: VmRSS %.2f MB > %.2f MB" % (rss_mb, args.max_rss_mb),
                file=sys.stderr,
            )
            return 1
        return 0
    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except Exception:
                proc.kill()
        if proc.stdout is not None:
            proc.stdout.close()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
