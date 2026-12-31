#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""统一版本信息解析工具（本地脚本 / GitHub Actions 共用）。

读取根目录 version.env，并按「命令行 > 环境变量 > version.env」解析：
- EUI_APP_VERSION：应用主版本版本线（X.Y，第二段必须为奇数；预发布保持奇数，稳定版自动 +1 为偶数）
- EUI_ET_VERSION：EasyTier 内核版本（编码为第 3 段 6 位 base36；FFI 源码 ref 自动使用 v<et_version>）
- EUI_PRERELEASE：是否预发布（true 时所有平台产物都追加第 4 段分钟时间戳；false 时第二段自动 +1 为偶数）
- EUI_ANDROID_VERSION_CODE：Android versionCode（兼容旧别名 EUI_VERSION_CODE / ANDROID_VERSION_CODE）

输出字段：version、app_version、changelog_version、et_version、prerelease、android_version_code。

最终应用版本号格式：
- 预发布：<X.奇数>.<base36_6(ET)>-<分钟时间戳>
- 稳定版：<X.偶数>.<base36_6(ET)>

用法:
  python3 tools/package/version_info.py
  python3 tools/package/version_info.py --app-version 3.1 --et-version 2.7.2 --prerelease true
  python3 tools/package/version_info.py --app-version 3.1 --et-version 2.7.2 --prerelease false
  python3 tools/package/version_info.py --version 3.1.020701-999999 --et-version 2.7.1
  python3 tools/package/version_info.py --github-output
  python3 tools/package/version_info.py --get et_version
"""

import argparse
import json
import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    apply_release_parity,
    fail,
    load_version_defaults,
    resolve_app_version,
    resolve_build_version,
    resolve_et_version,
    resolve_prerelease,
    resolve_version_code,
)


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(description="解析 EasyTier-EUI 统一版本信息")
    parser.add_argument("--app-version", default=None,
                        help="应用版本线 X.Y（第二段奇数，如 3.1；默认读取 version.env 的 EUI_APP_VERSION）")
    parser.add_argument("--version", dest="build_version", default=None,
                        help="已解析完整版本号覆盖（主要用于 CI 跨 job 传递；留空自动生成）")
    parser.add_argument("--et-version", default=None,
                        help="EasyTier 内核版本（如 2.7.1；自动编码为第 3 段）")
    parser.add_argument("--prerelease", choices=["true", "false"], default=None,
                        help="是否预发布（覆盖 version.env 的 EUI_PRERELEASE）")
    parser.add_argument("--version-code", "--android-version-code",
                        dest="version_code", default=None,
                        help="Android 整数 versionCode（覆盖 version.env 的 EUI_ANDROID_VERSION_CODE）")
    parser.add_argument("--github-output", action="store_true", help="写入 GITHUB_OUTPUT")
    parser.add_argument("--json", action="store_true", help="JSON 输出")
    parser.add_argument("--get", default="",
                        help="输出单个字段: version/app_version/changelog_version/et_version/prerelease/android_version_code")
    args = parser.parse_args()

    full_override = args.build_version is not None and bool(str(args.build_version).strip())
    et_version = resolve_et_version(args.et_version)
    prerelease_cfg = resolve_prerelease(args.prerelease, prefix="version-info")
    if full_override:
        build_version = str(args.build_version).strip()
        prerelease = "-" in build_version
        base = build_version.split("-", 1)[0]
        parts = base.split(".")
        if len(parts) >= 2 and parts[0].isdigit() and parts[1].isdigit():
            app_version = "%d.%d" % (int(parts[0]), int(parts[1]))
        else:
            app_version = resolve_app_version(args.app_version, prefix="version-info", required=False)
        m = re.fullmatch(r"(\d+)\.(\d+)", app_version or "")
        if m:
            major, minor = int(m.group(1)), int(m.group(2))
            if prerelease:
                if minor % 2 == 0:
                    fail("version-info", "预发布版本第二段必须为奇数: %s" % build_version)
                changelog_version = "%d.%d" % (major, minor)
            else:
                if minor % 2 != 0:
                    fail("version-info", "稳定版版本第二段必须为偶数: %s" % build_version)
                changelog_version = "%d.%d" % (major, minor - 1) if minor > 0 else app_version
        else:
            changelog_version = app_version
    else:
        raw_app = resolve_app_version(args.app_version, prefix="version-info", required=True)
        app_version = apply_release_parity(raw_app, prerelease_cfg, prefix="version-info")
        changelog_version = raw_app
        build_version = resolve_build_version(
            None,
            prefix="version-info",
            et_version=et_version,
            prerelease=prerelease_cfg,
            app_version=raw_app,
        )
        prerelease = prerelease_cfg
    version_code = resolve_version_code(args.version_code)

    data = {
        "version": build_version,
        "app_version": app_version,
        "changelog_version": changelog_version,
        "et_version": et_version,
        "prerelease": "true" if prerelease else "false",
        "android_version_code": str(version_code),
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
             ("version", "app_version", "changelog_version", "et_version", "prerelease", "android_version_code")]
    if args.github_output:
        output_path = os.environ.get("GITHUB_OUTPUT", "")
        if output_path:
            with open(output_path, "a", encoding="utf-8", newline="\n") as fh:
                fh.write("\n".join(lines) + "\n")
            return
    print("\n".join(lines))


if __name__ == "__main__":
    main()
