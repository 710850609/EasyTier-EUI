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
test -f "$WORK/fpk/META-INF/signature.json"
test -f "$WORK/fpk/META-INF/checksums.json"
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

echo "SMOKE_OK fpk app=${APPNAME} version=${VERSION} size=$(wc -c <"$FPK")"
