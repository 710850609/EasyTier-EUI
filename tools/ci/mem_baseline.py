#!/usr/bin/env python3
"""测量 Python 后端 `eui serve`（控制面）空闲内存基线。

用法（glibc Linux 目标，例如 WSL）：
  <backend>/.venv-linux/bin/python3 tools/ci/mem_baseline.py \
      --python <backend>/.venv-linux/bin/python3 \
      --backend <backend-dir> \
      --idle 30

流程：子进程启动 main_noui.start_server()（127.0.0.1:PORT），等待 READY，
空闲 --idle 秒后读取 /proc/<pid>/status 的 VmRSS / VmHWM，再等 10s 确认稳定，最后退出子进程。
"""
import argparse
import os
import subprocess
import sys
import time


def vm(pid):
    rss = hwm = None
    try:
        with open(f"/proc/{pid}/status") as f:
            for line in f:
                if line.startswith("VmRSS:"):
                    rss = int(line.split()[1])  # kB
                elif line.startswith("VmHWM:"):
                    hwm = int(line.split()[1])
    except Exception:
        pass
    return rss, hwm


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--python", required=True, help="Linux venv python3 路径")
    ap.add_argument("--backend", required=True, help="backend 目录（含 main_noui.py）")
    ap.add_argument("--port", type=int, default=15678)
    ap.add_argument("--idle", type=int, default=30, help="空闲等待秒数")
    args = ap.parse_args()

    here = os.path.dirname(os.path.abspath(__file__))
    server = os.path.join(here, "mem_baseline_server.py")

    child = subprocess.Popen(
        [args.python, server, str(args.port)],
        cwd=args.backend,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )

    ready = False
    deadline = time.time() + 60
    while time.time() < deadline:
        line = child.stdout.readline()
        if not line:
            if child.poll() is not None:
                print("[server exited early]", flush=True)
                print(child.stdout.read(), flush=True)
                sys.exit(1)
            continue
        print("[server]", line.rstrip(), flush=True)
        if line.startswith("READY"):
            ready = True
            break
    if not ready:
        print("server not ready in time", flush=True)
        child.kill()
        sys.exit(1)

    pid = child.pid
    print(f"[measure] idle {args.idle}s ...", flush=True)
    time.sleep(args.idle)
    rss, hwm = vm(pid)
    print(f"RESULT VmRSS_kB={rss} VmHWM_kB={hwm} VmRSS_MB={round(rss / 1024, 1)} VmHWM_MB={round(hwm / 1024, 1)}", flush=True)

    print("[measure] stability +10s ...", flush=True)
    time.sleep(10)
    rss2, hwm2 = vm(pid)
    print(f"STABLE VmRSS_kB={rss2} VmHWM_kB={hwm2} VmRSS_MB={round(rss2 / 1024, 1)} VmHWM_MB={round(hwm2 / 1024, 1)}", flush=True)

    child.terminate()
    try:
        child.wait(timeout=5)
    except Exception:
        child.kill()


if __name__ == "__main__":
    main()
