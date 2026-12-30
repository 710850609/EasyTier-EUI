#!/usr/bin/env bash
# Linux eui smoke: start `eui serve`, verify frontend + sys_info API + cleanup.
# usage: smoke-linux-eui.sh <eui-binary> [frontend-dist-dir]
#   When frontend-dist-dir is omitted, the binary must serve an embedded frontend.
set -euo pipefail

EUI_BIN="${1:?usage: smoke-linux-eui.sh <eui-binary> [frontend-dist-dir]}"
FRONTEND_SRC="${2:-}"
PORT="${EUI_SMOKE_PORT:-$((20000 + RANDOM % 20000))}"
BASE_URI="/cgi/ThirdParty/EasyTier-EUI/index.cgi"
BASE="http://127.0.0.1:${PORT}${BASE_URI}"

WORK="$(mktemp -d "${TMPDIR:-/tmp}/eui-smoke-linux-XXXXXX")"
PID=""
cleanup() {
  if [ -n "$PID" ]; then kill "$PID" 2>/dev/null || true; wait "$PID" 2>/dev/null || true; fi
  case "$WORK" in
    /tmp/eui-smoke-linux-*|"${TMPDIR:-/tmp}"/eui-smoke-linux-*) rm -rf -- "$WORK" ;;
  esac
}
trap cleanup EXIT

if [ -n "$FRONTEND_SRC" ]; then
  test -f "$FRONTEND_SRC/index.html"
  mkdir -p "$WORK/data/frontend"
  cp -a "$FRONTEND_SRC/." "$WORK/data/frontend/"
fi

unset EUI_FRONTEND_DIR || true
EUI_HOME="$WORK" EUI_HOST=127.0.0.1 EUI_PORT="$PORT" "$EUI_BIN" serve \
  > "$WORK/server.log" 2>&1 &
PID=$!

ok=0
for _ in $(seq 1 80); do
  if ! kill -0 "$PID" 2>/dev/null; then
    echo "eui serve exited early:" >&2
    cat "$WORK/server.log" >&2
    exit 1
  fi
  if curl -fsS --max-time 1 "${BASE}/api/settings/sys_info?keys=build_version" > "$WORK/api.json" 2>/dev/null; then
    ok=1
    break
  fi
  sleep 0.1
done
if [ "$ok" != "1" ]; then
  echo "eui serve did not become ready; log:" >&2
  cat "$WORK/server.log" >&2
  exit 1
fi

grep -q '"code":0' "$WORK/api.json"
grep -q '"build_version"' "$WORK/api.json"

# Smoke check frontend only when the binary embeds/serves the app; API-only
# mode is available for builds that intentionally omit the frontend (`serve`).
if [ "${EUI_SMOKE_API_ONLY:-0}" = "1" ]; then
  echo "SMOKE_OK linux eui serve port=${PORT} api=$(cat "$WORK/api.json") (api-only)"
  exit 0
fi

curl -fsS --max-time 2 "${BASE}" -o "$WORK/index.html"
grep -qi '<div id="app"' "$WORK/index.html"
grep -q "${BASE_URI}/assets/" "$WORK/index.html"
JS_PATH="$(grep -o "${BASE_URI}/assets/index-[^\"]*\.js" "$WORK/index.html" | head -n1 || true)"
if [ -n "$JS_PATH" ]; then
  curl -fsS --max-time 2 "http://127.0.0.1:${PORT}${JS_PATH}" -o /dev/null
fi
echo "SMOKE_OK linux eui serve port=${PORT} api=$(cat "$WORK/api.json")"
