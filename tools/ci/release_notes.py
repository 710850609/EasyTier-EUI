#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""从 CHANGELOG.md 提取 Release 说明。

规则：
- 顶部第一个 `## ` 标题必须等于传入的版本线（如 `## 3.1`）
- 预发布：取该版本段内第一个 `### ` 小节作为本次预发布说明
- 稳定版：取整个 `## ` 版本段（包含所有 `### ` 小节，汇总全部预发布说明）
"""

import argparse
import os
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
DEFAULT_CHANGELOG = ROOT / "CHANGELOG.md"
DELIMITER = "EUI_RELEASE_NOTES_EOF"


class ReleaseNotesError(Exception):
    pass


def _strip_blank_lines(lines):
    out = list(lines)
    while out and not out[0].strip():
        out.pop(0)
    while out and not out[-1].strip():
        out.pop()
    return out


def extract_release_notes(text, version_line, prerelease):
    version_line = str(version_line or "").strip()
    if not re.fullmatch(r"\d+\.\d+", version_line):
        raise ReleaseNotesError("版本线格式应为 X.Y: %s" % version_line)

    lines = text.splitlines()
    heading_index = None
    for idx, line in enumerate(lines):
        if line.startswith("## "):
            heading_index = idx
            break
    if heading_index is None:
        raise ReleaseNotesError("CHANGELOG.md 缺少 `## ` 版本标题")

    heading_title = lines[heading_index][3:].strip()
    if heading_title != version_line:
        raise ReleaseNotesError(
            "CHANGELOG.md 顶部版本标题为 `%s`，与当前版本线 `%s` 不一致"
            % (heading_title, version_line)
        )

    section_end = len(lines)
    for idx in range(heading_index + 1, len(lines)):
        if lines[idx].startswith("## "):
            section_end = idx
            break
    section = lines[heading_index + 1:section_end]

    if prerelease:
        block_start = None
        for idx, line in enumerate(section):
            if line.startswith("### "):
                block_start = idx
                break
        if block_start is None:
            raise ReleaseNotesError(
                "预发布版本缺少 `### YYYY-MM-DD 预发布` 小节: ## %s" % version_line
            )
        block_end = len(section)
        for idx in range(block_start + 1, len(section)):
            if section[idx].startswith("### "):
                block_end = idx
                break
        block = _strip_blank_lines(section[block_start:block_end])
        content = [line for line in block[1:] if line.strip()]
        if not content:
            raise ReleaseNotesError("预发布小节内容为空: %s" % block[0].strip())
    else:
        block = _strip_blank_lines(section)
        if not block:
            raise ReleaseNotesError("稳定版说明为空: ## %s" % version_line)

    notes = "\n".join(block).strip()
    if not notes:
        raise ReleaseNotesError("Release 说明内容为空")
    return notes


def write_github_output(notes, output_path):
    delimiter = DELIMITER
    while delimiter in notes:
        delimiter += "_END"
    with open(output_path, "a", encoding="utf-8", newline="\n") as fh:
        fh.write("release_notes<<%s\n%s\n%s\n" % (delimiter, notes, delimiter))


def main():
    parser = argparse.ArgumentParser(description="从 CHANGELOG.md 提取 Release 说明")
    parser.add_argument("--changelog", default=str(DEFAULT_CHANGELOG),
                        help="CHANGELOG.md 路径")
    parser.add_argument("--app-version", required=True,
                        help="CHANGELOG 顶部版本线（如 3.1）")
    parser.add_argument("--prerelease", choices=["true", "false"], required=True,
                        help="是否预发布")
    parser.add_argument("--output", default="",
                        help="可选：同时写入指定文件")
    parser.add_argument("--github-output", action="store_true",
                        help="写入 GITHUB_OUTPUT 的 release_notes")
    args = parser.parse_args()

    path = Path(args.changelog)
    try:
        text = path.read_text(encoding="utf-8-sig")
    except OSError as exc:
        print("读取 CHANGELOG 失败 %s: %s" % (path, exc), file=sys.stderr)
        raise SystemExit(1)

    try:
        notes = extract_release_notes(
            text,
            args.app_version,
            args.prerelease == "true",
        )
    except ReleaseNotesError as exc:
        print("提取 Release 说明失败: %s" % exc, file=sys.stderr)
        raise SystemExit(1)

    if args.output:
        out_path = Path(args.output)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(notes + "\n", encoding="utf-8", newline="\n")

    wrote_output = False
    if args.github_output:
        output_path = os.environ.get("GITHUB_OUTPUT", "")
        if output_path:
            write_github_output(notes, output_path)
            wrote_output = True

    if not wrote_output:
        print(notes)


if __name__ == "__main__":
    main()
