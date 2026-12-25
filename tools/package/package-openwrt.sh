#!/usr/bin/env bash
# OpenWrt .ipk 统一打包入口（本地 / GitHub Actions 共用）
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if command -v python3 >/dev/null 2>&1; then
  PY=python3
elif command -v python >/dev/null 2>&1; then
  PY=python
else
  echo "[package-openwrt] ERROR: 未找到 python3/python" >&2
  exit 1
fi
exec "$PY" "$DIR/package-openwrt.py" "$@"
