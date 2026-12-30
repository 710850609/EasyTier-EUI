#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI Tauri 2 桌面壳统一打包脚本（Windows 10/11 + macOS）。

每平台只输出一个桌面产物：
- Windows x64：`EasyTier-EUI-windows-x86_64-<version>.zip`（`EasyTier-EUI/eui-desktop.exe`）
- macOS arm64/x64：`EasyTier-EUI-macos-<arm64|x64>-<version>.zip`（顶层 `EasyTier-EUI.app`，
  使用 `ditto -c -k --keepParent --sequesterRsrc` 保留可执行位、符号链接与签名）
- `<out-dir>/BUILD_INFO.txt` / `checksums.txt` / `artifact-sizes.json`

桌面壳链接共享 `eui` crate，构建时注入 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1`，
将前端内嵌进单可执行文件；版本号从统一配置解析并转换为合法 semver 传给 Tauri bundler。
无签名证书/公证凭据时输出 unsigned 预览包（BUILD_INFO 标注 signing=unsigned-preview；
macOS 预览包会执行 ad-hoc codesign 以保证整包自更新的 codesign 校验可执行）。

用法：
  python3 tools/package/package-desktop.py --target x86_64-pc-windows-msvc
  python3 tools/package/package-desktop.py --target aarch64-apple-darwin \
      --version 3.0.020701-123456 --et-version 2.7.1
"""

import argparse
import json
import os
import platform
import plistlib
import shutil
import stat
import subprocess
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
DESKTOP_FEATURES = "serve,core-host,embed-frontend,desktop"


def normalize_semver(raw, prefix=PREFIX):
    """把统一版本号（如 3.0.020701-123456）转成 Tauri 可接受的 semver。

    SemVer 数值标识符不允许前导零：3.0.020701 -> 3.0.20701。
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
        "aarch64-apple-darwin": ("macos", "arm64"),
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
    if platform_name == "windows":
        # Only the portable desktop zip is published; no NSIS/MSI bundles.
        return {
            "version": tauri_version,
            "bundle": {
                "active": False,
                "targets": [],
            },
        }
    return {
        "version": tauri_version,
        "bundle": {
            "active": True,
            "targets": ["app"],
        },
    }


def find_signtool(env):
    explicit = env.get("EUI_SIGNTOOL", "").strip()
    if explicit:
        path = Path(explicit)
        if path.is_file():
            return path
        found = shutil.which(explicit)
        if found:
            return Path(found)
        fail(PREFIX, "EUI_SIGNTOOL 不存在: %s" % explicit)
    found = shutil.which("signtool")
    if found:
        return Path(found)
    roots = []
    for key in ("ProgramFiles(x86)", "ProgramFiles"):
        value = env.get(key, "").strip()
        if value:
            roots.append(Path(value) / "Windows Kits" / "10" / "bin")
    candidates = []
    for root in roots:
        if root.is_dir():
            for version_dir in root.iterdir():
                for arch_dir in ("x64", "x86"):
                    candidate = version_dir / arch_dir / "signtool.exe"
                    if candidate.is_file():
                        candidates.append(candidate)
    if candidates:
        candidates.sort(key=lambda p: (str(p.parent.parent.name), str(p)), reverse=True)
        return candidates[0]
    fail(
        PREFIX,
        "已配置 TAURI_WINDOWS_CERTIFICATE_THUMBPRINT，但未找到 signtool.exe；"
        "请安装 Windows SDK 或通过 EUI_SIGNTOOL 指定",
    )


def sign_windows_exe(prefix, exe, env):
    """Optionally Authenticode-sign the portable desktop exe with signtool."""
    thumbprint = env.get("TAURI_WINDOWS_CERTIFICATE_THUMBPRINT", "").strip()
    if not thumbprint:
        return "unsigned-preview"
    digest = env.get("TAURI_WINDOWS_DIGEST_ALGORITHM", "sha256").strip() or "sha256"
    timestamp = env.get(
        "TAURI_WINDOWS_TIMESTAMP_URL", "http://timestamp.digicert.com"
    ).strip()
    signtool = find_signtool(env)
    cmd = [str(signtool), "sign", "/sha1", thumbprint, "/fd", digest]
    if timestamp:
        cmd.extend(["/tr", timestamp, "/td", digest])
    cmd.append(str(exe))
    out(prefix, "使用证书签名 Windows 桌面 exe: %s" % exe)
    run_cmd(prefix, cmd, ROOT, env)
    return "certificate-thumbprint"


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


def locate_macos_bundle_root(bundle_dir, target):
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
        if (candidate / "macos").is_dir():
            return candidate
    fail(
        PREFIX,
        "未找到 Tauri macOS app bundle 目录；已检查: %s"
        % ", ".join(str(p) for p in candidates),
    )


def find_macos_app(bundle_root, explicit=None):
    if explicit:
        root = Path(explicit)
        if not root.is_absolute():
            root = ROOT / root
        if root.is_dir() and root.suffix == ".app":
            return root
    search = [Path(bundle_root)]
    if explicit:
        root = Path(explicit)
        if not root.is_absolute():
            root = ROOT / root
        search.extend([root, root / "macos", root / "bundle" / "macos", root / "bundle"])
    search.extend([Path(bundle_root) / "macos", Path(bundle_root) / "bundle" / "macos"])
    seen = set()
    for root in search:
        key = str(root)
        if key in seen:
            continue
        seen.add(key)
        preferred = root / "EasyTier-EUI.app"
        if preferred.is_dir():
            return preferred
        if root.is_dir():
            apps = sorted(p for p in root.glob("*.app") if p.is_dir())
            if apps:
                return apps[0]
    fail(PREFIX, "未找到 EasyTier-EUI.app: %s" % bundle_root)


def find_desktop_exe(explicit, target):
    if explicit:
        p = Path(explicit)
        if not p.is_absolute():
            p = ROOT / p
        if p.is_file() and p.stat().st_size > 0:
            return p
    roots = []
    if explicit:
        p = Path(explicit)
        if not p.is_absolute():
            p = ROOT / p
        if p.is_dir():
            roots.extend([p, p.parent, p.parent.parent])
    for base in bundle_search_roots(""):
        roots.extend([base / target / "release", base / "release"])
    seen = set()
    for root in roots:
        root = Path(root)
        key = str(root)
        if key in seen:
            continue
        seen.add(key)
        for name in ("eui-desktop.exe", "EasyTier-EUI.exe"):
            candidate = root / name
            if candidate.is_file() and candidate.stat().st_size > 0:
                return candidate
    return None


def _macos_bundle_executable(app_dir):
    info_path = app_dir / "Contents" / "Info.plist"
    if not info_path.is_file():
        fail(PREFIX, "macOS .app 缺少 Contents/Info.plist: %s" % app_dir)
    try:
        with info_path.open("rb") as fh:
            info = plistlib.load(fh)
    except Exception as exc:
        fail(PREFIX, "无法解析 macOS Info.plist: %s" % exc)
    exe_name = str(info.get("CFBundleExecutable", "")).strip()
    macos_dir = app_dir / "Contents" / "MacOS"
    if exe_name:
        exe = macos_dir / exe_name
        if not exe.is_file():
            fail(PREFIX, "macOS .app 缺少可执行文件: %s" % exe)
        return exe
    executables = (
        [
            p
            for p in sorted(macos_dir.iterdir())
            if p.is_file() and (p.stat().st_mode & 0o111)
        ]
        if macos_dir.is_dir()
        else []
    )
    if not executables:
        fail(PREFIX, "macOS .app 缺少可执行文件: %s" % macos_dir)
    return executables[0]


def check_macos_codesign(app_dir, env):
    proc = subprocess.run(
        ["codesign", "--verify", "--deep", "--strict", str(app_dir)],
        env=env,
        capture_output=True,
        text=True,
    )
    detail = (proc.stderr or proc.stdout or "").strip()
    return proc.returncode == 0, detail


def verify_macos_app(app_dir, env, allow_adhoc_sign=False):
    app_dir = Path(app_dir)
    if not app_dir.is_dir() or app_dir.name != "EasyTier-EUI.app":
        fail(PREFIX, "macOS 产物必须包含顶层 EasyTier-EUI.app: %s" % app_dir)
    exe = _macos_bundle_executable(app_dir)
    mode = exe.stat().st_mode
    if not (mode & stat.S_IXUSR):
        fail(PREFIX, "macOS .app 可执行位缺失: %s (mode=%o)" % (exe, mode & 0o777))
    ok, detail = check_macos_codesign(app_dir, env)
    if not ok and allow_adhoc_sign:
        out(PREFIX, "未配置 Apple 签名身份，执行 ad-hoc 签名以保证自更新校验: %s" % app_dir)
        run_cmd(
            PREFIX,
            ["codesign", "--force", "--deep", "--sign", "-", str(app_dir)],
            ROOT,
            env,
        )
        ok, detail = check_macos_codesign(app_dir, env)
    if not ok:
        fail(PREFIX, "macOS .app codesign 校验失败: %s (%s)" % (app_dir, detail))
    out(PREFIX, "macOS codesign 校验通过: %s" % app_dir)
    return True


def write_macos_zip(out_dir, arch, build_version, app_dir, env, allow_adhoc_sign):
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    app_dir = Path(app_dir)
    if app_dir.name != "EasyTier-EUI.app":
        fail(PREFIX, "macOS .app 名称必须为 EasyTier-EUI.app: %s" % app_dir.name)
    verify_macos_app(app_dir, env, allow_adhoc_sign)
    zip_path = out_dir / ("EasyTier-EUI-macos-%s-%s.zip" % (arch, build_version))
    if zip_path.exists():
        zip_path.unlink()
    run_cmd(
        PREFIX,
        [
            "ditto",
            "-c",
            "-k",
            "--keepParent",
            "--sequesterRsrc",
            str(app_dir),
            str(zip_path),
        ],
        ROOT,
        env,
    )
    with tempfile.TemporaryDirectory(prefix="eui-macos-verify-") as tmp:
        run_cmd(PREFIX, ["ditto", "-x", "-k", str(zip_path), tmp], ROOT, env)
        extracted = Path(tmp) / "EasyTier-EUI.app"
        if not extracted.is_dir():
            fail(PREFIX, "macOS zip 回环解压未找到 EasyTier-EUI.app: %s" % zip_path)
        verify_macos_app(extracted, env, False)
    out(PREFIX, "已生成: %s (%d B)" % (zip_path, zip_path.stat().st_size))
    return zip_path


def write_portable_zip(out_dir, build_version, et_version, desktop_exe, signing):
    """Create the Windows desktop portable zip expected by download/self-update.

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
        "platform=windows-x86_64\n"
        "variant=portable-desktop\n"
        "product_variant=desktop\n"
        "desktop=%s\n"
        "single_executable=true\n"
        "signing=%s\n" % (build_version, et_version, exe_name, signing)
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
    parser.add_argument("--version", dest="build_version", default=None,
                        help="已解析完整版本号覆盖（留空由 EUI_APP_VERSION/EUI_ET_VERSION/EUI_PRERELEASE 自动生成）")
    parser.add_argument("--et-version", default=None, help="EasyTier 内核版本")
    parser.add_argument(
        "--target",
        default="",
        help="桌面壳 Rust target（默认当前 host；支持 x86_64-pc-windows-msvc / "
        "x86_64-apple-darwin / aarch64-apple-darwin）",
    )
    parser.add_argument("--features", default=DESKTOP_FEATURES,
                        help="eui cargo features（桌面壳固定 serve,core-host,embed-frontend,desktop）")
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

    et_version = resolve_et_version(args.et_version)
    build_version = resolve_build_version(
        args.build_version, prefix=PREFIX, et_version=et_version
    )
    target, platform_name, arch = resolve_target(args.target)
    tauri_version = normalize_semver(build_version)

    env = sanitize_signing_env(os.environ.copy())
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version

    if platform_name == "macos":
        if env.get("APPLE_SIGNING_IDENTITY", "").strip() or env.get(
            "APPLE_CERTIFICATE", ""
        ).strip():
            signing = "apple-signing-configured"
        else:
            signing = "unsigned-preview"
    else:
        signing = (
            "certificate-thumbprint"
            if env.get("TAURI_WINDOWS_CERTIFICATE_THUMBPRINT", "").strip()
            else "unsigned-preview"
        )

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

    bundle_root = ""
    if not will_build:
        if platform_name == "windows":
            out(PREFIX, "跳过 Tauri 构建，从已有产物整理 Windows 桌面 exe（bundle=%s target=%s）" % (
                args.bundle_dir or "<auto>", target
            ))
        else:
            bundle_root = locate_macos_bundle_root(args.bundle_dir, target)
            out(PREFIX, "跳过 Tauri 构建，整理已有 macOS app bundle: %s" % bundle_root)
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
        if platform_name == "macos":
            bundle_root = locate_macos_bundle_root(args.bundle_dir, target)
        if args.bundle_dir:
            explicit_root = Path(args.bundle_dir)
            if not explicit_root.is_absolute():
                explicit_root = ROOT / explicit_root
            if not explicit_root.is_dir():
                fail(PREFIX, "构建后 --bundle-dir 不存在: %s" % explicit_root)
            if platform_name == "macos":
                bundle_root = explicit_root

    if platform_name == "windows":
        desktop_exe = find_desktop_exe(args.bundle_dir, target)
        if desktop_exe is None:
            fail(
                PREFIX,
                "未找到桌面可执行文件（eui-desktop.exe / EasyTier-EUI.exe）：target=%s bundle=%s"
                % (target, args.bundle_dir or "<auto>"),
            )
        out(PREFIX, "桌面可执行文件: %s (%d B)" % (desktop_exe, desktop_exe.stat().st_size))
        with tempfile.TemporaryDirectory(prefix="eui-win-sign-") as sign_tmp:
            packed_exe = desktop_exe
            if signing == "certificate-thumbprint":
                packed_exe = Path(sign_tmp) / desktop_exe.name
                shutil.copy2(str(desktop_exe), str(packed_exe))
                signing = sign_windows_exe(PREFIX, packed_exe, env)
            artifacts = [
                write_portable_zip(out_dir, build_version, et_version, packed_exe, signing)
            ]
    else:
        app_dir = find_macos_app(bundle_root, args.bundle_dir)
        out(PREFIX, "macOS app bundle: %s" % app_dir)
        artifacts = [
            write_macos_zip(
                out_dir,
                arch,
                build_version,
                app_dir,
                env,
                signing == "unsigned-preview",
            )
        ]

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
            "product_variant": "desktop",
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
