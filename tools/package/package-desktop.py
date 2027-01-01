#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI Tauri 2 桌面壳统一打包脚本（Windows 10/11 + macOS + Linux）。

每平台只输出一个桌面产物：
- Windows x64：`EasyTier-EUI-windows-x86_64-<version>.zip`（`EasyTier-EUI/eui-desktop.exe`
  + `EasyTier-EUI/core/` 内置 `easytier-core.exe` / `easytier-cli.exe` 及运行依赖）
- macOS arm64/x64：`EasyTier-EUI-macos-<arm64|x64>-<version>.zip`（顶层 `EasyTier-EUI.app`，
  内置 core 资源位于 `Contents/Resources/core/`；使用 `ditto -c -k --keepParent --sequesterRsrc`
  保留可执行位、符号链接与签名）
- Linux x86_64/aarch64/riscv64：`EasyTier-EUI-linux-<arch>-<version>.tar.gz`（顶层 `EasyTier-EUI/`，含
  `eui-desktop` + `eui-boot-agent` + `core/`；glibc 桌面绿色版，目标系统需已有 GTK3 / WebKitGTK 4.1 / libsoup3；
  riscv64 通过固定 Ubuntu 22.04 riscv64 系统根交叉编译）
- 所有桌面产物均包含系统级开机任务代理 `eui-boot-agent`（Windows zip 为
  `EasyTier-EUI/eui-boot-agent.exe`，Linux tar.gz 为 `EasyTier-EUI/eui-boot-agent`，
  macOS app 为 `EasyTier-EUI.app/Contents/MacOS/eui-boot-agent`）；绿色版目录移动后需重新开启开机自启
- `<out-dir>/BUILD_INFO.txt` / `checksums.txt` / `artifact-sizes.json`

桌面壳链接共享 `eui` crate，构建时注入 `EUI_FRONTEND_DIST` + `EUI_REQUIRE_FRONTEND_EMBED=1`，
将前端内嵌进单可执行文件；并按 `et_version` 下载对应平台的 EasyTier core/cli 一起打包。
版本号从统一配置解析并转换为合法 semver 传给 Tauri bundler。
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
import tarfile
import tempfile
import zipfile
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    ROOT,
    add_tree_to_tar,
    apply_frontend_embed_env,
    cargo_build,
    copy_et_core_runtime,
    ensure_frontend,
    et_arch_for_arch,
    et_core_runtime_files,
    fail,
    load_version_defaults,
    out,
    prepare_et_core,
    resolve_build_version,
    resolve_et_version,
    run_cmd,
    write_artifact_manifest,
    write_build_info,
    write_text_lf,
)

PREFIX = "package-desktop"
DESKTOP_DIR = ROOT / "rust" / "apps" / "eui-desktop" / "src-tauri"
DESKTOP_FEATURES = "serve,core-host,embed-frontend,desktop"

# Linux 桌面（Tauri 2）固定兼容基线：Ubuntu 22.04 / glibc 2.35。
# 该基线是项目支持范围的最低值，不是可调构建参数；不得通过环境变量/CLI 放宽。
LINUX_DESKTOP_BUILD_IMAGE = "ubuntu:22.04"
LINUX_DESKTOP_GLIBC_BASELINE = "2.35"
TAURI_CONFIG_PATH = DESKTOP_DIR / "tauri.conf.json"


def macos_minimum_system_version():
    """Read the fixed macOS deployment baseline from tauri.conf.json."""
    try:
        with TAURI_CONFIG_PATH.open("r", encoding="utf-8") as fh:
            config = json.load(fh)
    except Exception as exc:
        fail(PREFIX, "无法读取 %s: %s" % (TAURI_CONFIG_PATH, exc))
    value = str(
        config.get("bundle", {}).get("macOS", {}).get("minimumSystemVersion", "")
    ).strip()
    if not value:
        fail(PREFIX, "tauri.conf.json 缺少 bundle.macOS.minimumSystemVersion")
    return value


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
        elif sys.platform.startswith("linux"):
            if machine in ("x86_64", "amd64"):
                value = "x86_64-unknown-linux-gnu"
            elif machine in ("aarch64", "arm64"):
                value = "aarch64-unknown-linux-gnu"
            elif machine in ("riscv64", "riscv64gc"):
                value = "riscv64gc-unknown-linux-gnu"
            else:
                fail(
                    PREFIX,
                    "当前 Linux 主机架构 %s 暂不支持桌面壳；支持 Linux x86_64/aarch64/riscv64"
                    % machine,
                )
        else:
            fail(
                PREFIX,
                "当前系统 %s 不提供 Tauri 桌面壳；仅支持 Windows 10/11 x64、"
                "macOS x64/aarch64 与 Linux x86_64/aarch64/riscv64" % sys.platform,
            )
    mapping = {
        "x86_64-pc-windows-msvc": ("windows", "x64"),
        "x86_64-apple-darwin": ("macos", "x64"),
        "aarch64-apple-darwin": ("macos", "arm64"),
        "x86_64-unknown-linux-gnu": ("linux", "x86_64"),
        "aarch64-unknown-linux-gnu": ("linux", "aarch64"),
        "riscv64gc-unknown-linux-gnu": ("linux", "riscv64"),
    }
    if value not in mapping:
        fail(
            PREFIX,
            "不支持的桌面壳 target: %s（支持 x86_64-pc-windows-msvc / "
            "x86_64-apple-darwin / aarch64-apple-darwin / x86_64-unknown-linux-gnu / "
            "aarch64-unknown-linux-gnu / riscv64gc-unknown-linux-gnu）" % value,
        )
    platform_name, arch = mapping[value]
    if platform_name == "windows" and not sys.platform.startswith("win"):
        fail(PREFIX, "Windows 桌面壳需在 Windows 主机构建: %s" % value)
    if platform_name == "macos" and sys.platform != "darwin":
        fail(PREFIX, "macOS 桌面壳需在 macOS 主机构建: %s" % value)
    if platform_name == "linux" and not sys.platform.startswith("linux"):
        fail(PREFIX, "Linux 桌面壳需在 Linux 主机构建: %s" % value)
    return value, platform_name, arch


def read_linux_glibc_version():
    try:
        proc = subprocess.run(
            ["getconf", "GNU_LIBC_VERSION"],
            capture_output=True,
            text=True,
        )
    except OSError as exc:
        fail(PREFIX, "无法读取构建环境 glibc 版本: %s" % exc)
    text = (proc.stdout or "").strip()
    if proc.returncode != 0 or not text:
        fail(PREFIX, "无法读取构建环境 glibc 版本（getconf GNU_LIBC_VERSION 失败）")
    return text.split()[-1]


def verify_linux_desktop_build_env():
    """Linux 桌面必须在固定 Ubuntu 22.04（glibc 2.35）镜像内构建。"""
    version = read_linux_glibc_version()
    if version != LINUX_DESKTOP_GLIBC_BASELINE:
        fail(
            PREFIX,
            "Linux 桌面构建环境 glibc=%s，项目固定基线为 %s（%s）；"
            "请在固定镜像中构建: bash tools/ci/run-linux-desktop-2204.sh ..."
            % (version, LINUX_DESKTOP_GLIBC_BASELINE, LINUX_DESKTOP_BUILD_IMAGE),
        )
    out(
        PREFIX,
        "Linux 桌面构建环境校验通过: image=%s glibc=%s"
        % (LINUX_DESKTOP_BUILD_IMAGE, version),
    )


def verify_linux_desktop_binary(desktop_exe, env):
    """强制校验桌面二进制的最高 GLIBC_* 符号版本不超过项目固定基线。"""
    checker = ROOT / "tools" / "ci" / "check_linux_binary.py"
    if not checker.is_file():
        fail(PREFIX, "缺少 Linux 二进制校验脚本: %s" % checker)
    out(PREFIX, "校验 Linux 桌面二进制 glibc 基线 <= %s: %s" % (
        LINUX_DESKTOP_GLIBC_BASELINE, desktop_exe
    ))
    run_cmd(
        PREFIX,
        [sys.executable, str(checker), str(desktop_exe), "--libc", "glibc"],
        ROOT,
        env,
    )


def resolve_tauri_command(explicit):
    if explicit:
        return [explicit]
    env_bin = os.environ.get("EUI_TAURI_BIN", "").strip()
    if env_bin:
        return [env_bin]
    names = (
        ("tauri.cmd", "tauri.exe", "tauri.bat", "tauri")
        if os.name == "nt"
        else ("tauri",)
    )
    # Prefer a project-local devDependency CLI (frontend/node_modules/.bin/tauri)
    # so the CLI version stays locked with the project.
    for bin_dir in (
        ROOT / "frontend" / "node_modules" / ".bin",
        ROOT / "node_modules" / ".bin",
    ):
        for name in names:
            candidate = bin_dir / name
            if candidate.is_file() and (
                os.name == "nt" or os.access(str(candidate), os.X_OK)
            ):
                return [str(candidate)]
    for name in names:
        found = shutil.which(name)
        if found:
            return [found]
    cargo_tauri = shutil.which("cargo-tauri")
    cargo = shutil.which("cargo")
    if cargo_tauri and cargo:
        return [cargo, "tauri"]
    npx_names = (
        ("npx.cmd", "npx.exe", "npx.bat", "npx")
        if os.name == "nt"
        else ("npx",)
    )
    for name in npx_names:
        npx = shutil.which(name)
        if npx:
            return [npx, "--yes", "@tauri-apps/cli@^2"]
    fail(
        PREFIX,
        "未找到 Tauri CLI；请先安装本地依赖（cd frontend && npm install -D @tauri-apps/cli@^2）、"
        "全局依赖（npm install -g @tauri-apps/cli@^2）、cargo install tauri-cli --locked，"
        "或通过 --tauri-bin 指定",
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


def build_config_override(platform_name, tauri_version, env, et_core_dir=None):
    if platform_name in ("windows", "linux"):
        # Only the portable desktop archive is published; no NSIS/MSI or
        # deb/rpm/AppImage bundles.
        return {
            "version": tauri_version,
            "bundle": {
                "active": False,
                "targets": [],
            },
        }
    bundle = {
        "active": True,
        "targets": ["app"],
    }
    if platform_name == "macos":
        bundle["macOS"] = {
            "minimumSystemVersion": macos_minimum_system_version(),
        }
    if platform_name == "macos" and et_core_dir:
        # Tauri copies resources before signing, so bundled core is covered by
        # both ad-hoc preview signing and real Apple Developer signing.
        bundle["resources"] = {str(Path(et_core_dir).resolve()): "core"}
    return {
        "version": tauri_version,
        "bundle": bundle,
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


def find_desktop_exe(explicit, target, platform_name="windows"):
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
    names = (
        ("eui-desktop", "EasyTier-EUI")
        if platform_name == "linux"
        else ("eui-desktop.exe", "EasyTier-EUI.exe")
    )
    seen = set()
    for root in roots:
        root = Path(root)
        key = str(root)
        if key in seen:
            continue
        seen.add(key)
        for name in names:
            candidate = root / name
            if candidate.is_file() and candidate.stat().st_size > 0:
                return candidate
    return None


def find_boot_agent(explicit, target, platform_name="windows"):
    if explicit:
        p = Path(explicit)
        if not p.is_absolute():
            p = ROOT / p
        if p.is_file() and p.stat().st_size > 0:
            return p
    name = "eui-boot-agent.exe" if platform_name == "windows" else "eui-boot-agent"
    roots = []
    if explicit:
        p = Path(explicit)
        if not p.is_absolute():
            p = ROOT / p
        if p.is_dir():
            roots.extend([p, p.parent, p.parent.parent])
    for base in bundle_search_roots(""):
        roots.extend([base / target / "release", base / "release"])
    # eui-boot-agent 属于主 Rust workspace（rust/target），与独立 Tauri workspace
    # 的 src-tauri/target 不同；--skip-build 两种位置都要查找。
    workspace_target = ROOT / "rust" / "target"
    roots.extend([workspace_target / target / "release", workspace_target / "release"])
    seen = set()
    for root in roots:
        root = Path(root)
        key = str(root)
        if key in seen:
            continue
        seen.add(key)
        candidate = root / name
        if candidate.is_file() and candidate.stat().st_size > 0:
            return candidate
    return None


def resolve_boot_agent(explicit, target, platform_name, will_build, env):
    if explicit:
        agent = find_boot_agent(explicit, target, platform_name)
        if agent is None:
            fail(PREFIX, "未找到 eui-boot-agent: %s" % explicit)
        return agent
    if will_build:
        agent = cargo_build(
            PREFIX,
            "eui-boot-agent",
            "",
            target=target,
            profile="release",
            env=env,
            bin_name="eui-boot-agent",
        )
        if not agent.is_file() or agent.stat().st_size <= 0:
            fail(PREFIX, "eui-boot-agent 构建产物不存在: %s" % agent)
        out(PREFIX, "开机任务代理: %s (%d B)" % (agent, agent.stat().st_size))
        return agent
    agent = find_boot_agent("", target, platform_name)
    if agent is None:
        fail(
            PREFIX,
            "未找到 eui-boot-agent（--skip-build 需先构建或通过 --agent-bin 指定）：target=%s"
            % target,
        )
    out(PREFIX, "开机任务代理: %s (%d B)" % (agent, agent.stat().st_size))
    return agent


def install_macos_boot_agent(app_dir, boot_agent_exe, env, signing):
    app_dir = Path(app_dir)
    macos_dir = app_dir / "Contents" / "MacOS"
    if not macos_dir.is_dir():
        fail(PREFIX, "macOS .app 缺少 Contents/MacOS: %s" % app_dir)
    dest = macos_dir / "eui-boot-agent"
    shutil.copy2(str(boot_agent_exe), str(dest))
    os.chmod(str(dest), 0o755)
    if not dest.is_file() or dest.stat().st_size <= 0:
        fail(PREFIX, "写入 macOS eui-boot-agent 失败: %s" % dest)
    if signing == "apple-signing-configured":
        identity = env.get("APPLE_SIGNING_IDENTITY", "").strip()
        if not identity:
            fail(
                PREFIX,
                "向 macOS .app 注入 eui-boot-agent 后需重新签名；"
                "请设置 APPLE_SIGNING_IDENTITY 或改用未签名预览构建",
            )
        out(PREFIX, "重新签名包含 eui-boot-agent 的 macOS .app: %s" % app_dir)
        run_cmd(
            PREFIX,
            ["codesign", "--force", "--deep", "--sign", identity, str(app_dir)],
            ROOT,
            env,
        )


def verify_macos_bundled_agent(app_dir):
    agent = Path(app_dir) / "Contents" / "MacOS" / "eui-boot-agent"
    if not agent.is_file() or agent.stat().st_size <= 0:
        fail(PREFIX, "macOS .app 缺少 eui-boot-agent: %s" % agent)
    if not (agent.stat().st_mode & stat.S_IXUSR):
        fail(PREFIX, "macOS .app 中 eui-boot-agent 缺少可执行位: %s" % agent)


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
    info_path = app_dir / "Contents" / "Info.plist"
    try:
        with info_path.open("rb") as fh:
            info = plistlib.load(fh)
    except Exception as exc:
        fail(PREFIX, "无法解析 macOS Info.plist: %s" % exc)
    expected_min = macos_minimum_system_version()
    actual_min = str(info.get("LSMinimumSystemVersion", "")).strip()
    if actual_min != expected_min:
        fail(
            PREFIX,
            "macOS LSMinimumSystemVersion=%s，期望 %s: %s"
            % (actual_min or "<missing>", expected_min, info_path),
        )
    out(PREFIX, "macOS LSMinimumSystemVersion 校验通过: %s" % actual_min)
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


def verify_macos_bundled_core(prefix, app_dir, expected_core_files):
    if not expected_core_files:
        return
    core_dir = Path(app_dir) / "Contents" / "Resources" / "core"
    missing = [name for name in expected_core_files if not (core_dir / name).is_file()]
    if missing:
        fail(prefix, "macOS .app 缺少内置 EasyTier core 文件: %s" % ", ".join(missing))
    for name in expected_core_files:
        if name in ("easytier-core", "easytier-cli"):
            core_file = core_dir / name
            if not (core_file.stat().st_mode & stat.S_IXUSR):
                fail(prefix, "macOS .app 内置 core 文件缺少可执行位: %s" % name)


def write_macos_zip(out_dir, arch, build_version, app_dir, env, allow_adhoc_sign,
                    expected_core_files=()):
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    app_dir = Path(app_dir)
    if app_dir.name != "EasyTier-EUI.app":
        fail(PREFIX, "macOS .app 名称必须为 EasyTier-EUI.app: %s" % app_dir.name)
    verify_macos_app(app_dir, env, allow_adhoc_sign)
    verify_macos_bundled_core(PREFIX, app_dir, expected_core_files)
    verify_macos_bundled_agent(app_dir)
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
    readme = (
        "EasyTier-EUI macOS 安装说明\n"
        "================================\n\n"
        "当前发布包使用 ad-hoc / 未公证签名，首次打开可能被 Gatekeeper 拦截。\n"
        "若提示“无法打开，因为无法验证开发者”或“已损坏”：\n"
        "1. 在 Finder 中右键 EasyTier-EUI.app，选择“打开”，在弹窗中点击“打开”；\n"
        "2. 或打开 系统设置 -> 隐私与安全性，在底部点击“仍要打开”；\n"
        "3. 如仍无法打开，可在终端执行：\n"
        "   xattr -dr com.apple.quarantine /Applications/EasyTier-EUI.app\n\n"
        "系统级开机自启由 Contents/MacOS/eui-boot-agent 提供，开启时需要管理员授权；"
        "移动 EasyTier-EUI.app 位置后需在 STUN 页面重新开启开机自启。\n\n"
        "English\n"
        "-------\n"
        "This preview build is ad-hoc signed and not notarized by Apple.\n"
        "If macOS Gatekeeper blocks the first launch:\n"
        "1. Right-click EasyTier-EUI.app in Finder, choose Open, then confirm Open;\n"
        "2. Or open System Settings -> Privacy & Security and click Open Anyway;\n"
        "3. If it still cannot open, run in Terminal:\n"
        "   xattr -dr com.apple.quarantine /Applications/EasyTier-EUI.app\n\n"
        "System-level boot autostart is provided by Contents/MacOS/eui-boot-agent "
        "and requires administrator authorization. Re-enable boot autostart on the STUN page "
        "after moving EasyTier-EUI.app.\n"
    )
    with zipfile.ZipFile(str(zip_path), "a", compression=zipfile.ZIP_DEFLATED) as zf:
        zf.writestr("README.txt", readme.encode("utf-8"))
    with tempfile.TemporaryDirectory(prefix="eui-macos-verify-") as tmp:
        run_cmd(PREFIX, ["ditto", "-x", "-k", str(zip_path), tmp], ROOT, env)
        extracted = Path(tmp) / "EasyTier-EUI.app"
        if not extracted.is_dir():
            fail(PREFIX, "macOS zip 回环解压未找到 EasyTier-EUI.app: %s" % zip_path)
        readme_path = Path(tmp) / "README.txt"
        if not readme_path.is_file():
            fail(PREFIX, "macOS zip 缺少 README.txt: %s" % zip_path)
        verify_macos_app(extracted, env, False)
        verify_macos_bundled_core(PREFIX, extracted, expected_core_files)
        verify_macos_bundled_agent(extracted)
    out(PREFIX, "已生成: %s (%d B)" % (zip_path, zip_path.stat().st_size))
    return zip_path


def write_portable_zip(out_dir, build_version, et_version, desktop_exe, signing,
                       et_core_dir=None, boot_agent_exe=None):
    """Create the Windows desktop portable zip expected by download/self-update.

    Layout matches the historical `EasyTier-EUI/` root so profile merging and
    self-update extraction stay compatible. Bundled core files live in
    `EasyTier-EUI/core/`, matching the desktop runtime core lookup path.
    """
    if boot_agent_exe is None:
        fail(PREFIX, "Windows 桌面 zip 缺少 eui-boot-agent.exe")
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    zip_path = out_dir / ("EasyTier-EUI-windows-x86_64-%s.zip" % build_version)
    if zip_path.exists():
        zip_path.unlink()
    exe_name = desktop_exe.name
    core_files = []
    if et_core_dir is not None:
        core_files = et_core_runtime_files(PREFIX, et_core_dir)
    core_state = "bundled" if et_core_dir is not None else "external"
    readme = (
        "EasyTier-EUI Windows x64 (portable desktop)\n"
        "单可执行文件已内嵌前端与后端；双击 %s 启动。\n"
        "数据目录默认为可执行文件所在目录（可用 EUI_HOME / EUI_BASE_DIR 覆盖）\n"
        "系统级开机自启由同目录 eui-boot-agent.exe 提供，开启时需管理员授权（UAC）；"
        "移动程序目录后需在 STUN 页面重新开启开机自启。\n"
        "%s\n"
        "应用版本: %s\n"
        "EasyTier 版本: %s\n"
        % (
            exe_name,
            "已内置 EasyTier core/cli 于 core\\ 目录" if core_files
            else "未内置 EasyTier core：请将 easytier-core.exe / easytier-cli.exe 放入 core\\ 目录",
            build_version,
            et_version,
        )
    )
    build_info = (
        "version=%s\n"
        "et_version=%s\n"
        "platform=windows-x86_64\n"
        "variant=portable-desktop\n"
        "product_variant=desktop\n"
        "desktop=%s\n"
        "boot_agent=eui-boot-agent.exe\n"
        "eui_core=%s\n"
        "single_executable=true\n"
        "signing=%s\n" % (build_version, et_version, exe_name, core_state, signing)
    )
    with zipfile.ZipFile(str(zip_path), "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        zf.write(str(desktop_exe), "EasyTier-EUI/" + exe_name)
        zf.write(str(boot_agent_exe), "EasyTier-EUI/eui-boot-agent.exe")
        for src in core_files:
            zf.write(str(src), "EasyTier-EUI/core/" + src.name)
        zf.writestr(
            "EasyTier-EUI/README.txt",
            readme.replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-8"),
        )
        zf.writestr(
            "EasyTier-EUI/BUILD_INFO.txt",
            build_info.replace("\r\n", "\n").replace("\n", "\r\n").encode("utf-8"),
        )
    with zipfile.ZipFile(str(zip_path), "r") as zf:
        names = set(zf.namelist())
        for required in ("EasyTier-EUI/" + exe_name, "EasyTier-EUI/eui-boot-agent.exe"):
            if required not in names:
                fail(PREFIX, "Windows 桌面 zip 缺少 %s: %s" % (required, zip_path))
            if zf.getinfo(required).file_size <= 0:
                fail(PREFIX, "Windows 桌面 zip 中 %s 为空: %s" % (required, zip_path))
    out(PREFIX, "已生成: %s (%d B)" % (zip_path, zip_path.stat().st_size))
    return zip_path


def verify_linux_desktop_tar_gz(tar_path, arch, expected_core_files=(), env=None):
    expected_name = "EasyTier-EUI"
    with tempfile.TemporaryDirectory(prefix="eui-linux-desktop-verify-") as tmp:
        with tarfile.open(str(tar_path), "r:gz") as tar:
            names = tar.getnames()
            if expected_name not in names:
                fail(
                    PREFIX,
                    "Linux 桌面 tar.gz 缺少顶层目录 %s: %s"
                    % (expected_name, tar_path),
                )
            for member in tar.getmembers():
                if member.name.startswith("/") or ".." in Path(member.name).parts:
                    fail(PREFIX, "Linux 桌面 tar.gz 含不安全路径: %s" % member.name)
            tar.extractall(tmp)
        root = Path(tmp) / expected_name
        exe = root / "eui-desktop"
        if not exe.is_file() or exe.stat().st_size <= 0:
            fail(PREFIX, "Linux 桌面 tar.gz 缺少 eui-desktop: %s" % tar_path)
        if not (exe.stat().st_mode & stat.S_IXUSR):
            fail(PREFIX, "Linux 桌面 tar.gz 中 eui-desktop 缺少可执行位: %s" % tar_path)
        agent = root / "eui-boot-agent"
        if not agent.is_file() or agent.stat().st_size <= 0:
            fail(PREFIX, "Linux 桌面 tar.gz 缺少 eui-boot-agent: %s" % tar_path)
        if not (agent.stat().st_mode & stat.S_IXUSR):
            fail(PREFIX, "Linux 桌面 tar.gz 中 eui-boot-agent 缺少可执行位: %s" % tar_path)
        if env is not None:
            # 回环解压后再校验一次，确保归档内实际分发的二进制满足固定 glibc 基线。
            verify_linux_desktop_binary(exe, env)
            verify_linux_desktop_binary(agent, env)
        for name in expected_core_files:
            core_file = root / "core" / name
            if not core_file.is_file():
                fail(PREFIX, "Linux 桌面 tar.gz 缺少内置 core 文件: %s" % name)
            if name in ("easytier-core", "easytier-cli") and not (
                core_file.stat().st_mode & stat.S_IXUSR
            ):
                fail(PREFIX, "Linux 桌面 tar.gz 中 core 文件缺少可执行位: %s" % name)
        for meta in ("README.txt", "BUILD_INFO.txt"):
            if not (root / meta).is_file():
                fail(PREFIX, "Linux 桌面 tar.gz 缺少 %s: %s" % (meta, tar_path))
    out(PREFIX, "Linux 桌面 tar.gz 回环校验通过: %s" % tar_path)


def write_linux_desktop_tar_gz(out_dir, arch, build_version, et_version, desktop_exe,
                               et_core_dir=None, env=None, boot_agent_exe=None):
    """Create the Linux glibc portable desktop tar.gz expected by download/self-update.

    Layout uses a top-level `EasyTier-EUI/` directory containing `eui-desktop`,
    `eui-boot-agent`, bundled `core/`, README.txt and BUILD_INFO.txt, matching the
    Windows portable zip and the runtime/self-update lookup paths.
    """
    if boot_agent_exe is None:
        fail(PREFIX, "Linux 桌面 tar.gz 缺少 eui-boot-agent")
    out_dir = Path(out_dir)
    out_dir.mkdir(parents=True, exist_ok=True)
    tar_path = out_dir / ("EasyTier-EUI-linux-%s-%s.tar.gz" % (arch, build_version))
    if tar_path.exists():
        tar_path.unlink()
    core_files = []
    if et_core_dir is not None:
        core_files = [p.name for p in et_core_runtime_files(PREFIX, et_core_dir)]
    core_state = "bundled" if et_core_dir is not None else "external"
    readme = (
        "EasyTier-EUI Linux %s (portable desktop)\n"
        "单可执行文件已内嵌前端与后端；执行 ./eui-desktop 启动。\n"
        "数据目录默认为可执行文件所在目录（可用 EUI_HOME / EUI_BASE_DIR 覆盖）\n"
        "系统级开机自启由同目录 eui-boot-agent 提供，开启时需 pkexec/管理员授权；"
        "移动程序目录后需在 STUN 页面重新开启开机自启。\n"
        "构建基线: %s（glibc %s）；产物最高只引用 GLIBC_%s。\n"
        "兼容范围: glibc >= %s 且已安装 GTK3、WebKitGTK 4.1（>= 2.40）、libsoup3 的发行版"
        "（如 Ubuntu 22.04+、Debian 12+）。\n"
        "Debian 10 等 glibc 2.28 且无 WebKitGTK 4.1 的系统请使用 Linux 无头 musl 静态包 + 浏览器。\n"
        "%s\n"
        "应用版本: %s\n"
        "EasyTier 版本: %s\n"
        % (
            arch,
            LINUX_DESKTOP_BUILD_IMAGE,
            LINUX_DESKTOP_GLIBC_BASELINE,
            LINUX_DESKTOP_GLIBC_BASELINE,
            LINUX_DESKTOP_GLIBC_BASELINE,
            "已内置 EasyTier core/cli 于 core/ 目录" if core_files
            else "未内置 EasyTier core：请将 easytier-core / easytier-cli 放入 core/ 目录",
            build_version,
            et_version,
        )
    )
    build_info = (
        "version=%s\n"
        "et_version=%s\n"
        "platform=linux-%s\n"
        "variant=portable-desktop\n"
        "product_variant=desktop\n"
        "desktop=eui-desktop\n"
        "boot_agent=eui-boot-agent\n"
        "eui_core=%s\n"
        "linux_glibc_baseline=%s\n"
        "linux_build_image=%s\n"
        "single_executable=true\n"
        "signing=unsigned-preview\n"
        % (
            build_version,
            et_version,
            arch,
            core_state,
            LINUX_DESKTOP_GLIBC_BASELINE,
            LINUX_DESKTOP_BUILD_IMAGE,
        )
    )
    with tempfile.TemporaryDirectory(prefix="eui-linux-desktop-stage-") as tmp:
        stage = Path(tmp) / "EasyTier-EUI"
        stage.mkdir(parents=True, exist_ok=True)
        exe = stage / "eui-desktop"
        shutil.copy2(str(desktop_exe), str(exe))
        os.chmod(str(exe), 0o755)
        agent = stage / "eui-boot-agent"
        shutil.copy2(str(boot_agent_exe), str(agent))
        os.chmod(str(agent), 0o755)
        if et_core_dir is not None:
            copy_et_core_runtime(PREFIX, et_core_dir, stage / "core")
        write_text_lf(stage / "README.txt", readme)
        write_text_lf(stage / "BUILD_INFO.txt", build_info)
        file_modes = {"eui-desktop": 0o755, "eui-boot-agent": 0o755}
        for name in core_files:
            file_modes["core/%s" % name] = 0o755
        with tarfile.open(str(tar_path), "w:gz", format=tarfile.GNU_FORMAT) as tar:
            add_tree_to_tar(
                tar,
                stage,
                arc_prefix="EasyTier-EUI",
                file_modes=file_modes,
            )
    verify_linux_desktop_tar_gz(
        tar_path, arch, expected_core_files=core_files, env=env
    )
    out(PREFIX, "已生成: %s (%d B)" % (tar_path, tar_path.stat().st_size))
    return tar_path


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
        "x86_64-apple-darwin / aarch64-apple-darwin / "
        "x86_64-unknown-linux-gnu / aarch64-unknown-linux-gnu / "
        "riscv64gc-unknown-linux-gnu）",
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
    parser.add_argument("--agent-bin", default="",
                        help="已有 eui-boot-agent 二进制（默认随桌面壳一起构建或从 target 查找）")
    parser.add_argument("--et-core-dir", default="",
                        help="已有 EasyTier core/cli 目录（Windows 需含 .exe 文件）")
    parser.add_argument("--et-zip", default="", help="EasyTier release zip 路径")
    parser.add_argument("--skip-et-core", action="store_true",
                        help="不内置 EasyTier core/cli（默认按 et_version 下载并打包）")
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
    elif platform_name == "windows":
        signing = (
            "certificate-thumbprint"
            if env.get("TAURI_WINDOWS_CERTIFICATE_THUMBPRINT", "").strip()
            else "unsigned-preview"
        )
    else:
        signing = "unsigned-preview"

    out(PREFIX, "版本: version=%s et_version=%s target=%s tauri_semver=%s" % (
        build_version, et_version, target, tauri_version
    ))
    if platform_name == "macos":
        # Keep compiled Mach-O `minos` in sync with Info.plist
        # LSMinimumSystemVersion (tauri.conf.json baseline).
        macos_min = macos_minimum_system_version()
        env["MACOSX_DEPLOYMENT_TARGET"] = macos_min
        out(PREFIX, "macOS minimum system version: %s" % macos_min)
    will_build = not args.skip_build
    if platform_name == "linux" and will_build:
        verify_linux_desktop_build_env()
    frontend = ensure_frontend(
        PREFIX, args.frontend_dist, args.build_frontend, args.skip_frontend, env
    )
    apply_frontend_embed_env(PREFIX, env, frontend, args.features, will_build)
    boot_agent_exe = resolve_boot_agent(
        args.agent_bin, target, platform_name, will_build, env
    )

    out_dir = Path(args.out_dir)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="eui-desktop-et-core-") as et_work:
        et_core_dir = prepare_et_core(
            PREFIX,
            et_version,
            et_arch_for_arch(arch),
            args.et_core_dir or os.environ.get("ET_CORE_DIR", ""),
            args.et_zip or os.environ.get("ET_ZIP", ""),
            et_work,
            allow_download=True,
            skip=args.skip_et_core,
            et_platform=platform_name,
        )
        core_runtime_files = (
            [p.name for p in et_core_runtime_files(PREFIX, et_core_dir)]
            if et_core_dir is not None
            else []
        )
        core_state = "bundled" if et_core_dir is not None else "external"

        bundle_root = ""
        if not will_build:
            if platform_name in ("windows", "linux"):
                label = "Windows" if platform_name == "windows" else "Linux"
                out(PREFIX, "跳过 Tauri 构建，从已有产物整理 %s 桌面可执行文件（bundle=%s target=%s）" % (
                    label, args.bundle_dir or "<auto>", target
                ))
            else:
                bundle_root = locate_macos_bundle_root(args.bundle_dir, target)
                out(PREFIX, "跳过 Tauri 构建，整理已有 macOS app bundle: %s" % bundle_root)
        else:
            if args.bundle_dir:
                out(PREFIX, "提示: 构建模式下 --bundle-dir 仅用于限定查找根目录")
            config = build_config_override(
                platform_name, tauri_version, env, et_core_dir=et_core_dir
            )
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
            desktop_exe = find_desktop_exe(args.bundle_dir, target, platform_name)
            if desktop_exe is None:
                fail(
                    PREFIX,
                    "未找到桌面可执行文件（eui-desktop.exe / EasyTier-EUI.exe）：target=%s bundle=%s"
                    % (target, args.bundle_dir or "<auto>"),
                )
            out(PREFIX, "桌面可执行文件: %s (%d B)" % (desktop_exe, desktop_exe.stat().st_size))
            with tempfile.TemporaryDirectory(prefix="eui-win-sign-") as sign_tmp:
                packed_exe = desktop_exe
                packed_agent = boot_agent_exe
                if signing == "certificate-thumbprint":
                    packed_exe = Path(sign_tmp) / desktop_exe.name
                    shutil.copy2(str(desktop_exe), str(packed_exe))
                    packed_agent = Path(sign_tmp) / boot_agent_exe.name
                    shutil.copy2(str(boot_agent_exe), str(packed_agent))
                    signing = sign_windows_exe(PREFIX, packed_exe, env)
                    sign_windows_exe(PREFIX, packed_agent, env)
                artifacts = [
                    write_portable_zip(
                        out_dir,
                        build_version,
                        et_version,
                        packed_exe,
                        signing,
                        et_core_dir=et_core_dir,
                        boot_agent_exe=packed_agent,
                    )
                ]
        elif platform_name == "linux":
            desktop_exe = find_desktop_exe(args.bundle_dir, target, platform_name)
            if desktop_exe is None:
                fail(
                    PREFIX,
                    "未找到 Linux 桌面可执行文件（eui-desktop）：target=%s bundle=%s"
                    % (target, args.bundle_dir or "<auto>"),
                )
            out(PREFIX, "桌面可执行文件: %s (%d B)" % (desktop_exe, desktop_exe.stat().st_size))
            verify_linux_desktop_binary(desktop_exe, env)
            verify_linux_desktop_binary(boot_agent_exe, env)
            artifacts = [
                write_linux_desktop_tar_gz(
                    out_dir,
                    arch,
                    build_version,
                    et_version,
                    desktop_exe,
                    et_core_dir=et_core_dir,
                    env=env,
                    boot_agent_exe=boot_agent_exe,
                )
            ]
        else:
            app_dir = find_macos_app(bundle_root, args.bundle_dir)
            out(PREFIX, "macOS app bundle: %s" % app_dir)
            if not will_build and et_core_dir is not None:
                if signing == "apple-signing-configured":
                    fail(
                        PREFIX,
                        "macOS 签名包使用 --skip-build 时无法重新注入内置 core；"
                        "请去掉 --skip-build 让 Tauri 在签名前打包 resources，或显式 --skip-et-core",
                    )
                copy_et_core_runtime(
                    PREFIX,
                    et_core_dir,
                    Path(app_dir) / "Contents" / "Resources" / "core",
                )
            install_macos_boot_agent(app_dir, boot_agent_exe, env, signing)
            artifacts = [
                write_macos_zip(
                    out_dir,
                    arch,
                    build_version,
                    app_dir,
                    env,
                    signing == "unsigned-preview",
                    expected_core_files=core_runtime_files,
                )
            ]

        build_info = {
            "version": build_version,
            "et_version": et_version,
            "platform": "%s-%s" % (platform_name, arch),
            "arch": arch,
            "target": target,
            "tauri_version": tauri_version,
            "features": args.features,
            "frontend_embed": "true",
            "eui_core": core_state,
            "product_variant": "desktop",
            "signing": signing,
            "artifacts": ",".join(p.name for p in artifacts),
        }
        if platform_name == "linux":
            build_info["linux_glibc_baseline"] = LINUX_DESKTOP_GLIBC_BASELINE
            build_info["linux_build_image"] = LINUX_DESKTOP_BUILD_IMAGE
        write_build_info(out_dir / "BUILD_INFO.txt", build_info)
    write_artifact_manifest(PREFIX, out_dir)
    out(PREFIX, "打包完成: version=%s et_version=%s out=%s" % (
        build_version, et_version, out_dir
    ))


if __name__ == "__main__":
    main()
