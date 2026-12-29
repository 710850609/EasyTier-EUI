#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI Linux 发行包统一打包脚本（本地 / GitHub Actions 共用）。

产出 `<out-dir>/EasyTier-EUI-linux-<x64|arm64|armv7|riscv64>-<musl|glibc>.tar.gz`，
包含 `eui`（内嵌前端）、`eui.toml.example`、`README.txt`、`BUILD_INFO.txt`，不含外置 `data/frontend`。

用法：
  python3 tools/package/package-linux.py --arch x86_64 --libc musl
  python3 tools/package/package-linux.py --arch x86_64 --libc musl --version 2.7.020701-957009 \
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
    fail,
    load_version_defaults,
    out,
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


def dist_arch(arch):
    return {
        "x86_64": "x64",
        "aarch64": "arm64",
        "armv7": "armv7",
        "riscv64": "riscv64",
    }[arch]


def default_target(arch, libc):
    abi = "gnu" if libc == "glibc" else "musl"
    if arch == "x86_64":
        return "x86_64-unknown-linux-%s" % abi
    if arch == "aarch64":
        return "aarch64-unknown-linux-%s" % abi
    if arch == "armv7":
        return "armv7-unknown-linux-%s" % ("gnueabihf" if libc == "glibc" else "musleabihf")
    if arch == "riscv64":
        return "riscv64gc-unknown-linux-%s" % abi
    fail(PREFIX, "无法推导 target: arch=%s libc=%s" % (arch, libc))


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(description="EasyTier-EUI Linux tar.gz 统一打包")
    parser.add_argument("--version", dest="build_version", default=None, help="应用版本号")
    parser.add_argument("--et-version", default=None, help="EasyTier 内核版本")
    parser.add_argument("--arch", default="x86_64", help="x86_64/aarch64/armv7/riscv64")
    parser.add_argument("--libc", choices=["musl", "glibc"], default="musl", help="Linux libc 类型")
    parser.add_argument("--max-glibc", default="2.28",
                        help="glibc 产物允许的最高符号版本（默认 2.28 基线）")
    parser.add_argument("--skip-binary-check", action="store_true",
                        help="跳过 eui 二进制的 libc 符号/依赖校验（不建议）")
    parser.add_argument("--target", default="", help="Rust target（默认按 arch/libc 推导）")
    parser.add_argument("--features", default="serve,embed-frontend",
                        help="eui cargo features（默认 serve,embed-frontend）")
    parser.add_argument("--eui-bin", default="", help="已有 eui 二进制（跳过 cargo 构建）")
    parser.add_argument("--skip-build", action="store_true", help="跳过 cargo 构建")
    parser.add_argument("--offline", action="store_true", help="cargo --offline")
    parser.add_argument("--frontend-dist", default=str(ROOT / "frontend" / "dist"))
    parser.add_argument("--build-frontend", action="store_true", help="强制重新构建前端")
    parser.add_argument("--skip-frontend", action="store_true", help="跳过前端资源")
    parser.add_argument("--out-dir", default=str(ROOT / "artifacts" / "linux"))
    args = parser.parse_args()

    build_version = resolve_build_version(args.build_version, prefix=PREFIX)
    et_version = resolve_et_version(args.et_version)
    arch = normalize_arch(args.arch)
    target = args.target.strip() or default_target(arch, args.libc)
    env = os.environ.copy()
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version
    # riscv64gc-unknown-linux-musl 默认非 static（目标 spec 无 crt-static-default）；
    # CI 中 setup-rust-toolchain 会设置 RUSTFLAGS=-D warnings，按 Cargo 优先级会覆盖
    # rust/.cargo/config.toml 的 target.rustflags，因此这里显式追加 crt-static。
    if args.libc == "musl" and target == "riscv64gc-unknown-linux-musl":
        crt_static_flag = "-C target-feature=+crt-static"
        existing_rustflags = env.get("RUSTFLAGS", "").strip()
        if crt_static_flag not in existing_rustflags:
            env["RUSTFLAGS"] = (existing_rustflags + " " + crt_static_flag).strip()

    out(PREFIX, "版本: version=%s et_version=%s arch=%s libc=%s" % (
        build_version, et_version, arch, args.libc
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
        check_cmd = [sys.executable, str(checker), str(eui_bin), "--libc", args.libc]
        if args.libc == "glibc":
            check_cmd.extend(["--max-glibc", args.max_glibc])
        run_cmd(PREFIX, check_cmd, ROOT, env)

    bundle_name = "EasyTier-EUI-linux-%s-%s" % (dist_arch(arch), args.libc)
    tarball = out_dir / (bundle_name + ".tar.gz")
    with tempfile.TemporaryDirectory(prefix="EasyTier-EUI-linux-pkg-") as tmp:
        write_unix_bundle(
            PREFIX,
            Path(tmp),
            bundle_name,
            tarball,
            eui_bin,
            build_version,
            et_version,
            {
                "arch": arch,
                "libc": args.libc,
                "target": target,
                "features": args.features,
            },
        )
    write_build_info(
        out_dir / "BUILD_INFO.txt",
        {
            "version": build_version,
            "et_version": et_version,
            "arch": arch,
            "libc": args.libc,
            "target": target,
            "artifact": tarball.name,
        },
    )
    write_artifact_manifest(PREFIX, out_dir)
    out(PREFIX, "打包完成: %s" % tarball)


if __name__ == "__main__":
    main()
