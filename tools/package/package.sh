#!/usr/bin/env bash
# EasyTier-EUI 统一打包入口（按目标调用对应 package-*.py）
# 用法:
#   bash tools/package/package.sh android [args...]
#   bash tools/package/package.sh windows [args...]
#   bash tools/package/package.sh linux [args...]
#   bash tools/package/package.sh macos [args...]
#   bash tools/package/package.sh fnos [args...]
#   bash tools/package/package.sh openwrt [args...]
#   bash tools/package/package.sh desktop [args...]
#   bash tools/package/package.sh info
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [ "$#" -lt 1 ]; then
  echo "usage: $0 <android|windows|desktop|linux|macos|fnos|openwrt|info> [args...]" >&2
  exit 2
fi
TARGET="$1"
shift
case "$TARGET" in
  android|windows|desktop|linux|macos|fnos|openwrt)
    exec bash "$DIR/package-$TARGET.sh" "$@"
    ;;
  info|version)
    if command -v python3 >/dev/null 2>&1; then
      exec python3 "$DIR/version_info.py" "$@"
    else
      exec python "$DIR/version_info.py" "$@"
    fi
    ;;
  *)
    echo "[package] 未知目标: $TARGET（支持 android/windows/linux/macos/fnos/openwrt/info）" >&2
    exit 2
    ;;
esac
