#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""统一版本信息解析工具（本地脚本 / GitHub Actions 共用）。

读取根目录 version.env，并按「命令行 > 环境变量 > version.env > 内置默认」解析：
- build version（应用版本号）
- EasyTier 版本与 git ref
- FFI 版本（可选）
- Android versionCode

用法:
  python3 tools/package/version_info.py
  python3 tools/package/version_info.py --version 2.7.020701-999999 --et-version 2.7.1
  python3 tools/package/version_info.py --github-output
  python3 tools/package/version_info.py --get et_ref
"""

import argparse
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    load_version_defaults,
    resolve_build_version,
    resolve_et_version,
    resolve_et_ref,
    resolve_ffi_version,
    resolve_version_code,
)


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(description="解析 EasyTier-EUI 统一版本信息")
    parser.add_argument("--version", dest="build_version", default=None, help="应用版本号")
    parser.add_argument("--et-version", default=None, help="EasyTier 内核版本")
    parser.add_argument("--et-ref", default=None, help="EasyTier git ref")
    parser.add_argument("--ffi-version", default=None, help="内置 FFI 版本号（可选）")
    parser.add_argument("--version-code", default=None, help="Android versionCode")
    parser.add_argument("--github-output", action="store_true", help="写入 GITHUB_OUTPUT")
    parser.add_argument("--json", action="store_true", help="JSON 输出")
    parser.add_argument("--get", default="", help="输出单个字段: version/et_version/et_ref/ffi_version/version_code")
    args = parser.parse_args()

    build_version = resolve_build_version(args.build_version, prefix="version-info")
    et_version = resolve_et_version(args.et_version)
    et_ref = resolve_et_ref(args.et_ref, et_version=et_version)
    ffi_version = resolve_ffi_version(args.ffi_version)
    version_code = resolve_version_code(args.version_code)

    data = {
        "version": build_version,
        "et_version": et_version,
        "et_ref": et_ref,
        "ffi_version": ffi_version,
        "version_code": str(version_code),
    }

    if args.get:
        key = args.get.strip()
        if key not in data:
            print("unknown field: %s" % key, file=sys.stderr)
            raise SystemExit(2)
        sys.stdout.write(data[key] + "\n")
        return

    if args.json:
        print(json.dumps(data, ensure_ascii=False, indent=2))
        return

    lines = ["%s=%s" % (key, data[key]) for key in
             ("version", "et_version", "et_ref", "ffi_version", "version_code")]
    if args.github_output:
        output_path = os.environ.get("GITHUB_OUTPUT", "")
        if output_path:
            with open(output_path, "a", encoding="utf-8", newline="\n") as fh:
                fh.write("\n".join(lines) + "\n")
            return
    print("\n".join(lines))


if __name__ == "__main__":
    main()
