#!/usr/bin/env bash
# Rust 版飞牛 fnOS .fpk 本地一键构建入口。
# 统一构建 + 打包逻辑全部位于 tools/package/package-fnos.py（本地与 GitHub Actions 共用），
# 本脚本仅兼容旧版 KEY=VALUE 参数并转发：
#
#   bash build-rust.sh
#   app_name=EasyTier-EUI.User bash build-rust.sh
#   app_name=both arch=aarch64 eui_bin=/path/to/eui bash build-rust.sh
#   out_dir=/path/out build_ver=2.7.020701-957009 bash build-rust.sh
#   arch=aarch64 eui_bin=... et_zip=/path/easytier-linux-aarch64-2.7.1.zip bash build-rust.sh
#
# 版本默认读取仓库根目录 version.env（EUI_BUILD_VERSION / EUI_ET_VERSION / EUI_VERSION_CODE）。
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# 同时兼容大写环境变量与旧文档中的小写 KEY=VALUE 环境变量写法
APP_NAME="${APP_NAME:-${app_name:-}}"
ARCH="${ARCH:-${arch:-x86_64}}"
OUT_DIR="${OUT_DIR:-${out_dir:-}}"
FRONTEND_DIR="${FRONTEND_DIR:-${frontend_dir:-}}"
SIGN_MODE="${FNPACK_SIGN:-${sign:-}}"
BUILD_VER="${BUILD_VER:-${build_ver:-}}"
ET_VER="${ET_VER:-${et_ver:-}}"
EUI_BIN="${EUI_BIN:-${eui_bin:-}}"
EUI_TARGET="${EUI_TARGET:-${eui_target:-}}"
ET_ZIP="${ET_ZIP:-${et_zip:-}}"
ET_CORE_DIR="${ET_CORE_DIR:-${et_core_dir:-}}"

for arg in "$@"; do
  case "$arg" in
    app_name=*) APP_NAME="${arg#*=}" ;;
    build_ver=*) BUILD_VER="${arg#*=}" ;;
    et_ver=*) ET_VER="${arg#*=}" ;;
    out_dir=*) OUT_DIR="${arg#*=}" ;;
    eui_bin=*) EUI_BIN="${arg#*=}" ;;
    eui_target=*) EUI_TARGET="${arg#*=}" ;;
    arch=*) ARCH="${arg#*=}" ;;
    frontend_dir=*) FRONTEND_DIR="${arg#*=}" ;;
    sign=*) SIGN_MODE="${arg#*=}" ;;
    et_zip=*) ET_ZIP="${arg#*=}" ;;
    et_core_dir=*) ET_CORE_DIR="${arg#*=}" ;;
    *) echo "[build-rust] 忽略未知参数: $arg" >&2 ;;
  esac
done

ARGS=(--appname "${APP_NAME:-EasyTier-EUI}" --arch "$ARCH")
if [ -n "$OUT_DIR" ]; then ARGS+=(--out-dir "$OUT_DIR"); fi
if [ -n "$FRONTEND_DIR" ]; then ARGS+=(--frontend-dist "$FRONTEND_DIR"); fi
if [ -n "$SIGN_MODE" ]; then ARGS+=(--sign-mode "$SIGN_MODE"); fi
if [ -n "$BUILD_VER" ]; then ARGS+=(--version "$BUILD_VER"); fi
if [ -n "$ET_VER" ]; then ARGS+=(--et-version "$ET_VER"); fi
if [ -n "$EUI_BIN" ]; then ARGS+=(--eui-bin "$EUI_BIN"); fi
if [ -n "$EUI_TARGET" ]; then ARGS+=(--target "$EUI_TARGET"); fi
if [ -n "$ET_ZIP" ]; then ARGS+=(--et-zip "$ET_ZIP"); fi
if [ -n "$ET_CORE_DIR" ]; then ARGS+=(--et-core-dir "$ET_CORE_DIR"); fi

exec bash "$ROOT/tools/package/package-fnos.sh" "${ARGS[@]}"
