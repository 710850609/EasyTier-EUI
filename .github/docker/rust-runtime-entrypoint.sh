#!/bin/sh
set -u

# Keep legacy docker-compose `PORT` support while mapping it to Rust's EUI_PORT.
export EUI_PORT="${EUI_PORT:-${PORT:-5666}}"

APP_DIR="/app"
RESTART_FLAG="$APP_DIR/.eui-update-restart"
child=""
stopping=0

handle_signal() {
  stopping=1
  if [ -n "$child" ]; then
    kill -TERM "$child" 2>/dev/null || true
  fi
}

trap handle_signal TERM INT

while [ "$stopping" -eq 0 ]; do
  "$APP_DIR/eui" serve &
  child=$!
  wait "$child"
  status=$?
  child=""

  if [ "$stopping" -ne 0 ]; then
    break
  fi

  if [ -f "$RESTART_FLAG" ]; then
    wait_sec=0
    while [ -f "$RESTART_FLAG" ] && [ "$wait_sec" -lt 120 ]; do
      sleep 1
      wait_sec=$((wait_sec + 1))
    done
    rm -f "$RESTART_FLAG"
    continue
  fi

  exit "$status"
done

exit 0
