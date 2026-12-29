#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI Windows headless 本地开发打包脚本。

仅用于本地调试/冒烟，不参与 GitHub Release，也不发布 Windows headless 产物。
正式发布的 Windows 桌面产物由 `package-desktop.py` 生成
`EasyTier-EUI-windows-x86_64-<version>.zip`。

功能：
- 构建 `eui.exe`（默认 features: serve,cgi,core-host,embed-frontend）并注入 EUI_BUILD_VERSION / EUI_ET_VERSION
- 同步/构建前端 `frontend/dist`，通过 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1` 编译进可执行文件
- 组装 `EasyTier-EUI-windows-x64-<version>/`（eui.exe（内嵌前端）+ README + start-eui.bat + eui.toml.example，不含 data/frontend）
- 生成 `<out-dir>/EasyTier-EUI-windows-x64-<version>.zip`（本地开发包）
- 写入 `<out-dir>/BUILD_INFO.txt`

用法：
  tools\\package\\package-windows.cmd --offline
  tools\\package\\package-windows.cmd --version 2.7.020701-957009 --et-version 2.7.1 --skip-build --eui-exe path\\eui.exe
  bash tools/package/package-windows.sh --skip-build --eui-exe /path/to/eui.exe
"""

import argparse
import os
import shutil
import sys
import tempfile
import zipfile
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
    resolve_ffi_version,
    detect_ffi_version,
    et_versions_compatible,
    write_artifact_manifest,
    write_build_info,
)

PREFIX = "package-windows"
WIN_OUT_DEFAULT = ROOT / "artifacts" / "windows"


def write_text_crlf(path, text):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    data = text.replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-8")
    path.write_bytes(data)


def zip_dir(src_root, root_name, zip_path):
    zip_path = Path(zip_path)
    zip_path.parent.mkdir(parents=True, exist_ok=True)
    if zip_path.exists():
        zip_path.unlink()
    with zipfile.ZipFile(str(zip_path), "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        for dirpath, _dirnames, filenames in os.walk(str(src_root)):
            for name in sorted(filenames):
                src = Path(dirpath) / name
                rel = src.relative_to(src_root).as_posix()
                zf.write(str(src), "%s/%s" % (root_name, rel))


def write_headless_files(stage, eui_exe, build_version, et_version, ffi_version, features):
    bundle_name = "EasyTier-EUI-windows-x64-%s" % build_version
    platform_label = "windows-x64"
    root = stage / bundle_name
    root.mkdir(parents=True, exist_ok=True)
    shutil.copy2(str(eui_exe), str(root / "eui.exe"))
    readme = (
        "EasyTier-EUI Windows x64 (headless, local development package)\n"
        "双击 start-eui.bat 或在本目录执行: eui.exe serve\n"
        "启动后浏览器访问: http://127.0.0.1:5666/\n"
        "前端已内嵌到 eui.exe；EUI_FRONTEND_DIR 可显式覆盖为外部目录\n"
        "可选 FFI 模式: eui.exe core-host\n"
        "注意: 本包仅用于本地调试，不随 GitHub Release 发布\n"
        "应用版本: %s\n"
        "EasyTier 版本: %s\n" % (build_version, et_version)
    )
    write_text_crlf(root / "README.txt", readme)
    write_text_crlf(
        root / "start-eui.bat",
        "@echo off\ncd /d \"%~dp0\"\neui.exe serve\n",
    )
    write_text_crlf(
        root / "eui.toml.example",
        "# 复制为 eui.toml 后可按需修改（EUI_* 环境变量优先）\n"
        "[server]\n"
        "host = \"127.0.0.1\"\n"
        "port = 5666\n"
        "base_uri = \"/cgi/ThirdParty/EasyTier-EUI/index.cgi\"\n"
        "# https = true\n",
    )
    info = {
        "version": build_version,
        "et_version": et_version,
        "platform": platform_label,
        "variant": "local-headless-dev",
        "product_variant": "headless",
        "release": "false",
        "features": features,
    }
    if ffi_version:
        info["ffi_version"] = ffi_version
    write_build_info(root / "BUILD_INFO.txt", info)
    return root


def update_extracted_dir(out_dir, stage_root):
    """同步解压目录便于本地直接运行（保留已有其它文件，不删除用户数据）。"""
    target = out_dir / stage_root.name
    target.mkdir(parents=True, exist_ok=True)
    for dirpath, _dirnames, filenames in os.walk(str(stage_root)):
        rel = Path(dirpath).relative_to(stage_root)
        tdir = target / rel
        tdir.mkdir(parents=True, exist_ok=True)
        for name in filenames:
            shutil.copy2(os.path.join(dirpath, name), str(tdir / name))


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(
        description="EasyTier-EUI Windows 统一打包（本地 / GitHub Actions 共用）"
    )
    parser.add_argument("--version", dest="build_version", default=None,
                        help="应用版本号（默认读取 version.env / settings_service.rs）")
    parser.add_argument("--et-version", default=None,
                        help="EasyTier 内核版本（默认读取 version.env）")
    parser.add_argument("--ffi-version", default=None,
                        help="内置 FFI 版本号（可选，默认从 easytier_ffi.dll 识别）")
    parser.add_argument("--ffi-lib", default="", help="easytier_ffi.dll 路径（可选版本识别）")
    parser.add_argument("--target", default="", help="Rust target（默认当前 host）")
    parser.add_argument("--features", default=None,
                        help="eui cargo features（默认 serve,cgi,core-host,embed-frontend）")
    parser.add_argument("--eui-exe", default="", help="已有 eui.exe（跳过 cargo 构建）")
    parser.add_argument("--skip-build", action="store_true", help="跳过 cargo 构建")
    parser.add_argument("--offline", action="store_true", help="cargo --offline")
    parser.add_argument("--frontend-dist", default=str(ROOT / "frontend" / "dist"))
    parser.add_argument("--build-frontend", action="store_true", help="强制重新构建前端")
    parser.add_argument("--skip-frontend", action="store_true", help="跳过前端资源")
    parser.add_argument("--out-dir", default=str(WIN_OUT_DEFAULT))
    args = parser.parse_args()
    if args.features is None:
        args.features = "serve,cgi,core-host,embed-frontend"

    build_version = resolve_build_version(args.build_version, prefix=PREFIX)
    et_version = resolve_et_version(args.et_version)
    ffi_version = resolve_ffi_version(args.ffi_version)
    if not ffi_version:
        candidates = []
        if args.ffi_lib:
            candidates.append(Path(args.ffi_lib))
        env_lib = os.environ.get("EUI_FFI_LIB")
        if env_lib:
            candidates.append(Path(env_lib))
        ffi_version = detect_ffi_version(candidates)
    if ffi_version and not et_versions_compatible(et_version, ffi_version):
        fail(
            PREFIX,
            "FFI 版本 %s 与统一配置的 EasyTier 版本 %s 不一致"
            % (ffi_version, et_version),
        )

    env = os.environ.copy()
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version
    if ffi_version:
        env["EUI_FFI_VERSION"] = ffi_version

    out(PREFIX, "版本: version=%s et_version=%s%s" % (
        build_version, et_version, (" ffi_version=%s" % ffi_version) if ffi_version else ""
    ))

    frontend = ensure_frontend(
        PREFIX, args.frontend_dist, args.build_frontend, args.skip_frontend, env
    )
    will_build = not args.skip_build and not args.eui_exe
    apply_frontend_embed_env(PREFIX, env, frontend, args.features, will_build)

    out_dir = Path(args.out_dir)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)

    eui_exe = None
    if args.eui_exe:
        eui_exe = Path(args.eui_exe)
        if not eui_exe.is_absolute() and not eui_exe.is_file():
            candidate = ROOT / eui_exe
            if candidate.is_file():
                eui_exe = candidate
        if not eui_exe.is_file():
            fail(PREFIX, "--eui-exe 不存在: %s" % args.eui_exe)
    if not args.skip_build and not eui_exe:
        eui_exe = cargo_build(
            PREFIX,
            "eui",
            args.features,
            target=args.target or None,
            profile="release",
            offline=args.offline,
            env=env,
            bin_name="eui.exe",
        )
    if eui_exe is None:
        fail(PREFIX, "缺少 --eui-exe 或请去掉 --skip-build")
    if not eui_exe.is_file():
        fail(PREFIX, "eui.exe 不存在: %s" % eui_exe)

    with tempfile.TemporaryDirectory(prefix="EasyTier-EUI-windows-pkg-") as tmp:
        stage = Path(tmp)
        headless_root = write_headless_files(
            stage, eui_exe, build_version, et_version, ffi_version, args.features,
        )
        headless_zip = out_dir / (headless_root.name + ".zip")
        zip_dir(headless_root, headless_root.name, headless_zip)
        update_extracted_dir(out_dir, headless_root)
        out(PREFIX, "已生成: %s (%d B)" % (headless_zip, headless_zip.stat().st_size))

    info = {
        "version": build_version,
        "et_version": et_version,
        "platform": "windows-x64",
        "variant": "local-headless-dev",
        "product_variant": "headless",
        "release": "false",
        "features": args.features,
        "target": args.target or "host",
    }
    if ffi_version:
        info["ffi_version"] = ffi_version
    write_build_info(out_dir / "BUILD_INFO.txt", info)
    write_artifact_manifest(PREFIX, out_dir)
    out(PREFIX, "打包完成: version=%s et_version=%s out=%s" % (
        build_version, et_version, out_dir
    ))


if __name__ == "__main__":
    main()
