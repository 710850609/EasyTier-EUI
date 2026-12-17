#!/bin/sh
# 启动 EasyTier-EUI

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
EXECUTABLE="$SCRIPT_DIR/EasyTier-EUI"
PID_FILE="$SCRIPT_DIR/data/server.pid"
LOG_FILE="$SCRIPT_DIR/logs/app.log"
SCRIPT_NAME="start.sh"
APP_NAME="EasyTier-EUI"

# 创建日志目录
mkdir -p "$SCRIPT_DIR/logs"
mkdir -p "$SCRIPT_DIR/data"

# 统一日志输出（同时输出到终端和日志文件）
log() {
    msg="$(date '+%Y-%m-%d %H:%M:%S') - [ $SCRIPT_NAME ] - $*"
    echo "$msg"
    echo "$msg" >> "$LOG_FILE"
}

# 交互终端下暂停等待回车（POSIX sh 不支持 read -p）
pause() {
    if [ -t 0 ]; then
        printf '%s' "$1"
        read -r _
    fi
}

log "执行"

# 检查文件是否存在
if [ ! -f "$EXECUTABLE" ]; then
    log "错误：找不到可执行文件 $EXECUTABLE"
    pause "按 Enter 退出..."
    exit 1
fi

chmod +x "$EXECUTABLE"

# 检查是否已在运行
if [ -f "$PID_FILE" ]; then
    PID=$(tr -d '[:space:]' < "$PID_FILE" 2>/dev/null || true)
    if [ -n "$PID" ] && ps -p "$PID" >/dev/null 2>&1; then
        # 进一步检查进程名，防止 PID 被其他进程回收导致误判
        PROC_NAME=$(ps -p "$PID" -o comm= 2>/dev/null | tr -d '[:space:]' || true)
        if [ "$PROC_NAME" = "$APP_NAME" ] || [ "$PROC_NAME" = "./$APP_NAME" ]; then
            log "EasyTier-EUI 已在运行 (PID: $PID)"
            pause "按 Enter 退出..."
            exit 1
        else
            log "PID $PID 已被其他进程回收（进程名=$PROC_NAME），清理旧锁文件"
        fi
    fi
    rm -f "$PID_FILE" 2>/dev/null || sudo rm -f "$PID_FILE"
fi

# 启动 EasyTier-EUI（前台等待密码确认后，再后台化）
log "正在尝试启动 EasyTier-EUI..."
"$EXECUTABLE" >> /dev/null 2>&1 &
LAUNCH_PID=$!

# 等待 EasyTier-EUI 完成提权（内部弹密码框，确认后原进程退出，新进程写 PID 文件）
log "等待 EasyTier-EUI 启动..."
WAIT_SEC=0
while [ $WAIT_SEC -lt 120 ]; do
    if [ -f "$PID_FILE" ]; then
        break
    fi
    # 若启动进程提前退出，说明启动失败（如端口被占用）
    if ! kill -0 "$LAUNCH_PID" 2>/dev/null; then
        break
    fi
    sleep 1
    WAIT_SEC=$((WAIT_SEC + 1))
    log "等待 EasyTier-EUI 启动 (已等待 $WAIT_SEC 秒)"
done

if [ -f "$PID_FILE" ]; then
    REAL_PID=$(tr -d '[:space:]' < "$PID_FILE" 2>/dev/null || true)
    if [ -n "$REAL_PID" ] && ps -p "$REAL_PID" >/dev/null 2>&1; then
        log "EasyTier-EUI 已启动，PID: $REAL_PID"
    else
        log "警告：程序可能启动失败"
    fi
else
    # 提取启动失败原因（端口占用等）
    FAIL_REASON=$(grep -E "HTTP 服务启动失败|Address already in use|程序异常退出" "$LOG_FILE" 2>/dev/null | tail -1 || true)
    if [ -n "$FAIL_REASON" ]; then
        log "错误：程序启动失败：$FAIL_REASON"
    else
        log "错误：未能获取进程 PID，程序可能启动失败"
    fi
    if [ -t 0 ]; then
        echo ""
        echo "--- 启动日志 ---"
        tail -25 "$LOG_FILE" 2>/dev/null
        echo ""
    fi
    pause "按 Enter 键关闭窗口..."
    exit 1
fi

# 显示日志（只在交互终端）
if [ -t 0 ] && [ -f "$LOG_FILE" ]; then
    echo ""
    echo "--- 启动日志 ---"
    tail -25 "$LOG_FILE"
fi

# 终端提示（只在交互终端）
if [ -t 0 ]; then
    echo ""
    echo "程序已在后台运行，关闭此窗口不影响服务。关闭请运行 stop.sh"
fi
pause "按 Enter 键关闭窗口..."