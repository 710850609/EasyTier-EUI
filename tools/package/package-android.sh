#!/usr/bin/env bash
# EasyTier-EUI Android 统一打包（Linux / macOS / WSL / Git Bash / GitHub Actions）
# 逻辑统一在 package-android.py，本脚本仅作为 sh 入口。
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if command -v python3 >/dev/null 2>&1; then
  PY=python3
elif command -v python >/dev/null 2>&1; then
  PY=python
else
  echo "[package-android] ERROR: 未找到 python3/python" >&2
  exit 1
fi
exec "$PY" "$DIR/package-android.py" "$@"
