#!/usr/bin/env bash
# Smoke CGI -> UDS proxy using the packaged eui binary:
# start `eui serve` in UDS-only mode, then call the CGI wrapper to fetch
# index.html, static assets, API and trailing-slash redirect.
set -euo pipefail

EUI_BIN="${1:?usage: smoke-eui-cgi-proxy.sh <eui-binary> [cgi-wrapper]}"
CGI_WRAPPER="${2:-}"
BASE_URI="/cgi-bin/easytier-eui"
PORT="${EUI_SMOKE_PORT:-$((24000 + RANDOM % 12000))}"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/eui-smoke-cgiproxy-XXXXXX")"
PID=""
cleanup() {
  if [ -n "$PID" ]; then kill "$PID" 2>/dev/null || true; wait "$PID" 2>/dev/null || true; fi
  case "$WORK" in
    /tmp/eui-smoke-cgiproxy-*|"${TMPDIR:-/tmp}"/eui-smoke-cgiproxy-*) rm -rf -- "$WORK" ;;
  esac
}
trap cleanup EXIT

SOCK="$WORK/easytier-eui.sock"
EUI_HOME="$WORK" EUI_SOCKET="$SOCK" EUI_BASE_URI="$BASE_URI" \
  "$EUI_BIN" serve > "$WORK/server.log" 2>&1 &
PID=$!

ok=0
for _ in $(seq 1 100); do
  if ! kill -0 "$PID" 2>/dev/null; then
    echo "eui serve exited early:" >&2
    cat "$WORK/server.log" >&2
    exit 1
  fi
  if [ -S "$SOCK" ]; then ok=1; break; fi
  sleep 0.1
done
if [ "$ok" != "1" ]; then
  echo "eui serve did not create UDS $SOCK:" >&2
  cat "$WORK/server.log" >&2
  exit 1
fi
if grep -q "eui serve listening on" "$WORK/server.log"; then
  echo "UDS-only mode must not start TCP listener:" >&2
  cat "$WORK/server.log" >&2
  exit 1
fi

call_cgi() {
  local script="$1" info="$2" query="$3" body="$4"
  local wrapper="$WORK/cgi-wrapper"
  if [ -n "$CGI_WRAPPER" ]; then
    cp "$CGI_WRAPPER" "$wrapper"
    sed -i "s#/var/run/easytier-eui.sock#$SOCK#g; s#/opt/easytier-eui/eui#$EUI_BIN#g" "$wrapper"
    chmod +x "$wrapper"
  else
    cat > "$wrapper" <<EOF
#!/bin/sh
export EUI_HOME="$WORK"
export EUI_CGI_PROXY_SOCKET="$SOCK"
exec "$EUI_BIN" cgi-proxy
EOF
    chmod +x "$wrapper"
  fi
  REQUEST_METHOD=GET REQUEST_URI="$BASE_URI$info${query:+?$query}" SCRIPT_NAME="$BASE_URI" PATH_INFO="$info" QUERY_STRING="$query" \
    HTTP_HOST="127.0.0.1:$PORT" REMOTE_ADDR="127.0.0.1" \
    "$wrapper" > "$WORK/cgi.out"
  grep -qi '^Status: 200 OK' "$WORK/cgi.out"
  sed -n '/^\r\?$/,$p' "$WORK/cgi.out" | tail -n +2 > "$WORK/cgi.body"
}

# 1. Root index (uhttpd requires "Status: 200 OK" with reason phrase)
call_cgi 1 "/" "" ""
grep -qi '<div id="app"' "$WORK/cgi.body"
grep -q './assets/' "$WORK/cgi.body"

# 1b. Base without trailing slash must emit a real 302 uhttpd understands
REQUEST_METHOD=GET REQUEST_URI=/cgi-bin/easytier-eui SCRIPT_NAME=/cgi-bin/easytier-eui PATH_INFO="" QUERY_STRING="" \
  HTTP_HOST="127.0.0.1:$PORT" REMOTE_ADDR="127.0.0.1" \
  "$WORK/cgi-wrapper" > "$WORK/redirect.out"
grep -qi '^Status: 302 Found' "$WORK/redirect.out"
grep -qi '^Location: /cgi-bin/easytier-eui/' "$WORK/redirect.out"

# 2. Static asset referenced by index.html
JS_PATH="$(grep -o './assets/index-[^"]*\.js' "$WORK/cgi.body" | head -n1 || true)"
if [ -n "$JS_PATH" ]; then
  call_cgi 1 "/${JS_PATH#./}" "" ""
  [ -s "$WORK/cgi.body" ]
fi

# 3. API request over CGI proxy
call_cgi 1 "/api/settings/sys_info" "keys=build_version" ""
grep -q '"code":0' "$WORK/cgi.body"
grep -q '"build_version"' "$WORK/cgi.body"

echo "SMOKE_OK cgi-proxy UDS=$SOCK"
