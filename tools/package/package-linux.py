#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI Linux 无头发行包打包脚本（本地 / GitHub Actions 共用）。

产出 `<out-dir>/EasyTier-EUI-linux-headless-<x86_64|aarch64|armv7|riscv64>-<version>.tar.gz`，
单一 musl 静态通用包（不区分 glibc/musl），包含 `eui`（内嵌前端）、按 `et_version`
下载的 `core/easytier-core` / `core/easytier-cli`、`eui.toml.example`、`README.txt`、
`BUILD_INFO.txt`，不含外置 `data/frontend`。

Linux 桌面绿色版由 `package-desktop.py` 生成（`EasyTier-EUI-linux-<arch>-<version>.tar.gz`）。

用法：
  python3 tools/package/package-linux.py --arch x86_64
  python3 tools/package/package-linux.py --arch x86_64 --version 3.0.020701-123456 \
      --et-version 2.7.1 --eui-bin /path/to/eui --out-dir artifacts/linux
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
    et_arch_for_arch,
    fail,
    load_version_defaults,
    out,
    prepare_et_core,
    resolve_build_version,
    resolve_et_version,
    run_cmd,
    write_artifact_manifest,
    write_build_info,
    write_unix_bundle,
)

PREFIX = "package-linux"


def normalize_arch(raw):
    value = str(raw).strip().lower()
    mapping = {
        "x86_64": "x86_64",
        "amd64": "x86_64",
        "aarch64": "aarch64",
        "arm64": "aarch64",
        "armv7": "armv7",
        "armv7l": "armv7",
        "riscv64": "riscv64",
    }
    if value not in mapping:
        fail(PREFIX, "不支持的 --arch: %s（支持 x86_64/aarch64/armv7/riscv64）" % raw)
    return mapping[value]


def default_target(arch):
    if arch == "x86_64":
        return "x86_64-unknown-linux-musl"
    if arch == "aarch64":
        return "aarch64-unknown-linux-musl"
    if arch == "armv7":
        return "armv7-unknown-linux-musleabihf"
    if arch == "riscv64":
        return "riscv64gc-unknown-linux-musl"
    fail(PREFIX, "无法推导 target: arch=%s" % arch)


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(description="EasyTier-EUI Linux 无头 tar.gz 打包（musl 静态）")
    parser.add_argument("--version", dest="build_version", default=None,
                        help="已解析完整版本号覆盖（留空由 EUI_APP_VERSION/EUI_ET_VERSION/EUI_PRERELEASE 自动生成）")
    parser.add_argument("--et-version", default=None, help="EasyTier 内核版本")
    parser.add_argument("--arch", default="x86_64", help="x86_64/aarch64/armv7/riscv64")
    parser.add_argument("--skip-binary-check", action="store_true",
                        help="跳过 eui 二进制的 musl 静态链接/依赖校验（不建议）")
    parser.add_argument("--target", default="", help="Rust target（默认按 arch 推导 musl target）")
    parser.add_argument("--features", default="serve,embed-frontend",
                        help="eui cargo features（默认 serve,embed-frontend）")
    parser.add_argument("--eui-bin", default="", help="已有 eui 二进制（跳过 cargo 构建）")
    parser.add_argument("--skip-build", action="store_true", help="跳过 cargo 构建")
    parser.add_argument("--offline", action="store_true", help="cargo --offline")
    parser.add_argument("--frontend-dist", default=str(ROOT / "frontend" / "dist"))
    parser.add_argument("--build-frontend", action="store_true", help="强制重新构建前端")
    parser.add_argument("--skip-frontend", action="store_true", help="跳过前端资源")
    parser.add_argument("--et-core-dir", default="",
                        help="已有 EasyTier core/cli 目录（含 easytier-core/easytier-cli）")
    parser.add_argument("--et-zip", default="", help="EasyTier release zip 路径")
    parser.add_argument("--skip-et-core", action="store_true",
                        help="不内置 EasyTier core/cli（默认按 et_version 下载并打包）")
    parser.add_argument("--out-dir", default=str(ROOT / "artifacts" / "linux"))
    args = parser.parse_args()

    et_version = resolve_et_version(args.et_version)
    build_version = resolve_build_version(
        args.build_version, prefix=PREFIX, et_version=et_version
    )
    arch = normalize_arch(args.arch)
    target = args.target.strip() or default_target(arch)
    env = os.environ.copy()
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version
    # riscv64gc-unknown-linux-musl 默认非 static（目标 spec 无 crt-static-default）；
    # CI 中 setup-rust-toolchain 会设置 RUSTFLAGS=-D warnings，按 Cargo 优先级会覆盖
    # rust/.cargo/config.toml 的 target.rustflags，因此这里显式追加 crt-static。
    if target == "riscv64gc-unknown-linux-musl":
        crt_static_flag = "-C target-feature=+crt-static"
        existing_rustflags = env.get("RUSTFLAGS", "").strip()
        if crt_static_flag not in existing_rustflags:
            env["RUSTFLAGS"] = (existing_rustflags + " " + crt_static_flag).strip()

    out(PREFIX, "版本: version=%s et_version=%s arch=%s variant=headless libc=musl" % (
        build_version, et_version, arch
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
    if not args.skip_binary_check:
        checker = ROOT / "tools" / "ci" / "check_linux_binary.py"
        if not checker.is_file():
            fail(PREFIX, "缺少 Linux 二进制校验脚本: %s" % checker)
        check_cmd = [sys.executable, str(checker), str(eui_bin)]
        run_cmd(PREFIX, check_cmd, ROOT, env)

    bundle_name = "EasyTier-EUI-linux-headless-%s-%s" % (arch, build_version)
    tarball = out_dir / (bundle_name + ".tar.gz")
    with tempfile.TemporaryDirectory(prefix="EasyTier-EUI-linux-pkg-") as tmp:
        work = Path(tmp)
        et_core_dir = prepare_et_core(
            PREFIX,
            et_version,
            et_arch_for_arch(arch),
            args.et_core_dir or os.environ.get("ET_CORE_DIR", ""),
            args.et_zip or os.environ.get("ET_ZIP", ""),
            work,
            allow_download=True,
            skip=args.skip_et_core,
            et_platform="linux",
        )
        core_state = "bundled" if et_core_dir is not None else "external"
        write_unix_bundle(
            PREFIX,
            work,
            bundle_name,
            tarball,
            eui_bin,
            build_version,
            et_version,
            {
                "arch": arch,
                "libc": "musl",
                "target": target,
                "features": args.features,
                "variant": "headless",
                "product_variant": "headless",
                "eui_core": core_state,
            },
            et_core_dir=et_core_dir,
        )
    write_build_info(
        out_dir / "BUILD_INFO.txt",
        {
            "version": build_version,
            "et_version": et_version,
            "platform": "linux-headless-%s" % arch,
            "arch": arch,
            "libc": "musl",
            "target": target,
            "variant": "headless",
            "product_variant": "headless",
            "eui_core": core_state,
            "artifact": tarball.name,
        },
    )
    write_artifact_manifest(PREFIX, out_dir)
    out(PREFIX, "打包完成: %s" % tarball)


if __name__ == "__main__":
    main()
