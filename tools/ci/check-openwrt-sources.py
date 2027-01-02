#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""OpenWrt / iStore 包源码静态校验（CI 与本地共用，Python 3.7+）。

检查 `openwrt/` 下标准包源码与 `tools/package/package-openwrt.py` 是否满足
`docs/plans/rust/17-openwrt-istore-packaging.md` §6.1 的静态约束：
- eui 包内嵌前端（serve,embed-frontend + EUI_REQUIRE_FRONTEND_EMBED=1）、固定 Process 后端；
- init/config 仅由 eui 包拥有，LuCI 包为客户端 JS view、不依赖 luci-compat、无 Lua/config/init；
- menu.d / acl.d JSON 可解析，JS 语法检查（有 node 时）与禁用项检查；
- iStore meta 包只有 META_* / logo.png / config.sh，不装应用清单与注册链接；
- easytier-core 源码包存在，包内不内置 FFI。
"""

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
OPENWRT = ROOT / "openwrt"
EUI = OPENWRT / "eui"
LUCI = OPENWRT / "luci-app-easytier-eui"
META = OPENWRT / "istore" / "app-meta-easytier-eui"

failures = []
checks = 0


def check(cond, msg):
    global checks
    checks += 1
    if not cond:
        failures.append(msg)


def read(path):
    return path.read_text(encoding="utf-8", errors="replace")


def run_syntax(cmd, path, label):
    if not shutil.which(cmd[0]):
        print("WARN: skip %s syntax check (%s not found)" % (label, cmd[0]))
        return
    proc = subprocess.run(cmd + [str(path)], capture_output=True, text=True)
    check(proc.returncode == 0, "%s syntax failed: %s" % (label, proc.stderr.strip() or path))


def main():
    # --- eui package -------------------------------------------------------
    eui_mk = read(EUI / "Makefile")
    check("RUST_PKG_FEATURES:=serve,cgi-proxy,embed-frontend" in eui_mk,
          "eui Makefile must build with serve,cgi-proxy,embed-frontend")
    check("EUI_REQUIRE_FRONTEND_EMBED=1" in eui_mk,
          "eui Makefile must require frontend embedding")
    check("core-host" not in eui_mk and "eui-et-ffi" not in eui_mk,
          "eui Makefile must not enable FFI/core-host on OpenWrt")
    check("./files/easytier-eui.cgi $(1)/www/cgi-bin/easytier-eui" in eui_mk,
          "eui Makefile must install /www/cgi-bin/easytier-eui CGI entry")
    check("uhttpd.easytier_eui" in eui_mk and "easytier_eui.prefix='/cgi-bin/easytier-eui'" in eui_mk,
          "eui Makefile postinst must configure uhttpd Basic Auth for /cgi-bin/easytier-eui")
    check("Package/eui/conffiles" in eui_mk and "/etc/config/easytier-eui" in eui_mk,
          "eui package must own /etc/config/easytier-eui conffiles")
    check("EUI_BUNDLE_CORE?=1" in eui_mk and "EUI_BUNDLE_CORE=0" in eui_mk,
          "eui Makefile must default to bundled core and keep EUI_BUNDLE_CORE=0 external support")
    check("+easytier-core" in eui_mk,
          "eui Makefile must keep external easytier-core dependency path for EUI_BUNDLE_CORE=0")
    check("EUI_ET_CORE_DIR" in eui_mk and "easytier-core" in eui_mk and "easytier-cli" in eui_mk,
          "eui Makefile must install bundled easytier-core/cli when EUI_BUNDLE_CORE=1")
    check("Package/eui/prerm" in eui_mk
          and "/opt/easytier-eui/eui stop-all" in eui_mk,
          "eui Makefile prerm must fall back to eui stop-all on uninstall")
    check("/opt/easytier-eui/eui openwrt-cleanup" in eui_mk,
          "eui Makefile prerm must run eui openwrt-cleanup to remove managed UCI sections")

    init_path = EUI / "files" / "easytier-eui.init"
    config_path = EUI / "files" / "easytier-eui.config"
    cgi_path = EUI / "files" / "easytier-eui.cgi"
    check(init_path.is_file(), "missing eui init script")
    check(config_path.is_file(), "missing eui UCI config")
    check(cgi_path.is_file(), "missing eui CGI entry")
    if init_path.is_file():
        init = read(init_path)
        check("procd_set_param command /opt/easytier-eui/eui serve" in init,
              "init must run /opt/easytier-eui/eui serve")
        check("EUI_HOME=/opt/easytier-eui" in init,
              "init must set EUI_HOME=/opt/easytier-eui")
        env_lines = [line.strip() for line in init.splitlines()
                     if line.strip().startswith("procd_set_param env ")]
        check(len(env_lines) == 1
              and all(token in env_lines[0] for token in
                      ("EUI_HOME=/opt/easytier-eui", "EUI_LOG_LEVEL=",
                       "EUI_SOCKET=/var/run/easytier-eui.sock")),
              "init must pass EUI_HOME/EUI_LOG_LEVEL/EUI_SOCKET in one "
              "procd_set_param env call (repeated calls overwrite the env table)")
        check("EUI_HOST=" not in init and "EUI_PORT=" not in init,
              "init must not set EUI_HOST/EUI_PORT (UDS-only)")
        check("EUI_SOCKET=/var/run/easytier-eui.sock" in init,
              "init must enable UDS gateway at /var/run/easytier-eui.sock")
        check("ln -sf" in init and "/usr/bin/" in init and "easytier-core" in init
              and "easytier-cli" in init,
              "init must link external easytier-core/cli from /usr/bin")
        check("start-all" in init and "stop-all" in init and "stop_service()" in init,
              "init must start/stop autostart networking and STUN via eui start-all/stop-all")
        check("openwrt-cleanup" in init,
              "init stop must run eui openwrt-cleanup to remove managed UCI sections")
        run_syntax(["sh", "-n"], init_path, "eui init")
    if cgi_path.is_file():
        cgi = read(cgi_path)
        for token in ("exec /opt/easytier-eui/eui cgi-proxy",
                      "EUI_CGI_PROXY_SOCKET=\"/var/run/easytier-eui.sock\"",
                      "EUI_HOME=/opt/easytier-eui"):
            check(token in cgi, "CGI entry missing: %s" % token)
        run_syntax(["sh", "-n"], cgi_path, "eui CGI entry")
    if config_path.is_file():
        cfg = read(config_path)
        for token in ("config easytier-eui 'main'", "option enabled '1'",
                      "option log_level 'warn'"):
            check(token in cfg, "UCI config missing: %s" % token)
        check("option host" not in cfg and "option port" not in cfg,
              "UCI config must not define host/port (UDS-only)")

    # --- LuCI package ------------------------------------------------------
    luci_mk = read(LUCI / "Makefile")
    check("LUCI_DEPENDS:=+luci-base +eui" in luci_mk,
          "LuCI Makefile must depend on luci-base and eui")
    check("luci-compat" not in luci_mk.replace("no luci-compat", ""),
          "LuCI Makefile must not depend on luci-compat")
    check("LUCI_PKGARCH:=all" in luci_mk, "LuCI Makefile must set LUCI_PKGARCH:=all")
    check("/etc/config/easytier-eui" not in luci_mk and "/etc/init.d/easytier-eui" not in luci_mk,
          "LuCI package must not own config/init")
    check(not (LUCI / "etc").exists(), "LuCI package source must not contain etc/")
    check(not (LUCI / "usr" / "lib" / "lua").exists() and
          not (LUCI / "luasrc").exists(),
          "LuCI package must not contain Lua controller/view")

    js_path = LUCI / "htdocs" / "luci-static" / "resources" / "view" / "easytier-eui.js"
    menu_path = LUCI / "root" / "usr" / "share" / "luci" / "menu.d" / "luci-app-easytier-eui.json"
    acl_path = LUCI / "root" / "usr" / "share" / "rpcd" / "acl.d" / "luci-app-easytier-eui.json"
    for path in (js_path, menu_path, acl_path):
        check(path.is_file(), "missing LuCI resource: %s" % path.relative_to(ROOT))

    if js_path.is_file():
        js = read(js_path)
        for token in ("'require view'", "'require ui'",
                      "view.extend", "E('iframe'", "'/cgi-bin/easytier-eui/'"):
            check(token in js, "LuCI JS view missing: %s" % token)
        for forbidden in ("window.open", "fs.read", "poll.add",
                          "luci-compat", "luci.dispatcher", "<%", "template("):
            check(forbidden not in js, "LuCI JS view contains forbidden token: %s" % forbidden)
        run_syntax(["node", "--check"], js_path, "LuCI JS view")

    for path in (menu_path, acl_path):
        if not path.is_file():
            continue
        try:
            data = json.loads(read(path))
        except Exception as exc:
            check(False, "invalid JSON %s: %s" % (path.relative_to(ROOT), exc))
            continue
        check(isinstance(data, dict) and len(data) > 0,
              "empty/invalid JSON object: %s" % path.relative_to(ROOT))
        if path == menu_path:
            entry = data.get("admin/services/easytier-eui", {})
            action = entry.get("action", {}) if isinstance(entry, dict) else {}
            check(action.get("type") == "view" and action.get("path") == "easytier-eui",
                  "menu.d must register admin/services/easytier-eui JS view")
            deps = entry.get("depends", {}) if isinstance(entry, dict) else {}
            check("luci-app-easytier-eui" in deps.get("acl", []),
                  "menu.d must depend on luci-app-easytier-eui ACL")
        if path == acl_path:
            check("luci-app-easytier-eui" in data, "acl.d missing ACL section")

    # --- iStore meta package ----------------------------------------------
    meta_mk = read(META / "Makefile")
    for token in ("PKG_VERSION:=", "PKG_RELEASE:=", "META_TITLE:=",
                  "META_DEPENDS:=+eui +luci-app-easytier-eui",
                  "META_ARCH:=", "META_LUCI_ENTRY:=/cgi-bin/luci/admin/services/easytier-eui",
                  "include ../../meta.mk"):
        check(token in meta_mk, "meta Makefile missing: %s" % token)
    check("/usr/share/linkease" not in meta_mk and "apps.d" not in meta_mk,
          "meta package must not install app manifests/registration links")
    check((META / "config.sh").is_file(), "missing meta config.sh")
    check((META / "logo.png").is_file(), "missing meta logo.png")
    check((OPENWRT / "meta.mk").is_file(), "missing openwrt/meta.mk for local/SDK meta builds")
    if (META / "config.sh").is_file():
        cfg = read(META / "config.sh")
        check("uci -q batch" in cfg and "commit easytier-eui" in cfg and
              "/etc/init.d/easytier-eui" in cfg,
              "meta config.sh must configure UCI and start/stop service")
        run_syntax(["sh", "-n"], META / "config.sh", "meta config.sh")

    # --- optional EasyTier core source package ----------------------------
    core_mk_path = OPENWRT / "easytier-core" / "Makefile"
    check(core_mk_path.is_file(), "missing openwrt/easytier-core/Makefile")
    if core_mk_path.is_file():
        core_mk = read(core_mk_path)
        for token in ("PKG_NAME:=easytier-core", "EasyTier/EasyTier", "easytier-core", "easytier-cli"):
            check(token in core_mk, "easytier-core Makefile missing: %s" % token)

    # --- local packaging script / smoke scripts ---------------------------
    pkg_py_path = ROOT / "tools" / "package" / "package-openwrt.py"
    check(pkg_py_path.is_file(), "missing package-openwrt.py")
    if pkg_py_path.is_file():
        pkg_py = read(pkg_py_path)
        check('default="serve,cgi-proxy,embed-frontend"' in pkg_py,
              "package-openwrt.py must default to serve,cgi-proxy,embed-frontend")
        check("copy_tree(frontend" not in pkg_py and
              '"opt/easytier-eui/data/frontend"' not in pkg_py,
              "package-openwrt.py must not package external data/frontend")
        check("EUI_FRONTEND_DIR" not in pkg_py,
              "package-openwrt.py must not set EUI_FRONTEND_DIR")
        check("--include-meta" in pkg_py, "package-openwrt.py must support --include-meta")
        check("--skip-et-core" in pkg_py and "args.skip_et_core" in pkg_py,
              "package-openwrt.py must keep --skip-et-core external mode")
        check("if not args.skip_et_core:" in pkg_py,
              "package-openwrt.py must bundle ET core by default")
        check("libc, easytier-core" in pkg_py,
              "package-openwrt.py external mode must depend on easytier-core")
        check("luci-compat" not in pkg_py, "package-openwrt.py must not emit luci-compat")
        check("usr/lib/lua" not in pkg_py, "package-openwrt.py must not emit Lua LuCI files")
        check("easytier-eui.cgi" in pkg_py and "www/cgi-bin/easytier-eui" in pkg_py,
              "package-openwrt.py must install /www/cgi-bin/easytier-eui CGI entry")
        check("uhttpd.easytier_eui" in pkg_py and "/cgi-bin/easytier-eui" in pkg_py,
              "package-openwrt.py must configure uhttpd Basic Auth for /cgi-bin/easytier-eui")
        check("/opt/easytier-eui/eui stop-all" in pkg_py
              and "elif [ -x /opt/easytier-eui/eui ]" in pkg_py,
              "package-openwrt.py prerm must fall back to eui stop-all on uninstall")
        check("/opt/easytier-eui/eui openwrt-cleanup" in pkg_py,
              "package-openwrt.py prerm must run eui openwrt-cleanup")

    for rel in ("tools/ci/smoke-openwrt-ipk.sh", "tools/ci/smoke-linux-eui.sh"):
        path = ROOT / rel
        check(path.is_file(), "missing %s" % rel)
        if path.is_file() and os.name != "nt":
            run_syntax(["bash", "-n"], path, rel)

    # --- Python / shell scripts syntax (optional on Windows) --------------
    if os.name != "nt":
        for rel in ("tools/package/package-openwrt.py",):
            path = ROOT / rel
            if path.is_file():
                proc = subprocess.run(
                    [sys.executable, "-m", "py_compile", str(path)],
                    capture_output=True, text=True,
                )
                check(proc.returncode == 0,
                      "py_compile failed: %s %s" % (rel, proc.stderr.strip()))

    if failures:
        print("OPENWRT_STATIC_FAIL (%d/%d checks failed):" % (len(failures), checks),
              file=sys.stderr)
        for item in failures:
            print("  - " + item, file=sys.stderr)
        return 1
    print("OPENWRT_STATIC_OK (%d checks)" % checks)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
