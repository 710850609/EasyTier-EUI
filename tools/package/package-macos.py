#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI macOS headless 本地开发打包脚本。

仅用于本地调试/冒烟，不参与 GitHub Release，也不发布 macOS headless 产物。
正式发布的 macOS 桌面产物由 `package-desktop.py` 生成
`EasyTier-EUI-macos-<arm64|x64>-<version>.zip`（内含 `EasyTier-EUI.app`）。

产出 `<out-dir>/EasyTier-EUI-macos-<x64|arm64>-<version>.tar.gz`，
包含 `eui`（内嵌前端）、`eui.toml.example`、`README.txt`、`BUILD_INFO.txt`（标注
`product_variant=headless`、`release=false`），不含外置 `data/frontend`。
"""

import argparse
import os
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    ROOT,
    apply_frontend_embed_env,
    cargo_build,
    ensure_frontend,
    fail,
    load_version_defaults,
    out,
    resolve_build_version,
    resolve_et_version,
    write_artifact_manifest,
    write_build_info,
    write_unix_bundle,
)

PREFIX = "package-macos"


def normalize_arch(raw):
    value = str(raw).strip().lower()
    mapping = {
        "x86_64": ("x64", "x86_64-apple-darwin"),
        "x64": ("x64", "x86_64-apple-darwin"),
        "amd64": ("x64", "x86_64-apple-darwin"),
        "aarch64": ("arm64", "aarch64-apple-darwin"),
        "arm64": ("arm64", "aarch64-apple-darwin"),
    }
    if value not in mapping:
        fail(PREFIX, "不支持的 --arch: %s（支持 x64/arm64）" % raw)
    return mapping[value]


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(description="EasyTier-EUI macOS headless 本地开发包打包（不参与发布）")
    parser.add_argument("--version", dest="build_version", default=None, help="应用版本号")
    parser.add_argument("--et-version", default=None, help="EasyTier 内核版本")
    parser.add_argument("--arch", default="arm64", help="x64/arm64（兼容 x86_64/aarch64）")
    parser.add_argument("--target", default="", help="Rust target（默认按 arch 推导）")
    parser.add_argument("--features", default="serve,embed-frontend",
                        help="eui cargo features（默认 serve,embed-frontend）")
    parser.add_argument("--eui-bin", default="", help="已有 eui 二进制（跳过 cargo 构建）")
    parser.add_argument("--skip-build", action="store_true", help="跳过 cargo 构建")
    parser.add_argument("--offline", action="store_true", help="cargo --offline")
    parser.add_argument("--frontend-dist", default=str(ROOT / "frontend" / "dist"))
    parser.add_argument("--build-frontend", action="store_true", help="强制重新构建前端")
    parser.add_argument("--skip-frontend", action="store_true", help="跳过前端资源")
    parser.add_argument("--out-dir", default=str(ROOT / "artifacts" / "macos"))
    args = parser.parse_args()

    build_version = resolve_build_version(args.build_version, prefix=PREFIX)
    et_version = resolve_et_version(args.et_version)
    dist_arch, default_tgt = normalize_arch(args.arch)
    target = args.target.strip() or default_tgt
    env = os.environ.copy()
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version

    out(PREFIX, "版本: version=%s et_version=%s arch=%s" % (
        build_version, et_version, dist_arch
    ))
    frontend = ensure_frontend(
        PREFIX, args.frontend_dist, args.build_frontend, args.skip_frontend, env
    )
    will_build = not args.skip_build and not args.eui_bin
    apply_frontend_embed_env(PREFIX, env, frontend, args.features, will_build)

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
    if not args.skip_build and eui_bin is None:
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

    bundle_name = "EasyTier-EUI-macos-%s-%s" % (dist_arch, build_version)
    tarball = out_dir / (bundle_name + ".tar.gz")
    with tempfile.TemporaryDirectory(prefix="EasyTier-EUI-macos-pkg-") as tmp:
        write_unix_bundle(
            PREFIX,
            Path(tmp),
            bundle_name,
            tarball,
            eui_bin,
            build_version,
            et_version,
            {
                "arch": dist_arch,
                "target": target,
                "variant": "local-headless-dev",
                "product_variant": "headless",
                "release": "false",
                "features": args.features,
            },
        )
    write_build_info(
        out_dir / "BUILD_INFO.txt",
        {
            "version": build_version,
            "et_version": et_version,
            "arch": dist_arch,
            "target": target,
            "artifact": tarball.name,
            "variant": "local-headless-dev",
            "product_variant": "headless",
            "release": "false",
        },
    )
    write_artifact_manifest(PREFIX, out_dir)
    out(PREFIX, "打包完成: %s" % tarball)


if __name__ == "__main__":
    main()
