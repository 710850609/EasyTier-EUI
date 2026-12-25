#!/usr/bin/env bash
# EasyTier-EUI Windows 打包（Git Bash / Linux/macOS 复用已有 exe 时使用）
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if command -v python3 >/dev/null 2>&1; then
  PY=python3
elif command -v python >/dev/null 2>&1; then
  PY=python
else
  echo "[package-windows] ERROR: 未找到 python3/python" >&2
  exit 1
fi
exec "$PY" "$DIR/package-windows.py" "$@"
