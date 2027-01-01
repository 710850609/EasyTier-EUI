#!/usr/bin/env bash
# OpenWrt .ipk smoke: validate eui ipk structure, embedded frontend, init script
# and eui serve API; optionally validate LuCI JS view ipk and iStore meta ipk.
# usage: smoke-openwrt-ipk.sh <eui-ipk> [luci-ipk] [meta-ipk]
set -euo pipefail

EUI_IPK="${1:-}"
LUCI_IPK="${2:-}"
META_IPK="${3:-}"
EXPECT_ARCH="${EUI_EXPECT_ARCH:-x86_64}"

fail() {
  echo "SMOKE_FAIL: $*" >&2
  exit 1
}

if [ -z "$EUI_IPK" ] || [ ! -f "$EUI_IPK" ]; then
  echo "ipk not found: ${EUI_IPK:-<empty>}" >&2
  exit 1
fi

WORK="$(mktemp -d "${TMPDIR:-/tmp}/eui-smoke-ipk-XXXXXX")"
cleanup() {
  case "$WORK" in
    /tmp/eui-smoke-ipk-*|"${TMPDIR:-/tmp}"/eui-smoke-ipk-*) rm -rf -- "$WORK" ;;
  esac
}
trap cleanup EXIT

extract_ipk() {
  local ipk="$1" dest="$2"
  mkdir -p "$dest/outer" "$dest/root" "$dest/ctl"
  tar -xzf "$ipk" -C "$dest/outer"
  test -f "$dest/outer/debian-binary" || fail "missing debian-binary in $ipk"
  test -f "$dest/outer/control.tar.gz" || fail "missing control.tar.gz in $ipk"
  test -f "$dest/outer/data.tar.gz" || fail "missing data.tar.gz in $ipk"
  test "$(cat "$dest/outer/debian-binary")" = "2.0" || fail "bad debian-binary in $ipk"
  tar -xzf "$dest/outer/data.tar.gz" -C "$dest/root"
  tar -xzf "$dest/outer/control.tar.gz" -C "$dest/ctl"
}

# --- eui package -----------------------------------------------------------
extract_ipk "$EUI_IPK" "$WORK/eui"
ROOT="$WORK/eui/root"
CTL="$WORK/eui/ctl"

test -f "$CTL/control" || fail "missing control"
grep -q '^Package: eui$' "$CTL/control" || fail "wrong Package"
grep -q "^Architecture: ${EXPECT_ARCH}$" "$CTL/control" || fail "wrong Architecture"
grep -q '^Version: ' "$CTL/control" || fail "missing Version"
grep -q '^/etc/config/easytier-eui$' "$CTL/conffiles" || fail "config not in conffiles"
test -x "$ROOT/opt/easytier-eui/eui" || fail "eui binary missing"
test ! -e "$ROOT/opt/easytier-eui/data/frontend" || fail "external data/frontend must not be shipped"
test -x "$ROOT/etc/init.d/easytier-eui" || fail "init script missing"
test -f "$ROOT/etc/config/easytier-eui" || fail "uci config missing"
test -x "$CTL/postinst" || fail "postinst missing"
test -x "$CTL/prerm" || fail "prerm missing"

sh -n "$ROOT/etc/init.d/easytier-eui"
sh -n "$CTL/postinst"
sh -n "$CTL/prerm"
grep -q 'procd_set_param command /opt/easytier-eui/eui serve' "$ROOT/etc/init.d/easytier-eui" || fail "init command mismatch"
grep -q 'EUI_HOME=/opt/easytier-eui' "$ROOT/etc/init.d/easytier-eui" || fail "init EUI_HOME missing"
ENV_LINES="$(grep -c '^[[:space:]]*procd_set_param env ' "$ROOT/etc/init.d/easytier-eui" || true)"
[ "$ENV_LINES" = "1" ] || fail "init must call procd_set_param env once (got $ENV_LINES; repeated calls overwrite env table)"
for token in 'EUI_HOME=/opt/easytier-eui' 'EUI_LOG_LEVEL=' 'EUI_SOCKET=/var/run/easytier-eui.sock'; do
  grep -q "$token" "$ROOT/etc/init.d/easytier-eui" || fail "init env missing: $token"
done
if grep -qE 'EUI_HOST=|EUI_PORT=' "$ROOT/etc/init.d/easytier-eui"; then
  fail "init must not set EUI_HOST/EUI_PORT (UDS-only)"
fi
grep -q 'ln -sf "/usr/bin/' "$ROOT/etc/init.d/easytier-eui" || fail "init external core link missing"
grep -q '/opt/easytier-eui/eui start-all' "$ROOT/etc/init.d/easytier-eui" || fail "init start-all missing"
grep -q '/opt/easytier-eui/eui stop-all' "$ROOT/etc/init.d/easytier-eui" || fail "init stop-all missing"
grep -q 'stop_service()' "$ROOT/etc/init.d/easytier-eui" || fail "init stop_service missing"
grep -q '/opt/easytier-eui/eui stop-all' "$CTL/prerm" || fail "prerm must call eui stop-all fallback"
if grep -q 'procd_set_param env EUI_FRONTEND_DIR' "$ROOT/etc/init.d/easytier-eui"; then
  fail "init must not set EUI_FRONTEND_DIR (frontend is embedded)"
fi
test -x "$ROOT/www/cgi-bin/easytier-eui" || fail "CGI entry missing"
grep -q 'exec /opt/easytier-eui/eui cgi-proxy' "$ROOT/www/cgi-bin/easytier-eui" || fail "CGI entry must exec eui cgi-proxy"
grep -q 'EUI_CGI_PROXY_SOCKET="/var/run/easytier-eui.sock"' "$ROOT/www/cgi-bin/easytier-eui" || fail "CGI entry socket mismatch"
sh -n "$ROOT/www/cgi-bin/easytier-eui"

# Verify CGI-proxy over UDS while the packaged eui serve is running.
bash "$(dirname "$0")/smoke-eui-cgi-proxy.sh" "$ROOT/opt/easytier-eui/eui" "$ROOT/www/cgi-bin/easytier-eui"
for bin in easytier-core easytier-cli; do
  if [ "${EUI_EXPECT_BUNDLED_CORE:-0}" = "1" ]; then
    test -x "$ROOT/opt/easytier-eui/core/$bin" || fail "bundled $bin missing"
  fi
  if [ -e "$ROOT/opt/easytier-eui/core/$bin" ]; then
    test -x "$ROOT/opt/easytier-eui/core/$bin" || fail "bundled $bin not executable"
  fi
done

# Run package binary smoke (serve + API + embedded frontend; no data/frontend).
bash "$(dirname "$0")/smoke-linux-eui.sh" "$ROOT/opt/easytier-eui/eui"

grep -q 'uhttpd.easytier_eui' "$CTL/postinst" || fail "postinst missing uhttpd Basic Auth setup"

# --- optional LuCI JS view package ----------------------------------------
if [ -n "$LUCI_IPK" ]; then
  [ -f "$LUCI_IPK" ] || fail "luci ipk not found: $LUCI_IPK"
  extract_ipk "$LUCI_IPK" "$WORK/luci"
  ROOT="$WORK/luci/root"
  CTL="$WORK/luci/ctl"
  grep -q '^Package: luci-app-easytier-eui$' "$CTL/control" || fail "wrong LuCI Package"
  grep -q '^Architecture: all$' "$CTL/control" || fail "LuCI Architecture must be all"
  grep -q '^Depends: .*luci-base' "$CTL/control" || fail "LuCI must depend on luci-base"
  grep -q '^Depends: .*eui' "$CTL/control" || fail "LuCI must depend on eui"
  if grep -q 'luci-compat' "$CTL/control"; then
    fail "LuCI must not depend on luci-compat"
  fi
  test -f "$ROOT/www/luci-static/resources/view/easytier-eui.js" || fail "LuCI JS view missing"
  test -f "$ROOT/usr/share/luci/menu.d/luci-app-easytier-eui.json" || fail "LuCI menu.d missing"
  test -f "$ROOT/usr/share/rpcd/acl.d/luci-app-easytier-eui.json" || fail "LuCI acl.d missing"
  test ! -e "$ROOT/usr/lib/lua" || fail "LuCI ipk must not ship Lua"
  test ! -e "$ROOT/etc/config/easytier-eui" || fail "LuCI ipk must not own UCI config"
  test ! -e "$ROOT/etc/init.d/easytier-eui" || fail "LuCI ipk must not own init script"
  if grep -Eq 'luci-compat|luci\.dispatcher|<%' "$ROOT/www/luci-static/resources/view/easytier-eui.js"; then
    fail "LuCI JS view contains forbidden legacy references"
  fi
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$ROOT/usr/share/luci/menu.d/luci-app-easytier-eui.json" \
      "$ROOT/usr/share/rpcd/acl.d/luci-app-easytier-eui.json" <<'PY'
import json
import sys
for path in sys.argv[1:]:
    with open(path, encoding="utf-8") as fh:
        json.load(fh)
PY
  fi
  if command -v node >/dev/null 2>&1; then
    node --check "$ROOT/www/luci-static/resources/view/easytier-eui.js"
  fi
fi

# --- optional iStore meta package -----------------------------------------
if [ -n "$META_IPK" ]; then
  [ -f "$META_IPK" ] || fail "meta ipk not found: $META_IPK"
  extract_ipk "$META_IPK" "$WORK/meta"
  ROOT="$WORK/meta/root"
  CTL="$WORK/meta/ctl"
  grep -q '^Package: app-meta-easytier-eui$' "$CTL/control" || fail "wrong meta Package"
  grep -q '^Architecture: all$' "$CTL/control" || fail "meta Architecture must be all"
  grep -q '^Depends: .*eui' "$CTL/control" || fail "meta must depend on eui"
  grep -q '^Depends: .*luci-app-easytier-eui' "$CTL/control" || fail "meta must depend on LuCI package"
  test -f "$ROOT/usr/lib/opkg/meta/easytier-eui.json" || fail "meta JSON missing"
  test -x "$ROOT/usr/libexec/istorea/easytier-eui.sh" || fail "meta config.sh missing"
  test -f "$ROOT/www/luci-static/resources/app-icons/easytier-eui.png" || fail "meta icon missing"
  test ! -e "$ROOT/usr/share/linkease" || fail "meta must not install app registration"
  test ! -e "$ROOT/www/luci-static/resources/view/easytier-eui.js" || fail "meta must not copy runtime assets"
  sh -n "$ROOT/usr/libexec/istorea/easytier-eui.sh"
  if command -v python3 >/dev/null 2>&1; then
    python3 - "$ROOT/usr/lib/opkg/meta/easytier-eui.json" <<'PY'
import json
import sys
with open(sys.argv[1], encoding="utf-8") as fh:
    data = json.load(fh)
assert data.get("name") == "easytier-eui", data
assert "eui" in data.get("depends", []), data
assert "luci-app-easytier-eui" in data.get("depends", []), data
PY
  fi
fi

echo "SMOKE_OK ipk $(basename "$EUI_IPK") size=$(wc -c <"$EUI_IPK")"
