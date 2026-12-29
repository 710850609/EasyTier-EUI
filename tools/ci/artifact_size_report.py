#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""扫描打包产物，生成体积/SHA256 报告并按 size-baseline.json 给出告警。

用法:
  python3 tools/ci/artifact_size_report.py --root artifacts --out artifacts/SIZE_REPORT.md
  python3 tools/ci/artifact_size_report.py --root artifacts/EasyTier-EUI-linux-x64-musl
"""

import argparse
import fnmatch
import hashlib
import os
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "package"))
from package_common import load_size_baseline  # noqa: E402

ARTIFACT_SUFFIXES = (".apk", ".zip", ".tar.gz", ".fpk", ".ipk")


def is_artifact(name):
    lower = name.lower()
    return any(lower.endswith(suffix) for suffix in ARTIFACT_SUFFIXES)


def main():
    parser = argparse.ArgumentParser(description="EasyTier-EUI 产物大小与告警报告")
    parser.add_argument("--root", default=str(ROOT / "artifacts"))
    parser.add_argument("--out", default=str(ROOT / "artifacts" / "SIZE_REPORT.md"))
    parser.add_argument("--fail-over", action="store_true", help="超过阈值时返回非零")
    args = parser.parse_args()

    root = Path(args.root)
    if not root.is_absolute():
        root = ROOT / root
    if not root.exists():
        print("[size-report] 路径不存在: %s" % root, file=sys.stderr)
        return 1

    files = []
    if root.is_file():
        files = [root]
    else:
        for dirpath, _dirnames, filenames in os.walk(str(root)):
            for name in sorted(filenames):
                if is_artifact(name):
                    files.append(Path(dirpath) / name)
    files.sort()

    rules = load_size_baseline()
    rows = []
    warnings = []
    for path in files:
        size = path.stat().st_size
        sha = hashlib.sha256(path.read_bytes()).hexdigest()
        try:
            rel = path.relative_to(ROOT).as_posix()
        except ValueError:
            rel = path.as_posix()
        rows.append((rel, size, sha))
        for rule in rules:
            pattern = str(rule.get("match", ""))
            max_mb = rule.get("max_mb")
            if not pattern or not max_mb:
                continue
            if fnmatch.fnmatch(path.name, pattern) and size > float(max_mb) * 1024 * 1024:
                warnings.append(
                    "%s: %.2f MB > %.0f MB (%s)"
                    % (rel, size / (1024.0 * 1024.0), max_mb, rule.get("note", ""))
                )

    lines = [
        "# EasyTier-EUI 产物体积报告",
        "",
        "生成脚本：`tools/ci/artifact_size_report.py`；阈值配置：`tools/ci/size-baseline.json`。",
        "",
        "| 产物 | 大小 | SHA256 |",
        "|---|---:|---|",
    ]
    for rel, size, sha in rows:
        lines.append(
            "| `%s` | %s (%d B) | `%s` |"
            % (rel, "%.2f MB" % (size / (1024.0 * 1024.0)), size, sha)
        )
    if not rows:
        lines.append("| (无产物) | - | - |")
    lines.extend(["", "## 阈值告警", ""])
    if warnings:
        lines.extend("- WARNING: %s" % item for item in warnings)
    else:
        lines.append("- 无（全部产物在阈值内）")

    out_path = Path(args.out)
    if not out_path.is_absolute():
        out_path = ROOT / out_path
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_bytes(("\n".join(lines) + "\n").encode("utf-8"))
    print("\n".join(lines))
    print("[size-report] 已写入 %s" % out_path)
    if warnings and args.fail_over:
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
