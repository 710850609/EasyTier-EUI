#!/bin/bash

### EasyTier-EUI fnOS 生命周期脚本公共定义（Rust 后端）。
set -e

LOG_FILE="${TRIM_PKGVAR}/logs/cmd.log"
BIN_DIR="${TRIM_APPDEST}/bin"
EUI_BIN="${BIN_DIR}/eui"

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
