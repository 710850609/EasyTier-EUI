#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""检查 Linux `eui` 二进制的 glibc 符号上限与动态依赖（musl 必须为静态产物）。

用法:
  python3 tools/ci/check_linux_binary.py <eui-binary> --libc glibc --max-glibc 2.28
  python3 tools/ci/check_linux_binary.py <eui-binary> --libc musl
  python3 tools/ci/check_linux_binary.py <eui-binary> --libc glibc --json
"""

import argparse
import json
import re
import subprocess
import sys

GLIBC_RE = re.compile(r"GLIBC_(\d+)\.(\d+)")
NEEDED_RE = re.compile(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]")
ALLOWED_PREFIXES = (
    "libc.so.",
    "libm.so.",
    "libdl.so.",
    "libpthread.so.",
    "librt.so.",
    "libgcc_s.so.",
    "ld-linux",
)
FORBIDDEN = (
    "gtk",
    "gdk",
    "webkit",
    "gobject",
    "glib-2.0",
    "gio-2.0",
    "x11",
    "wayland",
    "libqt",
    "sqlite",
    "libssl",
    "libcrypto",
)


def run(cmd):
    proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
    out, err = proc.communicate()
    return proc.returncode, out.decode("utf-8", "replace"), err.decode("utf-8", "replace")


def forbidden_hits(needed):
    return [lib for lib in needed if any(tok in lib.lower() for tok in FORBIDDEN)]


def check(binary, libc, max_glibc):
    problems = []
    warnings = []
    rc, file_out, file_err = run(["file", "-b", str(binary)])
    file_text = file_out.strip()
    if rc != 0:
        problems.append("file 失败: " + file_err.strip())
    rc_dyn, dyn_out, _ = run(["readelf", "-d", str(binary)])
    needed = NEEDED_RE.findall(dyn_out) if rc_dyn == 0 else []
    rc_hdr, hdr_out, _ = run(["readelf", "-h", str(binary)])
    if rc_hdr != 0 or "ELF" not in hdr_out:
        problems.append("readelf -h 未能解析 ELF")
    if "ELF" not in file_text:
        problems.append("不是 ELF 文件: " + file_text)

    result = {
        "binary": str(binary),
        "libc": libc,
        "file": file_text,
        "needed": needed,
    }
    if libc == "musl":
        if needed:
            problems.append("musl 产物必须静态链接，但存在 NEEDED: " + ", ".join(needed))
        if "statically linked" not in file_text and "static-pie" not in file_text:
            problems.append("file 未标记 statically linked/static-pie: " + file_text)
        bad = forbidden_hits(needed)
        if bad:
            problems.append("存在禁止的动态依赖: " + ", ".join(bad))
    else:
        rc_ver, ver_out, _ = run(["readelf", "--version-info", str(binary)])
        versions = sorted(set(GLIBC_RE.findall(ver_out))) if rc_ver == 0 else []
        versions = sorted((int(a), int(b)) for a, b in versions)
        result["glibc_versions"] = ["%d.%d" % v for v in versions]
        result["max_glibc"] = "%d.%d" % versions[-1] if versions else None
        result["max_glibc_allowed"] = max_glibc
        limit = tuple(int(x) for x in max_glibc.split(".", 1))
        if not versions:
            problems.append("未发现 GLIBC 版本符号")
        elif versions[-1] > limit:
            problems.append("最高 GLIBC 符号版本 %d.%d 超过基线 %s" % (versions[-1] + (max_glibc,)))
        if not needed:
            problems.append("glibc 产物缺少动态依赖信息")
        for lib in needed:
            low = lib.lower()
            if any(tok in low for tok in FORBIDDEN):
                problems.append("存在禁止的动态依赖: " + lib)
            elif not any(low.startswith(p) for p in ALLOWED_PREFIXES):
                warnings.append("非白名单基础依赖: " + lib)
    result["ok"] = not problems
    result["problems"] = problems
    result["warnings"] = warnings
    return result


def main():
    parser = argparse.ArgumentParser(description="Linux eui 二进制 glibc/musl 依赖检查")
    parser.add_argument("binary", help="eui 可执行文件路径")
    parser.add_argument("--libc", choices=["glibc", "musl"], required=True)
    parser.add_argument("--max-glibc", default="2.28", help="glibc 最高符号版本基线")
    parser.add_argument("--json", action="store_true", help="输出 JSON")
    args = parser.parse_args()
    res = check(args.binary, args.libc, args.max_glibc)
    if args.json:
        print(json.dumps(res, ensure_ascii=False, indent=2))
    else:
        print("[linux-check] libc=%s ok=%s" % (args.libc, res["ok"]))
        if res.get("max_glibc"):
            print("  max_glibc=%s allowed=%s" % (res["max_glibc"], res["max_glibc_allowed"]))
        print("  needed=%s" % (", ".join(res["needed"]) or "(none)"))
        for item in res["problems"]:
            print("  ERROR: " + item)
        for item in res["warnings"]:
            print("  WARN: " + item)
    return 0 if res["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
