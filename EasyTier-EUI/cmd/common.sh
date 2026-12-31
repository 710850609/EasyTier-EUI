#!/bin/bash

### EasyTier-EUI fnOS 生命周期脚本公共定义（Rust 后端）。
set -e

LOG_FILE="${TRIM_PKGVAR}/logs/cmd.log"
BIN_DIR="${TRIM_APPDEST}/bin"
EUI_BIN="${BIN_DIR}/eui"

# 解压/安装后二进制可能丢失执行位；启动前尽量补齐（失败不阻断，由实际执行报错）。
ensure_executables() {
    local f
    for f in "${EUI_BIN}" "${BIN_DIR}/easytier-core" "${BIN_DIR}/easytier-cli"; do
        if [ -f "${f}" ] && [ ! -x "${f}" ]; then
            chmod +x "${f}" 2>/dev/null || true
        fi
    done
}
ensure_executables

# 确保运行时数据/日志/配置目录存在，并在生命周期脚本以 root 运行时归还给应用用户。
ensure_runtime_dirs() {
    local app_user="${TRIM_USERNAME:-}"
    local app_group="${TRIM_GROUPNAME:-${app_user}}"
    if [ -n "${TRIM_PKGVAR:-}" ]; then
        mkdir -p "${TRIM_PKGVAR}/logs" 2>/dev/null || true
    fi
    if [ -n "${TRIM_SHARE_DIR:-}" ]; then
        mkdir -p "${TRIM_SHARE_DIR}/configs" 2>/dev/null || true
    fi
    if [ "$(id -u)" = "0" ] && [ -n "${app_user}" ] && id "${app_user}" >/dev/null 2>&1; then
        if [ -n "${TRIM_PKGVAR:-}" ] && [ -d "${TRIM_PKGVAR}" ]; then
            chown -R "${app_user}:${app_group}" "${TRIM_PKGVAR}" 2>/dev/null || true
        fi
        if [ -n "${TRIM_SHARE_DIR:-}" ] && [ -d "${TRIM_SHARE_DIR}/configs" ]; then
            chown -R "${app_user}:${app_group}" "${TRIM_SHARE_DIR}/configs" 2>/dev/null || true
        fi
    fi
}

log_msg() {
    mkdir -p "$(dirname "${LOG_FILE}")" 2>/dev/null || true
    echo "$(date '+%Y-%m-%d %H:%M:%S') - $1" >> "${LOG_FILE}"
}

warm_exit() {
    log_msg "$1"
    if [ -n "${TRIM_TEMP_LOGFILE:-}" ]; then
        echo "$1" > "${TRIM_TEMP_LOGFILE}"
    fi
    exit 1
}

run_cmd() {
    log_msg "运行命令: $1"
    bash -c "$1" >> "${LOG_FILE}" 2>&1
}
