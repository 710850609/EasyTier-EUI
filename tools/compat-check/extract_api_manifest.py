#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""从 frontend/src/utils/api.js 提取全量 API 端点清单，生成契约 fixture。

用法:
  python3 tools/compat-check/extract_api_manifest.py \
      frontend/src/utils/api.js \
      rust/crates/control/eui-service/tests/fixtures/api_endpoints.json
"""
import json
import re
import sys
from pathlib import Path


def extract(source: str):
    # 去掉 JS 行注释/块注释，避免把已注释掉的接口计入清单
    source = re.sub(r"/\*.*?\*/", "", source, flags=re.S)
    source = re.sub(r"//[^\n]*", "", source)
    found = {}
    patterns = [
        (r"\bget\s*\(\s*'(/[^']+)'", "GET"),
        (r"\bpost\s*\(\s*'(/[^']+)'", "POST"),
        (r"\bput\s*\(\s*'(/[^']+)'", "PUT"),
        (r"\bdel\s*\(\s*'(/[^']+)'", "DELETE"),
        (r"\bgetFullUrl\s*\(\s*'(/[^']+)'", "GET"),
    ]
    for pattern, method in patterns:
        for match in re.finditer(pattern, source):
            path = match.group(1)
            if path.startswith("/api/"):
                path = path[4:]
            found[(path, method)] = True
    return [
        {"method": method, "path": path}
        for path, method in sorted(found.keys(), key=lambda item: (item[0], item[1]))
    ]


def main():
    src = Path(sys.argv[1])
    out = Path(sys.argv[2])
    endpoints = extract(src.read_text(encoding="utf-8"))
    out.parent.mkdir(parents=True, exist_ok=True)
    payload = {"source": src.name, "count": len(endpoints), "endpoints": endpoints}
    out.write_text(
        json.dumps(payload, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    print("wrote %s (%d endpoints)" % (out, len(endpoints)))


if __name__ == "__main__":
    main()
