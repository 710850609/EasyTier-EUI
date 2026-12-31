#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""将 OpenWrt 构建产物打包为按固件版本/架构区分的 release zip。

输入为 rust-build.yml 下载的 artifact 目录（dist/<artifact-name>），
输出为 EasyTier-EUI-openwrt-<series>-<version>-<arch>.zip。
每个 zip 内保留 OpenWrt 原始包名，并附中英文安装说明；iStore meta 放 optional/。
"""

import argparse
import json
import shutil
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "package"))
from package_common import fail, out, write_text_lf  # noqa: E402

PREFIX = "bundle-openwrt"

INSTALL_ZH = """EasyTier-EUI OpenWrt 安装说明
================================

本压缩包包含对应 OpenWrt 版本/架构所需的安装包。

1. 确认固件与架构
   - 24.10 使用 .ipk（opkg）
   - 25.12 使用 .apk（apk）
   - x86_64 / aarch64_generic / mips_24kc / mipsel_24kc 必须与路由器架构一致
   - 不要把 .ipk 和 .apk 混用

2. 安装必需包（解压后在本目录执行，二选一）
   24.10（opkg）：
     opkg update
     opkg install ./*.ipk

   25.12（apk）：
     apk add --allow-untrusted ./*.apk

   以上命令只安装本目录的主包与 LuCI 包；iStore 元数据包在 optional/ 子目录。

3. 可选：iStoreOS 应用中心元数据
   如果希望在 iStore 应用中心显示/管理 EasyTier-EUI，安装 optional/ 目录下的
   app-meta-easytier-eui 包；普通 OpenWrt/QWRT 不需要安装。

4. 安装后访问
   - LuCI 菜单：Services -> EasyTier-EUI
   - 首次访问会弹出浏览器 Basic Auth 认证框，用户名 root，密码为路由器系统 root 密码
   - 请确保 root 已设置密码；root 密码为空时 uhttpd 不会启用该保护
   - 不再使用独立端口 15666；入口统一为 /cgi-bin/easytier-eui/
   - 服务管理：/etc/init.d/easytier-eui restart|stop|start

5. 说明
   - 主包已内置 easytier-core / easytier-cli，无需单独安装 easytier-core。
   - 卸载：先卸载 luci-app-easytier-eui，再卸载 eui。
"""

INSTALL_EN = """EasyTier-EUI OpenWrt Installation
=================================

This archive contains packages for the matching OpenWrt release and architecture.

1. Check firmware and architecture
   - 24.10 uses .ipk (opkg)
   - 25.12 uses .apk (apk)
   - x86_64 / aarch64_generic / mips_24kc / mipsel_24kc must match your router
   - Do not mix .ipk and .apk packages

2. Install required packages (run in the extracted directory, choose one)
   24.10 (opkg):
     opkg update
     opkg install ./*.ipk

   25.12 (apk):
     apk add --allow-untrusted ./*.apk

   These commands install only the main package and LuCI package; the iStore
   metadata package is under optional/.

3. Optional: iStoreOS app-center metadata
   Install the app-meta-easytier-eui package under optional/ only if you want
   EasyTier-EUI to appear and be managed in the iStore app center.

4. Access after installation
   - LuCI menu: Services -> EasyTier-EUI
   - First access prompts for browser Basic Auth: user root, password is the
     router system root password
   - Make sure root has a password; uhttpd will not enforce this protection
     when the root password is empty
   - Standalone port 15666 is no longer used; the single entry point is
     /cgi-bin/easytier-eui/
   - Service: /etc/init.d/easytier-eui restart|stop|start

5. Notes
   - The main package already bundles easytier-core / easytier-cli.
   - To uninstall: remove luci-app-easytier-eui first, then eui.
"""


def classify(name):
    base = name
    if base.startswith("EasyTier-EUI-"):
        base = base[len("EasyTier-EUI-"):]
    elif base.startswith("EasyTier-EUI_"):
        base = base[len("EasyTier-EUI_"):]
    if base.startswith("luci-app-easytier-eui"):
        return "luci"
    if base.startswith("app-meta-easytier-eui"):
        return "meta"
    if base.startswith("eui") or (base[0].isdigit() and base.endswith(".apk")):
        return "eui"
    if name.startswith("EasyTier-EUI_") and name.endswith(".ipk"):
        return "eui"
    return None


def main():
    parser = argparse.ArgumentParser(description="Bundle OpenWrt release packages into per-arch zip")
    parser.add_argument("--input-root", required=True, help="Directory containing downloaded build artifacts")
    parser.add_argument("--out-dir", required=True, help="Output directory for final zip bundles")
    parser.add_argument("--version", required=True, help="Unified EUI version, e.g. 3.0.020702-978068")
    parser.add_argument("--sdk-map", required=True, help="JSON map: artifact_name -> sdk_version")
    args = parser.parse_args()
    input_root = Path(args.input_root)
    out_dir = Path(args.out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    sdk_map = json.loads(Path(args.sdk_map).read_text(encoding="utf-8-sig"))
    grouped = {}
    for artifact_name, sdk_version in sdk_map.items():
        artifact_dir = input_root / artifact_name
        if not artifact_dir.is_dir():
            fail(PREFIX, "artifact dir missing: %s" % artifact_dir)
        packages = [p for p in artifact_dir.iterdir() if p.is_file() and p.suffix in (".ipk", ".apk")]
        if not packages:
            fail(PREFIX, "no ipk/apk in %s" % artifact_dir)
        formats = {p.suffix for p in packages}
        if len(formats) != 1:
            fail(PREFIX, "mixed ipk/apk in %s" % artifact_dir)
        fmt = next(iter(formats))
        arch = artifact_name.rsplit("-", 1)[-1]
        if fmt == ".ipk":
            series = "24.10"
        else:
            series = sdk_version[:5]
            if series != "25.12":
                fail(PREFIX, "unsupported apk sdk series: %s" % sdk_version)
        eui_pkgs = [p for p in packages if classify(p.name) == "eui"]
        luci_pkgs = [p for p in packages if classify(p.name) == "luci"]
        meta_pkgs = [p for p in packages if classify(p.name) == "meta"]
        if len(eui_pkgs) != 1 or len(luci_pkgs) != 1 or len(meta_pkgs) > 1:
            fail(PREFIX, "unexpected package set in %s: %s" % (artifact_name, [p.name for p in packages]))
        key = (series, arch, fmt)
        if key in grouped:
            fail(PREFIX, "duplicate bundle target: %s" % (key,))
        grouped[key] = {
            "eui": eui_pkgs[0],
            "luci": luci_pkgs[0],
            "meta": meta_pkgs[0] if meta_pkgs else None,
            "sdk": sdk_version,
        }
    if not grouped:
        fail(PREFIX, "no bundles to create")
    for (series, arch, fmt), info in sorted(grouped.items()):
        bundle_name = "EasyTier-EUI-openwrt-%s-%s-%s" % (series, args.version, arch)
        stage = out_dir / (bundle_name + ".stage")
        if stage.exists():
            shutil.rmtree(stage)
        stage.mkdir(parents=True)
        write_text_lf(stage / "INSTALL.zh-CN.txt", INSTALL_ZH)
        write_text_lf(stage / "INSTALL.en.txt", INSTALL_EN)
        shutil.copy2(info["eui"], stage / info["eui"].name)
        shutil.copy2(info["luci"], stage / info["luci"].name)
        if info["meta"]:
            (stage / "optional").mkdir()
            shutil.copy2(info["meta"], stage / "optional" / info["meta"].name)
        zpath = out_dir / (bundle_name + ".zip")
        if zpath.exists():
            zpath.unlink()
        with zipfile.ZipFile(zpath, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            for p in sorted(stage.rglob("*")):
                if p.is_file():
                    zf.write(p, p.relative_to(stage).as_posix())
        shutil.rmtree(stage)
        out(PREFIX, "created %s (sdk=%s)" % (zpath.name, info["sdk"]))


if __name__ == "__main__":
    main()
