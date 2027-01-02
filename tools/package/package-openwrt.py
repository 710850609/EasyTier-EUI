#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""OpenWrt .ipk 统一打包脚本（本地 / GitHub Actions 共用，Python 3.7+）。

产出：
- `<out-dir>/eui_<version>_<arch>.ipk`（Rust `eui serve` 内嵌前端 + procd/UCI）
- `<out-dir>/luci-app-easytier-eui_<version>-1_all.ipk`（LuCI 客户端 JS view + menu/acl）
- 可选 `<out-dir>/app-meta-easytier-eui_<version>-1_all.ipk`（`--include-meta`；MIPS 默认生成）

默认 `--features serve,cgi-proxy,embed-frontend`，前端通过 `EUI_FRONTEND_DIST` 编译进
`eui` 可执行文件，包内不复制 `data/frontend`；OpenWrt 固定 Process 后端，
不内置 FFI。默认按 `et_version` 内置 `easytier-core` / `easytier-cli`；
`--skip-et-core` 可生成依赖外部 `easytier-core` 包的精简包。
`openwrt/` 目录是 SDK 构建与本地 ipk 打包共用的唯一包源码。

用法：
  python3 tools/package/package-openwrt.py --arch x86_64
  python3 tools/package/package-openwrt.py --arch x86_64 --skip-et-core
  bash tools/package/package-openwrt.sh --eui-bin path/to/eui --arch mips_24kc \
      --version 3.0.020701-123456 --et-version 2.7.1 --out-dir artifacts/openwrt
"""

import argparse
import json
import os
import shutil
import sys
import tarfile
import tempfile
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    ROOT,
    add_tar_bytes,
    add_tree_to_tar,
    apply_frontend_embed_env,
    cargo_build,
    copy_tree,
    ensure_frontend,
    et_arch_for_arch,
    fail,
    feature_enabled,
    load_version_defaults,
    out,
    prepare_et_core,
    resolve_build_version,
    resolve_et_version,
    write_artifact_manifest,
    write_build_info,
    write_text_lf,
)

PREFIX = "package-openwrt"
OPENWRT_DIR = ROOT / "openwrt"

ARCH_TARGETS = {
    "x86_64": "x86_64-unknown-linux-musl",
    "aarch64_generic": "aarch64-unknown-linux-musl",
    "aarch64_cortex-a53": "aarch64-unknown-linux-musl",
    "arm_cortex-a7_neon-vfpv4": "armv7-unknown-linux-musleabihf",
    "riscv64": "riscv64gc-unknown-linux-musl",
    "mips_24kc": "mips-unknown-linux-musl",
    "mipsel_24kc": "mipsel-unknown-linux-musl",
    "loongarch64": "loongarch64-unknown-linux-musl",
}


def dir_size_kb(root):
    total = 0
    for dirpath, _dirnames, filenames in os.walk(str(root)):
        for name in filenames:
            total += (Path(dirpath) / name).stat().st_size
    return max(1, (total + 1023) // 1024)


def build_ipk(work_dir, out_path, ctl_root, data_root, data_modes):
    work_dir = Path(work_dir)
    ctl_tgz = work_dir / "control.tar.gz"
    data_tgz = work_dir / "data.tar.gz"
    ctl_modes = {"postinst": 0o755, "prerm": 0o755}
    with tarfile.open(str(ctl_tgz), "w:gz", format=tarfile.GNU_FORMAT) as tar:
        add_tree_to_tar(tar, ctl_root, arc_prefix=".", file_modes=ctl_modes)
    with tarfile.open(str(data_tgz), "w:gz", format=tarfile.GNU_FORMAT) as tar:
        add_tree_to_tar(tar, data_root, arc_prefix=".", file_modes=data_modes)
    out_path = Path(out_path)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    if out_path.exists():
        out_path.unlink()
    with tarfile.open(str(out_path), "w:gz", format=tarfile.GNU_FORMAT) as tar:
        add_tar_bytes(tar, "./debian-binary", b"2.0\n", mode=0o644)
        add_tar_bytes(tar, "./control.tar.gz", ctl_tgz.read_bytes(), mode=0o644)
        add_tar_bytes(tar, "./data.tar.gz", data_tgz.read_bytes(), mode=0o644)


def write_eui_package(data_root, eui_bin, et_core_dir):
    data_root = Path(data_root)
    for rel in (
        "opt/easytier-eui/core",
        "opt/easytier-eui/data",
        "opt/easytier-eui/logs",
        "opt/easytier-eui/config",
        "etc/init.d",
        "etc/config",
        "www/cgi-bin",
    ):
        (data_root / rel).mkdir(parents=True, exist_ok=True)

    eui_dst = data_root / "opt/easytier-eui/eui"
    eui_dst.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(str(eui_bin), str(eui_dst))
    try:
        os.chmod(str(eui_dst), 0o755)
    except OSError:
        pass

    # Frontend is embedded into `eui`; never ship data/frontend.
    init_src = OPENWRT_DIR / "eui" / "files" / "easytier-eui.init"
    config_src = OPENWRT_DIR / "eui" / "files" / "easytier-eui.config"
    cgi_src = OPENWRT_DIR / "eui" / "files" / "easytier-eui.cgi"
    if not init_src.is_file():
        fail(PREFIX, "缺少 OpenWrt init 源文件: %s" % init_src)
    if not config_src.is_file():
        fail(PREFIX, "缺少 OpenWrt UCI 配置源文件: %s" % config_src)
    if not cgi_src.is_file():
        fail(PREFIX, "缺少 OpenWrt CGI 入口源文件: %s" % cgi_src)
    init_path = data_root / "etc/init.d/easytier-eui"
    write_text_lf(init_path, init_src.read_text(encoding="utf-8"))
    try:
        os.chmod(str(init_path), 0o755)
    except OSError:
        pass
    cgi_path = data_root / "www/cgi-bin/easytier-eui"
    write_text_lf(cgi_path, cgi_src.read_text(encoding="utf-8"))
    try:
        os.chmod(str(cgi_path), 0o755)
    except OSError:
        pass
    write_text_lf(
        data_root / "etc/config/easytier-eui",
        config_src.read_text(encoding="utf-8"),
    )

    if et_core_dir is not None:
        for name in ("easytier-core", "easytier-cli"):
            src = Path(et_core_dir) / name
            if not src.is_file():
                fail(PREFIX, "EasyTier core 目录缺少 %s: %s" % (name, et_core_dir))
            dst = data_root / "opt/easytier-eui/core" / name
            shutil.copy2(str(src), str(dst))
            try:
                os.chmod(str(dst), 0o755)
            except OSError:
                pass


def write_eui_control(ctl_root, arch, pkg_version, installed_size, bundle_core=True):
    ctl_root = Path(ctl_root)
    ctl_root.mkdir(parents=True, exist_ok=True)
    depends = "libc" if bundle_core else "libc, easytier-core"
    write_text_lf(
        ctl_root / "control",
        """Package: eui
Version: %s
Depends: %s
Source: EasyTier-EUI
SourceName: eui
License: GPL-3.0-only
Section: net
Architecture: %s
Installed-Size: %d
Maintainer: EasyTier-EUI <https://github.com/710850609/EasyTier-EUI>
Description: EasyTier-EUI headless backend (Rust, embedded frontend, Process backend)
"""
        % (pkg_version, depends, arch, installed_size),
    )
    write_text_lf(ctl_root / "conffiles", "/etc/config/easytier-eui\n")
    write_text_lf(
        ctl_root / "postinst",
        """#!/bin/sh
[ -n "${IPKG_INSTROOT}" ] || {
  [ -x /etc/init.d/easytier-eui ] && /etc/init.d/easytier-eui enable
  if command -v uci >/dev/null 2>&1; then
    if [ -z "$(uci -q get uhttpd.main.config)" ]; then
      uci -q delete uhttpd.easytier_eui
      uci set uhttpd.easytier_eui='httpauth'
      uci set uhttpd.easytier_eui.prefix='/cgi-bin/easytier-eui'
      uci set uhttpd.easytier_eui.username='root'
      uci set uhttpd.easytier_eui.password='$p$root'
      uci -q del_list uhttpd.main.httpauth='easytier_eui'
      uci add_list uhttpd.main.httpauth='easytier_eui'
      uci commit uhttpd
      [ -x /etc/init.d/uhttpd ] && /etc/init.d/uhttpd restart
    else
      echo "WARN: uhttpd.main.config is customized; add '/cgi-bin/easytier-eui:root:$p$root' to it manually." >&2
    fi
  fi
}
exit 0
""",
    )
    write_text_lf(
        ctl_root / "prerm",
        """#!/bin/sh
[ -n "${IPKG_INSTROOT}" ] || {
  if [ -x /etc/init.d/easytier-eui ]; then
    /etc/init.d/easytier-eui stop
  elif [ -x /opt/easytier-eui/eui ]; then
    EUI_HOME=/opt/easytier-eui /opt/easytier-eui/eui stop-all || true
  fi
  if [ -x /opt/easytier-eui/eui ]; then
    EUI_HOME=/opt/easytier-eui /opt/easytier-eui/eui openwrt-cleanup || true
  fi
  if command -v uci >/dev/null 2>&1; then
    uci -q del_list uhttpd.main.httpauth='easytier_eui'
    uci -q delete uhttpd.easytier_eui
    uci commit uhttpd
    [ -x /etc/init.d/uhttpd ] && /etc/init.d/uhttpd restart
  fi
}
exit 0
""",
    )
    for name in ("postinst", "prerm"):
        try:
            os.chmod(str(ctl_root / name), 0o755)
        except OSError:
            pass


def write_luci_package(data_root):
    data_root = Path(data_root)
    src_pkg = OPENWRT_DIR / "luci-app-easytier-eui"
    src_htdocs = src_pkg / "htdocs"
    src_root = src_pkg / "root"
    if not src_htdocs.is_dir() or not src_root.is_dir():
        fail(PREFIX, "缺少 LuCI 包源文件: %s" % src_pkg)
    # htdocs/luci-static/... -> /www/luci-static/...
    copy_tree(src_htdocs, data_root / "www")
    # root/usr/share/... -> /usr/share/...
    copy_tree(src_root, data_root)
    for rel in (
        "www/luci-static/resources/view/easytier-eui.js",
        "usr/share/luci/menu.d/luci-app-easytier-eui.json",
        "usr/share/rpcd/acl.d/luci-app-easytier-eui.json",
    ):
        if not (data_root / rel).is_file():
            fail(PREFIX, "LuCI ipk 缺少文件: %s" % rel)


def write_luci_control(ctl_root, luci_version, installed_size):
    ctl_root = Path(ctl_root)
    ctl_root.mkdir(parents=True, exist_ok=True)
    write_text_lf(
        ctl_root / "control",
        """Package: luci-app-easytier-eui
Version: %s
Depends: luci-base, eui
Source: EasyTier-EUI
SourceName: luci-app-easytier-eui
License: GPL-3.0-only
Section: luci
Architecture: all
Installed-Size: %d
Maintainer: EasyTier-EUI <https://github.com/710850609/EasyTier-EUI>
Description: LuCI status page and launcher for EasyTier-EUI Web UI
"""
        % (luci_version, installed_size),
    )
    write_text_lf(
        ctl_root / "postinst",
        """#!/bin/sh
[ -n "${IPKG_INSTROOT}" ] || rm -f /tmp/luci-indexcache
exit 0
""",
    )
    try:
        os.chmod(str(ctl_root / "postinst"), 0o755)
    except OSError:
        pass


def split_meta_version(build_version):
    value = str(build_version).strip()
    if "-" in value:
        base, release = value.rsplit("-", 1)
        if release.isdigit():
            return base, int(release)
    return value, 1


def write_meta_package(data_root, build_version):
    data_root = Path(data_root)
    src_pkg = OPENWRT_DIR / "istore" / "app-meta-easytier-eui"
    config_src = src_pkg / "config.sh"
    logo_src = src_pkg / "logo.png"
    if not config_src.is_file():
        fail(PREFIX, "缺少 iStore meta config.sh: %s" % config_src)
    if not logo_src.is_file():
        fail(PREFIX, "缺少 iStore meta logo.png: %s" % logo_src)
    for rel in (
        "usr/lib/opkg/meta",
        "usr/libexec/istorea",
        "www/luci-static/resources/app-icons",
    ):
        (data_root / rel).mkdir(parents=True, exist_ok=True)
    config_dst = data_root / "usr/libexec/istorea/easytier-eui.sh"
    shutil.copy2(str(config_src), str(config_dst))
    try:
        os.chmod(str(config_dst), 0o755)
    except OSError:
        pass
    shutil.copy2(
        str(logo_src),
        str(data_root / "www/luci-static/resources/app-icons/easytier-eui.png"),
    )
    meta_version, meta_release = split_meta_version(build_version)
    info = {
        "name": "easytier-eui",
        "title": "EasyTier-EUI",
        "title_en": "EasyTier-EUI",
        "entry": "/cgi-bin/luci/admin/services/easytier-eui",
        "author": "EasyTier-EUI",
        "website": "https://github.com/710850609/EasyTier-EUI",
        "version": meta_version,
        "release": meta_release,
        "arch": ["x86_64", "aarch64"],
        "description": "EasyTier 异地组网 Web 管理界面",
        "description_en": "Web UI and service backend for EasyTier mesh VPN",
        "autoconf": ["enable"],
        "uci": "easytier-eui",
        "tags": ["net", "vpn"],
        "depends": ["eui", "luci-app-easytier-eui"],
    }
    (data_root / "usr/lib/opkg/meta/easytier-eui.json").write_bytes(
        (json.dumps(info, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    )


def write_meta_control(ctl_root, meta_version, installed_size):
    ctl_root = Path(ctl_root)
    ctl_root.mkdir(parents=True, exist_ok=True)
    write_text_lf(
        ctl_root / "control",
        """Package: app-meta-easytier-eui
Version: %s
Depends: eui, luci-app-easytier-eui
Source: EasyTier-EUI
SourceName: app-meta-easytier-eui
License: GPL-3.0-only
Section: meta
Architecture: all
Installed-Size: %d
Maintainer: EasyTier-EUI <https://github.com/710850609/EasyTier-EUI>
Description: Metadata for easytier-eui
"""
        % (meta_version, installed_size),
    )


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(description="EasyTier-EUI OpenWrt ipk 统一打包")
    parser.add_argument("--eui-bin", default="", help="已有 eui 二进制（跳过 cargo 构建）")
    parser.add_argument("--version", dest="build_version", default=None,
                        help="已解析完整版本号覆盖（留空由 EUI_APP_VERSION/EUI_ET_VERSION/EUI_PRERELEASE 自动生成）")
    parser.add_argument("--et-version", default=None, help="EasyTier 内核版本")
    parser.add_argument("--arch", default="x86_64", help="OpenWrt 包架构标识（如 x86_64/mips_24kc）")
    parser.add_argument("--target", default="", help="Rust target（默认按 arch 推导）")
    parser.add_argument("--features", default="serve,cgi-proxy,embed-frontend",
                        help="eui cargo features（默认 serve,cgi-proxy,embed-frontend）")
    parser.add_argument("--skip-build", action="store_true", help="跳过 cargo 构建")
    parser.add_argument("--offline", action="store_true", help="cargo --offline")
    parser.add_argument("--frontend-dist", default=str(ROOT / "frontend" / "dist"))
    parser.add_argument("--build-frontend", action="store_true", help="强制重新构建前端")
    parser.add_argument("--skip-frontend", action="store_true", help="跳过前端构建（仅配合 --eui-bin）")
    parser.add_argument("--et-core-dir", default="", help="已有 EasyTier core/cli 目录")
    parser.add_argument("--et-zip", default="", help="EasyTier release zip 路径")
    parser.add_argument("--include-et-core", action="store_true",
                        help="兼容旧参数；默认已内置 easytier-core/cli")
    parser.add_argument("--skip-et-core", action="store_true",
                        help="不内置 core/cli，改为依赖外部 easytier-core 包（/usr/bin 软链接回退）")
    parser.add_argument("--include-meta", action="store_true",
                        help="同时生成 iStore app-meta-easytier-eui ipk")
    parser.add_argument("--out-dir", default=str(ROOT / "artifacts" / "openwrt"))
    args = parser.parse_args()

    et_version = resolve_et_version(args.et_version)
    build_version = resolve_build_version(
        args.build_version, prefix=PREFIX, et_version=et_version
    )
    arch = str(args.arch).strip()
    target = args.target.strip() or ARCH_TARGETS.get(arch, "")
    env = os.environ.copy()
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version

    out(PREFIX, "版本: version=%s et_version=%s arch=%s features=%s" % (
        build_version, et_version, arch, args.features
    ))
    frontend = ensure_frontend(
        PREFIX, args.frontend_dist, args.build_frontend, args.skip_frontend, env
    )

    out_dir = Path(args.out_dir)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)

    eui_bin = None
    if args.eui_bin:
        eui_bin = Path(args.eui_bin)
        if not eui_bin.is_absolute() and not eui_bin.is_file():
            candidate = ROOT / eui_bin
            if candidate.is_file():
                eui_bin = candidate
        if not eui_bin.is_file():
            fail(PREFIX, "--eui-bin 不存在: %s" % args.eui_bin)
    will_build = not args.skip_build and eui_bin is None
    apply_frontend_embed_env(PREFIX, env, frontend, args.features, will_build)
    if will_build:
        if arch.startswith("mips") or arch.startswith("mipsel"):
            fail(PREFIX, "MIPS 目标需要先用 build-std 构建 eui，再通过 --eui-bin 传入")
        if not target:
            fail(PREFIX, "未知 arch=%s，请指定 --target 或传 --eui-bin" % arch)
        eui_bin = cargo_build(
            PREFIX,
            "eui",
            args.features,
            target=target,
            profile="release",
            offline=args.offline,
            env=env,
            bin_name="eui",
        )
    if eui_bin is None:
        fail(PREFIX, "缺少 --eui-bin 或请去掉 --skip-build")
    if not eui_bin.is_file():
        fail(PREFIX, "eui 二进制不存在: %s" % eui_bin)

    version_norm = build_version.replace("-", ".")
    pkg_version = version_norm + "-1"
    luci_version = version_norm + "-1"
    meta_version = version_norm + "-1"

    if args.skip_et_core and (args.et_core_dir or args.et_zip):
        fail(PREFIX, "--skip-et-core 不能与 --et-core-dir / --et-zip 同时使用")

    with tempfile.TemporaryDirectory(prefix="EasyTier-EUI-openwrt-pkg-") as tmp:
        work = Path(tmp)
        et_core_dir = None
        if not args.skip_et_core:
            et_core_dir = prepare_et_core(
                PREFIX,
                et_version,
                et_arch_for_arch(arch),
                args.et_core_dir or os.environ.get("ET_CORE_DIR", ""),
                args.et_zip or os.environ.get("ET_ZIP", ""),
                work,
                allow_download=True,
                skip=False,
                et_platform="linux",
            )

        eui_data = work / "eui" / "data"
        eui_ctl = work / "eui" / "control"
        write_eui_package(eui_data, eui_bin, et_core_dir)
        write_eui_control(
            eui_ctl,
            arch,
            pkg_version,
            dir_size_kb(eui_data),
            bundle_core=et_core_dir is not None,
        )

        luci_data = work / "luci" / "data"
        luci_ctl = work / "luci" / "control"
        write_luci_package(luci_data)
        write_luci_control(luci_ctl, luci_version, dir_size_kb(luci_data))

        eui_data_modes = {
            "opt/easytier-eui/eui": 0o755,
            "opt/easytier-eui/core/easytier-core": 0o755,
            "opt/easytier-eui/core/easytier-cli": 0o755,
            "etc/init.d/easytier-eui": 0o755,
            "www/cgi-bin/easytier-eui": 0o755,
        }

        eui_ipk = out_dir / ("eui_%s_%s.ipk" % (build_version, arch))
        luci_ipk = out_dir / ("luci-app-easytier-eui_%s-1_all.ipk" % build_version)
        build_ipk(work / "eui", eui_ipk, eui_ctl, eui_data, eui_data_modes)
        build_ipk(work / "luci", luci_ipk, luci_ctl, luci_data, {})
        artifacts = [eui_ipk.name, luci_ipk.name]

        if args.include_meta:
            meta_data = work / "meta" / "data"
            meta_ctl = work / "meta" / "control"
            write_meta_package(meta_data, build_version)
            write_meta_control(meta_ctl, meta_version, dir_size_kb(meta_data))
            meta_ipk = out_dir / ("app-meta-easytier-eui_%s-1_all.ipk" % build_version)
            build_ipk(
                work / "meta",
                meta_ipk,
                meta_ctl,
                meta_data,
                {"usr/libexec/istorea/easytier-eui.sh": 0o755},
            )
            artifacts.append(meta_ipk.name)

        for name in artifacts:
            path = out_dir / name
            out(PREFIX, "已生成: %s (%d B)" % (path, path.stat().st_size))

    write_build_info(
        out_dir / "BUILD_INFO.txt",
        {
            "version": build_version,
            "et_version": et_version,
            "arch": arch,
            "target": target,
            "features": args.features,
            "frontend_embed": "true" if feature_enabled(args.features, "embed-frontend") else "false",
            "eui_core": "bundled" if et_core_dir is not None else "external",
            "artifacts": ",".join(artifacts),
        },
    )
    write_artifact_manifest(PREFIX, out_dir)
    out(PREFIX, "打包完成: version=%s et_version=%s out=%s" % (
        build_version, et_version, out_dir
    ))


if __name__ == "__main__":
    main()
