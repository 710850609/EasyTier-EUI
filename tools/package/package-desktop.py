#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI Tauri 2 桌面壳统一打包脚本（Windows 10/11 + macOS）。

产物：
- Windows x64：`eui-desktop-<version>-x64-setup.exe`（NSIS）+ `eui-desktop-<version>-x64.msi`
- macOS x64/aarch64：`eui-desktop-<version>-<x64|aarch64>.dmg`
- `<out-dir>/BUILD_INFO.txt` / `checksums.txt` / `artifact-sizes.json`

桌面壳链接共享 `eui` crate，构建时注入 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1`，
将前端内嵌进单可执行文件；版本号从统一配置解析并转换为合法 semver 传给 Tauri bundler。
无签名证书/公证凭据时输出 unsigned 预览包（BUILD_INFO 标注 signing=unsigned-preview）。

用法：
  python3 tools/package/package-desktop.py --target x86_64-pc-windows-msvc
  python3 tools/package/package-desktop.py --target aarch64-apple-darwin \
      --version 2.7.020701-957009 --et-version 2.7.1
"""

import argparse
import json
import os
import platform
import shutil
import sys
import tempfile
import zipfile
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    ROOT,
    apply_frontend_embed_env,
    ensure_frontend,
    fail,
    load_version_defaults,
    out,
    resolve_build_version,
    resolve_et_version,
    run_cmd,
    write_artifact_manifest,
    write_build_info,
)

PREFIX = "package-desktop"
DESKTOP_DIR = ROOT / "rust" / "apps" / "eui-desktop" / "src-tauri"
DESKTOP_FEATURES = "serve,core-host,embed-frontend"


def normalize_semver(raw, prefix=PREFIX):
    """把统一版本号（如 2.7.020701-957009）转成 Tauri/MSI 可接受的 semver。

    SemVer 数值标识符不允许前导零：2.7.020701 -> 2.7.20701。
    """
    value = str(raw or "").strip().lstrip("vV")
    main, _, build = value.partition("+")
    core, sep, pre = main.partition("-")
    parts = core.split(".")
    if len(parts) not in (2, 3) or any(not p.isdigit() for p in parts):
        fail(prefix, "版本号无法转换为 semver: %s" % raw)
    normalized = [str(int(p)) for p in parts]
    if len(normalized) == 2:
        normalized.append("0")
    result = ".".join(normalized)
    if sep:
        pre_parts = []
        for token in pre.split("."):
            if not token:
                fail(prefix, "版本号 prerelease 为空: %s" % raw)
            if token.isdigit():
                pre_parts.append(str(int(token)))
            elif all(c.isalnum() or c == "-" for c in token):
                pre_parts.append(token)
            else:
                fail(prefix, "版本号 prerelease 非法: %s" % raw)
        result += "-" + ".".join(pre_parts)
    if build:
        result += "+" + build
    return result


def normalize_windows_msi_semver(version, prefix=PREFIX):
    """Windows Installer's optional numeric prerelease field is a 16-bit value.

    Tauri rejects numeric prerelease identifiers > 65535 for the MSI target.
    Fold large build identifiers into 1..65535; installer filenames and
    BUILD_INFO keep the original unified version.
    """
    core, sep, pre = version.partition("-")
    if not sep:
        return version
    parts = pre.split(".")
    if len(parts) == 1 and parts[0].isdigit():
        number = int(parts[0])
        if number > 65535:
            number = number % 65535 or 65535
            return "%s-%d" % (core, number)
    return version


def resolve_target(raw):
    value = str(raw or "").strip()
    if not value:
        machine = platform.machine().lower()
        if sys.platform.startswith("win"):
            value = "x86_64-pc-windows-msvc"
        elif sys.platform == "darwin":
            value = (
                "aarch64-apple-darwin"
                if machine in ("arm64", "aarch64")
                else "x86_64-apple-darwin"
            )
        else:
            fail(
                PREFIX,
                "当前系统 %s 不提供 Tauri 桌面壳；仅支持 Windows 10/11 x64 与 macOS x64/aarch64"
                % sys.platform,
            )
    mapping = {
        "x86_64-pc-windows-msvc": ("windows", "x64"),
        "x86_64-apple-darwin": ("macos", "x64"),
        "aarch64-apple-darwin": ("macos", "aarch64"),
    }
    if value not in mapping:
        fail(
            PREFIX,
            "不支持的桌面壳 target: %s（支持 x86_64-pc-windows-msvc / "
            "x86_64-apple-darwin / aarch64-apple-darwin）" % value,
        )
    platform_name, arch = mapping[value]
    if platform_name == "windows" and not sys.platform.startswith("win"):
        fail(PREFIX, "Windows 桌面壳需在 Windows 主机构建: %s" % value)
    if platform_name == "macos" and sys.platform != "darwin":
        fail(PREFIX, "macOS 桌面壳需在 macOS 主机构建: %s" % value)
    return value, platform_name, arch


def resolve_tauri_command(explicit):
    if explicit:
        return [explicit]
    env_bin = os.environ.get("EUI_TAURI_BIN", "").strip()
    if env_bin:
        return [env_bin]
    names = (
        ("tauri.cmd", "tauri.exe", "tauri")
        if os.name == "nt"
        else ("tauri",)
    )
    for name in names:
        found = shutil.which(name)
        if found:
            return [found]
    cargo_tauri = shutil.which("cargo-tauri")
    cargo = shutil.which("cargo")
    if cargo_tauri and cargo:
        return [cargo, "tauri"]
    npx = shutil.which("npx.cmd" if os.name == "nt" else "npx")
    if npx:
        return [npx, "--yes", "@tauri-apps/cli@^2"]
    fail(
        PREFIX,
        "未找到 Tauri CLI；请先安装 @tauri-apps/cli（npm install -g @tauri-apps/cli@^2）"
        " 或 cargo install tauri-cli --locked，或通过 --tauri-bin 指定",
    )


def sanitize_signing_env(env):
    """Remove empty signing secrets so Tauri treats them as unsigned instead of misconfigured."""
    for key in (
        "APPLE_CERTIFICATE",
        "APPLE_CERTIFICATE_PASSWORD",
        "APPLE_SIGNING_IDENTITY",
        "APPLE_ID",
        "APPLE_PASSWORD",
        "APPLE_TEAM_ID",
        "APPLE_API_ISSUER",
        "APPLE_API_KEY",
        "APPLE_API_KEY_PATH",
        "TAURI_WINDOWS_CERTIFICATE_THUMBPRINT",
        "TAURI_WINDOWS_TIMESTAMP_URL",
        "TAURI_WINDOWS_DIGEST_ALGORITHM",
    ):
        if not env.get(key, "").strip():
            env.pop(key, None)
    return env


def build_config_override(platform_name, tauri_version, env):
    bundle_targets = ["nsis", "msi"] if platform_name == "windows" else ["app", "dmg"]
    config = {
        "version": tauri_version,
        "bundle": {
            "active": True,
            "targets": bundle_targets,
        },
    }
    thumbprint = env.get("TAURI_WINDOWS_CERTIFICATE_THUMBPRINT", "").strip()
    if platform_name == "windows":
        windows_cfg = config["bundle"].setdefault("windows", {})
        # Per-user NSIS install keeps the install directory writable so the
        # in-app self-update (portable exe replacement) works without UAC.
        windows_cfg.setdefault("nsis", {})["installMode"] = "currentUser"
        if thumbprint:
            windows_cfg.update(
                {
                    "certificateThumbprint": thumbprint,
                    "digestAlgorithm": env.get(
                        "TAURI_WINDOWS_DIGEST_ALGORITHM", "sha256"
                    ).strip()
                    or "sha256",
                    "timestampUrl": env.get(
                        "TAURI_WINDOWS_TIMESTAMP_URL", "http://timestamp.digicert.com"
                    ).strip(),
                }
            )
    return config


def bundle_search_roots(explicit):
    if explicit:
        root = Path(explicit)
        if not root.is_absolute():
            root = ROOT / root
        return [root]
    roots = []
    env_target = os.environ.get("CARGO_TARGET_DIR", "").strip()
    if env_target:
        base = Path(env_target)
        if not base.is_absolute():
            base = ROOT / base
        roots.append(base)
    roots.append(DESKTOP_DIR / "target")
    return roots


def locate_bundle_root(bundle_dir, target, platform_name):
    if bundle_dir:
        root = Path(bundle_dir)
        if not root.is_absolute():
            root = ROOT / root
        if not root.is_dir():
            fail(PREFIX, "--bundle-dir 不存在: %s" % root)
        return root
    candidates = []
    for base in bundle_search_roots(""):
        candidates.append(base / target / "release" / "bundle")
        candidates.append(base / "release" / "bundle")
    for candidate in candidates:
        if platform_name == "windows":
            if (candidate / "nsis").is_dir() or (candidate / "msi").is_dir():
                return candidate
        else:
            if (candidate / "dmg").is_dir():
                return candidate
    fail(
        PREFIX,
        "未找到 Tauri bundler 产物目录；已检查: %s"
        % ", ".join(str(p) for p in candidates),
    )


def latest_file(directory, pattern):
    if not directory.is_dir():
        return None
    files = [p for p in directory.glob(pattern) if p.is_file() and p.stat().st_size > 0]
    if not files:
        return None
    files.sort(key=lambda p: (p.stat().st_mtime, p.name), reverse=True)
    return files[0]


def package_bundles(bundle_root, out_dir, platform_name, arch, build_version):
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    artifacts = []
    if platform_name == "windows":
        setup = latest_file(bundle_root / "nsis", "*.exe")
        msi = latest_file(bundle_root / "msi", "*.msi")
        if setup is None:
            fail(PREFIX, "Tauri NSIS 安装包缺失: %s/nsis/*.exe" % bundle_root)
        if msi is None:
            fail(PREFIX, "Tauri MSI 安装包缺失: %s/msi/*.msi" % bundle_root)
        out_setup = out_dir / ("eui-desktop-%s-x64-setup.exe" % build_version)
        out_msi = out_dir / ("eui-desktop-%s-x64.msi" % build_version)
        shutil.copy2(str(setup), str(out_setup))
        shutil.copy2(str(msi), str(out_msi))
        artifacts.extend([out_setup, out_msi])
        out(PREFIX, "已生成: %s (%d B)" % (out_setup, out_setup.stat().st_size))
        out(PREFIX, "已生成: %s (%d B)" % (out_msi, out_msi.stat().st_size))
    else:
        dmg = latest_file(bundle_root / "dmg", "*.dmg")
        if dmg is None:
            fail(PREFIX, "Tauri DMG 安装包缺失: %s/dmg/*.dmg" % bundle_root)
        out_dmg = out_dir / ("eui-desktop-%s-%s.dmg" % (build_version, arch))
        shutil.copy2(str(dmg), str(out_dmg))
        artifacts.append(out_dmg)
        out(PREFIX, "已生成: %s (%d B)" % (out_dmg, out_dmg.stat().st_size))
    return artifacts


def find_desktop_exe(bundle_root):
    """Locate the built Tauri desktop executable next to the bundle directory."""
    roots = [bundle_root.parent, bundle_root.parent.parent]
    for root in roots:
        for name in ("eui-desktop.exe", "EasyTier-EUI.exe"):
            candidate = root / name
            if candidate.is_file() and candidate.stat().st_size > 0:
                return candidate
    return None


def write_portable_zip(out_dir, build_version, et_version, desktop_exe):
    """Create the green/portable Windows desktop zip expected by download/self-update.

    Layout matches the historical `EasyTier-EUI/` root so profile merging and
    self-update extraction stay compatible.
    """
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    zip_path = out_dir / ("EasyTier-EUI-windows-x86_64-%s.zip" % build_version)
    if zip_path.exists():
        zip_path.unlink()
    exe_name = desktop_exe.name
    readme = (
        "EasyTier-EUI Windows x64 (portable desktop)\n"
        "单可执行文件已内嵌前端与后端；双击 %s 启动。\n"
        "数据目录默认为可执行文件所在目录（可用 EUI_HOME / EUI_BASE_DIR 覆盖）\n"
        "EasyTier core 置于同目录 core\\ 下\n"
        "应用版本: %s\n"
        "EasyTier 版本: %s\n" % (exe_name, build_version, et_version)
    )
    build_info = (
        "version=%s\n"
        "et_version=%s\n"
        "platform=windows-x64\n"
        "variant=portable-desktop\n"
        "desktop=%s\n"
        "single_executable=true\n"
        "signing=unsigned-preview\n" % (build_version, et_version, exe_name)
    )
    with zipfile.ZipFile(str(zip_path), "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        zf.write(str(desktop_exe), "EasyTier-EUI/" + exe_name)
        zf.writestr(
            "EasyTier-EUI/README.txt",
            readme.replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-8"),
        )
        zf.writestr(
            "EasyTier-EUI/BUILD_INFO.txt",
            build_info.replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-8"),
        )
    out(PREFIX, "已生成: %s (%d B)" % (zip_path, zip_path.stat().st_size))
    return zip_path


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(description="EasyTier-EUI Tauri 桌面壳统一打包")
    parser.add_argument("--version", dest="build_version", default=None, help="应用版本号")
    parser.add_argument("--et-version", default=None, help="EasyTier 内核版本")
    parser.add_argument(
        "--target",
        default="",
        help="桌面壳 Rust target（默认当前 host；支持 x86_64-pc-windows-msvc / "
        "x86_64-apple-darwin / aarch64-apple-darwin）",
    )
    parser.add_argument("--features", default=DESKTOP_FEATURES,
                        help="eui cargo features（桌面壳固定 serve,core-host,embed-frontend）")
    parser.add_argument("--bundle-dir", default="",
                        help="已有 Tauri bundle 根目录（跳过构建时可直接指定）")
    parser.add_argument("--tauri-bin", default="",
                        help="Tauri CLI 可执行文件（默认 PATH 中 tauri / cargo tauri / npx）")
    parser.add_argument("--skip-build", action="store_true", help="跳过 tauri build，仅整理已有产物")
    parser.add_argument("--frontend-dist", default=str(ROOT / "frontend" / "dist"))
    parser.add_argument("--build-frontend", action="store_true", help="强制重新构建前端")
    parser.add_argument("--skip-frontend", action="store_true",
                        help="跳过前端构建（仅 --skip-build 时有效）")
    parser.add_argument("--out-dir", default=str(ROOT / "artifacts" / "desktop"))
    args = parser.parse_args()

    build_version = resolve_build_version(args.build_version, prefix=PREFIX)
    et_version = resolve_et_version(args.et_version)
    target, platform_name, arch = resolve_target(args.target)
    tauri_version = normalize_semver(build_version)
    if platform_name == "windows":
        tauri_version = normalize_windows_msi_semver(tauri_version)

    env = sanitize_signing_env(os.environ.copy())
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version

    out(PREFIX, "版本: version=%s et_version=%s target=%s tauri_semver=%s" % (
        build_version, et_version, target, tauri_version
    ))
    frontend = ensure_frontend(
        PREFIX, args.frontend_dist, args.build_frontend, args.skip_frontend, env
    )
    will_build = not args.skip_build
    apply_frontend_embed_env(PREFIX, env, frontend, args.features, will_build)

    out_dir = Path(args.out_dir)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)

    if not will_build:
        bundle_root = locate_bundle_root(args.bundle_dir, target, platform_name)
        out(PREFIX, "跳过 Tauri 构建，整理已有 bundle: %s" % bundle_root)
    else:
        if args.bundle_dir:
            out(PREFIX, "提示: 构建模式下 --bundle-dir 仅用于限定查找根目录")
        config = build_config_override(platform_name, tauri_version, env)
        tauri_cmd = resolve_tauri_command(args.tauri_bin)
        with tempfile.TemporaryDirectory(prefix="eui-desktop-config-") as tmp:
            config_path = Path(tmp) / "tauri.override.json"
            config_path.write_text(
                json.dumps(config, ensure_ascii=False, indent=2) + "\n",
                encoding="utf-8",
            )
            cmd = tauri_cmd + [
                "build",
                "--config",
                str(config_path),
                "--target",
                target,
            ]
            run_cmd(PREFIX, cmd, DESKTOP_DIR, env)
        bundle_root = locate_bundle_root("", target, platform_name)
        if args.bundle_dir:
            explicit_root = Path(args.bundle_dir)
            if not explicit_root.is_absolute():
                explicit_root = ROOT / explicit_root
            if explicit_root.is_dir():
                bundle_root = explicit_root

    artifacts = package_bundles(
        bundle_root, out_dir, platform_name, arch, build_version
    )
    if platform_name == "windows":
        portable_exe = find_desktop_exe(bundle_root)
        if portable_exe is None:
            if will_build:
                fail(
                    PREFIX,
                    "未找到桌面可执行文件（eui-desktop.exe / EasyTier-EUI.exe），"
                    "无法生成绿化版 zip: %s" % bundle_root.parent,
                )
            out(PREFIX, "提示: 未找到桌面可执行文件，跳过绿化版 zip")
        else:
            artifacts.append(
                write_portable_zip(out_dir, build_version, et_version, portable_exe)
            )

    if platform_name == "windows" and env.get("TAURI_WINDOWS_CERTIFICATE_THUMBPRINT", "").strip():
        signing = "certificate-thumbprint"
    elif platform_name == "macos" and (
        env.get("APPLE_SIGNING_IDENTITY", "").strip()
        or env.get("APPLE_CERTIFICATE", "").strip()
    ):
        signing = "apple-signing-configured"
    else:
        signing = "unsigned-preview"

    write_build_info(
        out_dir / "BUILD_INFO.txt",
        {
            "version": build_version,
            "et_version": et_version,
            "platform": "%s-%s" % (platform_name, arch),
            "arch": arch,
            "target": target,
            "tauri_version": tauri_version,
            "features": args.features,
            "frontend_embed": "true",
            "signing": signing,
            "artifacts": ",".join(p.name for p in artifacts),
        },
    )
    write_artifact_manifest(PREFIX, out_dir)
    out(PREFIX, "打包完成: version=%s et_version=%s out=%s" % (
        build_version, et_version, out_dir
    ))


if __name__ == "__main__":
    main()
