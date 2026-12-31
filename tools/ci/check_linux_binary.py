#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""检查 Linux 发行二进制基线。

- musl（Linux 无头 `eui`）：必须静态链接且无动态 `NEEDED` 依赖。
- glibc（Linux 桌面 `eui-desktop`）：动态依赖最高 `GLIBC_*` 符号版本不得超过
  项目固定的桌面基线 `2.35`（Ubuntu 22.04）。该基线固化在本脚本中，不提供
  命令行覆盖，打包脚本也不允许跳过。

用法:
  python3 tools/ci/check_linux_binary.py <eui-binary> --libc musl
  python3 tools/ci/check_linux_binary.py <eui-desktop-binary> --libc glibc
  python3 tools/ci/check_linux_binary.py <binary> --libc glibc --json
"""

import argparse
import json
import re
import subprocess
import sys

# Linux 桌面 Tauri 2 固定构建基线：Ubuntu 22.04 / glibc 2.35。
# Tauri 2 需要 WebKitGTK 4.1 (>= 2.40) + libsoup3，Debian 10 (glibc 2.28)
# 不具备这些运行库，因此桌面版最低支持 glibc 2.35；不得通过参数放宽。
LINUX_DESKTOP_MAX_GLIBC = (2, 35)
LINUX_DESKTOP_MAX_GLIBC_TEXT = "2.35"

NEEDED_RE = re.compile(r"\(NEEDED\)\s+Shared library: \[([^\]]+)\]")
GLIBC_NAME_RE = re.compile(r"Name:\s*GLIBC_(\d+(?:\.\d+)+)")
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


def parse_version_tuple(text):
    return tuple(int(part) for part in str(text).split("."))


def format_version_tuple(parts):
    return ".".join(str(part) for part in parts)


def check_glibc_symbols(binary):
    rc, out, err = run(["readelf", "--version-info", str(binary)])
    if rc != 0:
        return [], ("readelf --version-info 失败: " + err.strip()).strip()
    versions = []
    for match in GLIBC_NAME_RE.finditer(out):
        versions.append(parse_version_tuple(match.group(1)))
    unique = sorted(set(versions))
    return unique, None


def check_common(binary, libc, problems, warnings):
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
    return result, file_text, needed


def check_musl(binary):
    problems = []
    warnings = []
    result, file_text, needed = check_common(binary, "musl", problems, warnings)
    if needed:
        problems.append("musl 无头产物必须静态链接，但存在 NEEDED: " + ", ".join(needed))
    if "statically linked" not in file_text and "static-pie" not in file_text:
        problems.append("file 未标记 statically linked/static-pie: " + file_text)
    bad = forbidden_hits(needed)
    if bad:
        problems.append("存在禁止的动态依赖: " + ", ".join(bad))
    result["ok"] = not problems
    result["problems"] = problems
    result["warnings"] = warnings
    return result


def check_glibc(binary):
    problems = []
    warnings = []
    result, _file_text, needed = check_common(binary, "glibc", problems, warnings)
    versions, error = check_glibc_symbols(binary)
    if error:
        problems.append(error)
    max_version = versions[-1] if versions else None
    result["max_glibc_required"] = format_version_tuple(max_version) if max_version else ""
    result["max_glibc_limit"] = LINUX_DESKTOP_MAX_GLIBC_TEXT
    if not needed:
        warnings.append("未发现动态依赖 NEEDED（请确认产物确为动态链接）")
    if max_version and max_version > LINUX_DESKTOP_MAX_GLIBC:
        problems.append(
            "GLIBC 符号版本超限: 需要 %s，项目桌面基线为 %s"
            % (format_version_tuple(max_version), LINUX_DESKTOP_MAX_GLIBC_TEXT)
        )
    if not versions and not error:
        warnings.append("未发现 GLIBC_* 版本依赖符号")
    result["ok"] = not problems
    result["problems"] = problems
    result["warnings"] = warnings
    return result


def main():
    parser = argparse.ArgumentParser(description="Linux 发行二进制基线检查")
    parser.add_argument("binary", help="可执行文件路径")
    parser.add_argument(
        "--libc",
        choices=("musl", "glibc"),
        default="musl",
        help="目标 libc 形态：musl（无头静态，默认）或 glibc（桌面固定基线 2.35）",
    )
    parser.add_argument("--json", action="store_true", help="输出 JSON")
    args = parser.parse_args()
    if args.libc == "glibc":
        res = check_glibc(args.binary)
    else:
        res = check_musl(args.binary)
    if args.json:
        print(json.dumps(res, ensure_ascii=False, indent=2))
    else:
        if res["libc"] == "glibc":
            print(
                "[linux-check] libc=glibc ok=%s max_required=%s limit=%s"
                % (
                    res["ok"],
                    res.get("max_glibc_required") or "(none)",
                    res.get("max_glibc_limit"),
                )
            )
        else:
            print("[linux-check] libc=musl ok=%s" % res["ok"])
        print("  needed=%s" % (", ".join(res["needed"]) or "(none)"))
        for item in res["problems"]:
            print("  ERROR: " + item)
        for item in res["warnings"]:
            print("  WARN: " + item)
    return 0 if res["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
