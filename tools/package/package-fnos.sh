#!/usr/bin/env bash
# 飞牛 fnOS .fpk 统一打包入口（本地 / GitHub Actions 共用）
# 核心逻辑位于同目录 package-fnos.py；支持 --version/--et-version/--appname both 等参数。
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if command -v python3 >/dev/null 2>&1; then
  PY=python3
elif command -v python >/dev/null 2>&1; then
  PY=python
else
  echo "[package-fnos] ERROR: 未找到 python3/python" >&2
  exit 1
fi
exec "$PY" "$DIR/package-fnos.py" "$@"
