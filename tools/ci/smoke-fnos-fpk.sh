#!/usr/bin/env bash
# fnOS .fpk smoke：校验签名目录、解包 app.tgz、以 CGI 方式调用 Rust 包装脚本并校验响应。
# 用法: smoke-fnos-fpk.sh <fpk-path>
set -euo pipefail

FPK="$1"
if [ ! -f "$FPK" ]; then
  echo "fpk not found: $FPK" >&2
  exit 1
fi

WORK="$(mktemp -d "${TMPDIR:-/tmp}/eui-smoke-fpk-XXXXXX")"
cleanup() {
  case "$WORK" in
    /tmp/eui-smoke-fpk-*|"${TMPDIR:-/tmp}"/eui-smoke-fpk-*) rm -rf -- "$WORK" ;;
  esac
}
trap cleanup EXIT

mkdir -p "$WORK/fpk" "$WORK/appdest" "$WORK/pkgvar" "$WORK/share/configs"
tar -xzf "$FPK" -C "$WORK/fpk"
test -f "$WORK/fpk/app.tgz"
test -f "$WORK/fpk/manifest"
if [ -f "$WORK/fpk/META-INF/signature.json" ] || [ -f "$WORK/fpk/META-INF/checksums.json" ]; then
  test -f "$WORK/fpk/META-INF/signature.json"
  test -f "$WORK/fpk/META-INF/checksums.json"
fi
test -f "$WORK/fpk/cmd/main"
test -f "$WORK/fpk/cmd/install_callback"
test -x "$WORK/fpk/cmd/main"
# 新 .fpk 不再包含 Python 后端；生命周期脚本必须调用 Rust eui fn-service。
if grep -R -q -E 'backend/\.venv|\.venv/bin/python3|utils\.fn_service|SCRIPT_PATH=.*backend' "$WORK/fpk/cmd"; then
  echo "cmd 脚本仍引用已移除的 Python 后端:" >&2
  grep -R -n -E 'backend/\.venv|\.venv/bin/python3|utils\.fn_service|SCRIPT_PATH=.*backend' "$WORK/fpk/cmd" >&2
  exit 1
fi
grep -q 'EUI_BIN.*fn-service\|eui.*fn-service' "$WORK/fpk/cmd/main"
grep -q 'EUI_BIN=' "$WORK/fpk/cmd/common.sh"
tar -xzf "$WORK/fpk/app.tgz" -C "$WORK/appdest"

test -x "$WORK/appdest/bin/eui"
test -x "$WORK/appdest/bin/easytier-core"
test -x "$WORK/appdest/bin/easytier-cli"
test -x "$WORK/appdest/ui/index.cgi"
test ! -e "$WORK/appdest/frontend"
test ! -d "$WORK/appdest/backend"

APPNAME="$(sed -n 's/^[[:space:]]*appname[[:space:]]*=[[:space:]]*//p' "$WORK/fpk/manifest" | head -n1 | tr -d '[:space:]')"
VERSION="$(sed -n 's/^[[:space:]]*version[[:space:]]*=[[:space:]]*//p' "$WORK/fpk/manifest" | head -n1 | tr -d '[:space:]')"
test -n "$APPNAME"
BASE_URI="/cgi/ThirdParty/${APPNAME}/index.cgi"

# fnOS CGI 环境不一定会注入 TRIM_*；index.cgi 必须从自身路径推导应用名并导出布局变量。
FIXTURE="$WORK/apps/$APPNAME"
mkdir -p "$FIXTURE/ui" "$FIXTURE/bin"
cp "$WORK/appdest/ui/index.cgi" "$FIXTURE/ui/index.cgi"
cat > "$FIXTURE/bin/eui" <<'EOF'
#!/bin/sh
printf 'TRIM_APPNAME=%s\n' "$TRIM_APPNAME"
printf 'TRIM_APPDEST=%s\n' "$TRIM_APPDEST"
printf 'TRIM_PKGVAR=%s\n' "$TRIM_PKGVAR"
printf 'TRIM_SHARE_DIR=%s\n' "$TRIM_SHARE_DIR"
printf 'EUI_BASE_URI=%s\n' "$EUI_BASE_URI"
EOF
chmod 0755 "$FIXTURE/ui/index.cgi" "$FIXTURE/bin/eui"
env -i PATH="/usr/bin:/bin" "$FIXTURE/ui/index.cgi" > "$WORK/env.out" 2> "$WORK/env.err" || {
  echo "index.cgi env fixture failed:" >&2
  cat "$WORK/env.out" "$WORK/env.err" >&2
  exit 1
}
grep -q "^TRIM_APPNAME=${APPNAME}$" "$WORK/env.out"
grep -q "^TRIM_APPDEST=/var/apps/${APPNAME}/target$" "$WORK/env.out"
grep -q "^TRIM_PKGVAR=/var/apps/${APPNAME}/var$" "$WORK/env.out"
grep -q "^TRIM_SHARE_DIR=/var/apps/${APPNAME}/shares/${APPNAME}$" "$WORK/env.out"
grep -q "^EUI_BASE_URI=${BASE_URI}$" "$WORK/env.out"
test ! -s "$WORK/env.err"

# 模拟安装/解包后丢失执行位：index.cgi 应先补回 eui 可执行位再启动。
chmod 0644 "$WORK/appdest/bin/eui" "$WORK/appdest/bin/easytier-core" "$WORK/appdest/bin/easytier-cli"

env -i PATH="/usr/bin:/bin" \
  HOME="$WORK" \
  REQUEST_METHOD=GET \
  REQUEST_URI="${BASE_URI}/" \
  QUERY_STRING="" \
  REMOTE_ADDR=127.0.0.1 \
  HTTP_HOST=localhost \
  CONTENT_LENGTH=0 \
  TRIM_APPDEST="$WORK/appdest" \
  TRIM_PKGVAR="$WORK/pkgvar" \
  TRIM_SHARE_DIR="$WORK/share" \
  TRIM_APPNAME="$APPNAME" \
  "$WORK/appdest/ui/index.cgi" > "$WORK/static.out" 2> "$WORK/static.err" || {
    echo "static cgi exited non-zero:" >&2
    cat "$WORK/static.out" "$WORK/static.err" >&2
    exit 1
  }
grep -q '^Status: 200' "$WORK/static.out"
test -x "$WORK/appdest/bin/eui"
test -f "$WORK/pkgvar/logs/app.log"
if ! grep -q "${BASE_URI}/assets/" "$WORK/static.out"; then
  echo "embedded frontend 未使用应用 base_uri=${BASE_URI}（可能打包了错误的前端构建）" >&2
  cat "$WORK/static.out" >&2
  exit 1
fi
! grep -qi 'python\|Traceback' "$WORK/static.err"

env -i PATH="/usr/bin:/bin" \
  HOME="$WORK" \
  REQUEST_METHOD=GET \
  REQUEST_URI="${BASE_URI}/api/settings/sys_info" \
  QUERY_STRING="keys=build_version" \
  REMOTE_ADDR=127.0.0.1 \
  HTTP_HOST=localhost \
  CONTENT_LENGTH=0 \
  TRIM_APPDEST="$WORK/appdest" \
  TRIM_PKGVAR="$WORK/pkgvar" \
  TRIM_SHARE_DIR="$WORK/share" \
  TRIM_APPNAME="$APPNAME" \
  "$WORK/appdest/ui/index.cgi" > "$WORK/cgi.out" 2> "$WORK/cgi.err" || {
    echo "cgi exited non-zero:" >&2
    cat "$WORK/cgi.out" "$WORK/cgi.err" >&2
    exit 1
  }

grep -q '^Status: 200' "$WORK/cgi.out"
grep -q '"code":0' "$WORK/cgi.out"
grep -q '"build_version"' "$WORK/cgi.out"
# 不应依赖 Python（响应首行是 CGI 状态，非 traceback）
! grep -qi 'python\|Traceback' "$WORK/cgi.err"

run_fn_service() {
  set +e
  env -i PATH="/usr/bin:/bin" \
    HOME="$WORK" \
    TRIM_APPDEST="$WORK/appdest" \
    TRIM_PKGVAR="$WORK/pkgvar" \
    TRIM_SHARE_DIR="$WORK/share" \
    TRIM_APPNAME="$APPNAME" \
    "$WORK/appdest/bin/eui" fn-service "$1" > "$WORK/fn-$1.out" 2> "$WORK/fn-$1.err"
  local rc=$?
  set -e
  if [ -s "$WORK/fn-$1.err" ]; then
    echo "fn-service $1 stderr:" >&2
    cat "$WORK/fn-$1.err" >&2
    exit 1
  fi
  return "$rc"
}

rc=0
run_fn_service status || rc=$?
test "$rc" -eq 3
BOOT_ID="$(tr -d '[:space:]' < /proc/sys/kernel/random/boot_id)"
printf '%s' "$BOOT_ID" > "$WORK/pkgvar/fn_check.txt"
run_fn_service status
! grep -qi 'python\|Traceback' "$WORK/fn-status.out" "$WORK/fn-status.err"

# 模拟安装/更新后 core/cli 丢失执行位：fn-service 初始化 ProcessAdapter 时应补齐。
chmod 0644 "$WORK/appdest/bin/easytier-core" "$WORK/appdest/bin/easytier-cli"
run_fn_service stop
test -x "$WORK/appdest/bin/easytier-core"
test -x "$WORK/appdest/bin/easytier-cli"

echo "SMOKE_OK fpk app=${APPNAME} version=${VERSION} size=$(wc -c <"$FPK")"
