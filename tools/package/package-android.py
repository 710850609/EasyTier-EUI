#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI Android 统一打包脚本（本地 / GitHub Actions 共用）。

功能：
- 构建 `libeui_android.so`（cargo-ndk，指定 ABI）
- 集成本地/CI 提供的 `libeasytier_ffi.so`（`jniLibs/<abi>/` 或 `--ffi-dir`）
- 解析并写入**内置 FFI 版本号**（Rust `EUI_FFI_VERSION` 构建期注入，替代 Python `_FFI_LIB_VERSION`）
- 写入 **APK 版本号**（Gradle `versionName` / `versionCode` 与 Rust `EUI_BUILD_VERSION` 同步）
- Gradle 打包并按 ABI 收集 APK 到 `artifacts/android/<build-type>/`

用法示例：
  # 本地 Windows / Linux：默认 release，两个 ABI，使用 jniLibs 现有 FFI
  python tools/package/package-android.py --offline

  # 指定版本与 FFI 版本，构建 release + debug
  python tools/package/package-android.py \
      --version 2.7.020701-957009 --ffi-version 2.7.1-0d9c52b1-20261115 \
      --build-type both --offline

  # GitHub Actions：FFI 由 build-ffi.yml 产出并解压到 ffi-libs/<abi>/
  python3 tools/package/package-android.py --build-type release \
      --ffi-dir ffi-libs --out-dir artifacts/android

环境变量（也可通过参数覆盖）：
  EUI_BUILD_VERSION / BUILD_VER    APK versionName 与内置 build_version
  EUI_FFI_VERSION / FFI_VERSION    内置 FFI 版本号
  EUI_VERSION_CODE                 Android versionCode（默认 1）
  EUI_ABIS                         逗号分隔 ABI（默认 arm64-v8a,x86_64）
  ANDROID_NDK_HOME / ANDROID_HOME / ANDROID_SDK_ROOT
  JAVA_HOME
"""

import argparse
import base64
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    et_versions_compatible,
    load_version_defaults,
    resolve_build_version,
    resolve_et_version,
    resolve_ffi_version,
    resolve_version_code,
    write_artifact_manifest,
)

ROOT = Path(__file__).resolve().parents[2]
RUST_DIR = ROOT / "rust"
ANDROID_DIR = ROOT / "android-rust"
APP_GRADLE = ANDROID_DIR / "app" / "build.gradle"
JNI_DIR = ANDROID_DIR / "app" / "src" / "main" / "jniLibs"
SETTINGS_SERVICE = (
    RUST_DIR / "crates" / "control" / "eui-service" / "src" / "settings_service.rs"
)

# ABI -> (Rust target triple, release asset 架构名)
ABI_TARGETS = {
    "arm64-v8a": ("aarch64-linux-android", "aarch64"),
    "x86_64": ("x86_64-linux-android", "x86_64"),
    "armeabi-v7a": ("armv7-linux-androideabi", "armv7"),
    "x86": ("i686-linux-android", "x86"),
}

FFI_LIB_NAME = "libeasytier_ffi.so"
JNI_LIB_NAME = "libeui_android.so"

# FFI 二进制内嵌的 EasyTier 版本串（如 2.7.1-0d9c52b1-20261115）
FFI_VERSION_RE = re.compile(
    rb"(\d+\.\d+\.\d+-[0-9a-fA-F]{6,40}(?:-\d{8})?)"
)


def log(msg):
    print("[package-android] " + str(msg))


def fail(msg):
    print("[package-android] ERROR: " + str(msg), file=sys.stderr)
    raise SystemExit(1)


def parse_local_properties():
    props = {}
    path = ANDROID_DIR / "local.properties"
    if not path.exists():
        return props
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        props[key.strip()] = value.strip().replace("\\:", ":").replace("\\\\", "\\")
    return props


def detect_android_ndk():
    for key in ("ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "NDK_HOME"):
        value = os.environ.get(key)
        if value and Path(value).is_dir():
            return value
    sdk_candidates = []
    for key in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        value = os.environ.get(key)
        if value:
            sdk_candidates.append(Path(value))
    local_sdk = parse_local_properties().get("sdk.dir")
    if local_sdk:
        sdk_path = Path(local_sdk)
        # WSL/Git Bash 下 local.properties 可能仍是 Windows 盘符路径 D:/...
        if os.name != "nt" and re.match(r"^[A-Za-z]:[\\/]", local_sdk):
            drive = local_sdk[0].lower()
            rest = local_sdk[2:].replace("\\", "/").lstrip("/")
            wsl_path = Path("/mnt") / drive / rest
            if wsl_path.exists():
                sdk_path = wsl_path
        sdk_candidates.append(sdk_path)
    for sdk in sdk_candidates:
        ndk_root = sdk / "ndk"
        if not ndk_root.is_dir():
            continue
        versions = sorted(
            [p for p in ndk_root.iterdir() if p.is_dir()],
            key=lambda p: p.name,
            reverse=True,
        )
        if versions:
            return str(versions[0])
    return None


def default_build_version():
    if not SETTINGS_SERVICE.exists():
        fail("找不到 %s，无法读取默认 BUILD_VERSION" % SETTINGS_SERVICE)
    text = SETTINGS_SERVICE.read_text(encoding="utf-8", errors="replace")
    m = re.search(r'pub const BUILD_VERSION: &str = "([^"]+)"', text)
    if not m:
        fail("无法从 settings_service.rs 解析 BUILD_VERSION，请传 --version")
    return m.group(1)


def parse_abis(raw):
    abis = []
    for item in str(raw).split(","):
        abi = item.strip()
        if not abi:
            continue
        if abi not in ABI_TARGETS:
            fail("不支持的 ABI: %s（支持: %s）" % (abi, ", ".join(sorted(ABI_TARGETS))))
        if abi not in abis:
            abis.append(abi)
    if not abis:
        fail("至少需要一个 ABI")
    return abis


def prepare_ffi_libs(abis, ffi_dir):
    """校验/复制 libeasytier_ffi.so 到 jniLibs/<abi>/。"""
    if ffi_dir:
        p = Path(ffi_dir)
        src_root = (p if p.is_absolute() else ROOT / p).resolve()
    else:
        src_root = None
    for abi in abis:
        dst = JNI_DIR / abi / FFI_LIB_NAME
        if src_root is not None:
            if not src_root.is_dir():
                fail("--ffi-dir 不存在: %s" % src_root)
            asset_arch = ABI_TARGETS[abi][1]
            candidates = [
                src_root / abi / FFI_LIB_NAME,
                src_root / asset_arch / FFI_LIB_NAME,
                src_root / FFI_LIB_NAME,
            ]
            found = None
            for cand in candidates:
                if cand.is_file() and cand.stat().st_size > 0:
                    found = cand
                    break
            if found is None:
                fail(
                    "在 --ffi-dir 中找不到 ABI %s 的 %s（尝试过: %s）"
                    % (abi, FFI_LIB_NAME, ", ".join(str(p) for p in candidates))
                )
            dst.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(str(found), str(dst))
            # 附带 BUILD_INFO.txt 供版本号回退解析
            for meta_name in ("BUILD_INFO.txt", "ffi-version.txt"):
                meta = found.parent / meta_name
                if meta.is_file():
                    shutil.copy2(str(meta), str(dst.parent / meta_name))
        if not dst.is_file() or dst.stat().st_size <= 0:
            fail(
                "缺少 %s；请先放入 jniLibs/%s/（本地）或通过 --ffi-dir 传入（CI）"
                % (dst, abi)
            )
    log("FFI 库就绪: " + ", ".join(
        "%s=%d B" % (abi, (JNI_DIR / abi / FFI_LIB_NAME).stat().st_size)
        for abi in abis
    ))


def read_ffi_meta_version(lib_path):
    for meta_name in ("BUILD_INFO.txt", "ffi-version.txt"):
        meta = lib_path.parent / meta_name
        if not meta.is_file():
            continue
        kv = {}
        for line in meta.read_text(encoding="utf-8", errors="replace").splitlines():
            if "=" in line:
                k, v = line.split("=", 1)
                kv[k.strip()] = v.strip()
        if meta_name == "ffi-version.txt" and kv.get("ffi_version"):
            return kv["ffi_version"].lstrip("v")
        source_version = kv.get("source_version") or kv.get("version")
        source_commit = kv.get("source_commit") or kv.get("commit")
        if source_version:
            source_version = source_version.lstrip("v")
            if source_commit:
                return "%s-%s" % (source_version, source_commit[:8])
            return source_version
    return None


def detect_ffi_version(abis):
    """从内置 FFI 二进制/元数据提取版本号（旧 workflow: v<ET>-<commit> 风格）。"""
    for abi in abis:
        lib = JNI_DIR / abi / FFI_LIB_NAME
        if not lib.is_file():
            continue
        try:
            data = lib.read_bytes()
        except OSError:
            data = b""
        m = FFI_VERSION_RE.search(data)
        if m:
            return m.group(1).decode("ascii", errors="replace")
        meta_ver = read_ffi_meta_version(lib)
        if meta_ver:
            return meta_ver
    return None


def run_cmd(cmd, cwd, env):
    log("cwd=%s" % cwd)
    log("$ " + " ".join(str(c) for c in cmd))
    subprocess.run([str(c) for c in cmd], cwd=str(cwd), env=env, check=True)


def ensure_keystore():
    b64 = (os.environ.get("APK_KEYSTORE_BASE64") or "").strip()
    keystore = ANDROID_DIR / "release.keystore"
    if b64:
        try:
            data = base64.b64decode("".join(b64.split()))
        except Exception as exc:
            fail("APK_KEYSTORE_BASE64 解码失败: %s" % exc)
        if not data:
            fail("APK_KEYSTORE_BASE64 为空")
        keystore.write_bytes(data)
        log("已从 APK_KEYSTORE_BASE64 写入 %s" % keystore.relative_to(ROOT))
    if not keystore.is_file() or keystore.stat().st_size <= 0:
        fail(
            "缺少签名 keystore: %s（本地请放置 release.keystore；CI 请设置 APK_KEYSTORE_BASE64）"
            % keystore
        )


def copy_tree_overwrite(src, dst):
    for dirpath, _dirnames, filenames in os.walk(str(src)):
        rel_dir = Path(dirpath).relative_to(src)
        target_dir = dst / rel_dir
        target_dir.mkdir(parents=True, exist_ok=True)
        for name in filenames:
            shutil.copy2(os.path.join(dirpath, name), str(target_dir / name))


def ensure_frontend(frontend_dist_arg, force_build, skip_frontend, env):
    dist = Path(frontend_dist_arg)
    if not dist.is_absolute():
        dist = ROOT / dist
    if skip_frontend:
        log("跳过前端资源同步")
        return
    if force_build or not (dist / "index.html").is_file():
        npm = "npm.cmd" if os.name == "nt" else "npm"
        log("构建前端: npm install && npm run build")
        run_cmd([npm, "install"], ROOT / "frontend", env)
        run_cmd([npm, "run", "build"], ROOT / "frontend", env)
    if not (dist / "index.html").is_file():
        fail("前端构建产物不存在: %s/index.html" % dist)
    target = ANDROID_DIR / "app" / "src" / "main" / "assets" / "frontend"
    target.mkdir(parents=True, exist_ok=True)
    copy_tree_overwrite(dist, target)
    log("前端资源已同步到 %s（来源 %s）" % (target.relative_to(ROOT), dist))


def build_rust(abis, profile, offline, env):
    cmd = ["cargo", "ndk"]
    for abi in abis:
        cmd.extend(["-t", abi])
    cmd.extend(["build", "-p", "eui-android"])
    if profile == "release":
        cmd.append("--release")
    if offline:
        cmd.append("--offline")
    run_cmd(cmd, RUST_DIR, env)
    for abi in abis:
        triple = ABI_TARGETS[abi][0]
        src = RUST_DIR / "target" / triple / profile / JNI_LIB_NAME
        if not src.is_file():
            fail("cargo ndk 产物不存在: %s" % src)
        dst = JNI_DIR / abi / JNI_LIB_NAME
        dst.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(str(src), str(dst))
        log("jniLibs %s: %s (%d B)" % (abi, dst.relative_to(ROOT), dst.stat().st_size))


def gradle_executable():
    if os.name == "nt":
        return str(ANDROID_DIR / "gradlew.bat")
    gradlew = ANDROID_DIR / "gradlew"
    try:
        os.chmod(str(gradlew), 0o755)
    except OSError:
        pass
    return str(gradlew)


def build_gradle(build_types, offline, skip_lint, extra_args, env):
    tasks = []
    if "release" in build_types:
        tasks.append("assembleRelease")
    if "debug" in build_types:
        tasks.append("assembleDebug")
    cmd = [gradle_executable()] + tasks + ["--console=plain"]
    if offline:
        cmd.append("--offline")
    if "release" in build_types and (skip_lint or offline):
        for task in (
            "lintVitalAnalyzeRelease",
            "lintVitalReportRelease",
            "lintVitalRelease",
        ):
            cmd.extend(["-x", task])
    if extra_args:
        cmd.extend(extra_args)
    run_cmd(cmd, ANDROID_DIR, env)


def collect_apks(build_types, abis, build_version, out_dir, no_legacy_alias):
    out_dir = Path(out_dir)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    outputs = []
    for build_type in build_types:
        type_dir = out_dir / build_type
        type_dir.mkdir(parents=True, exist_ok=True)
        for abi in abis:
            src = (
                ANDROID_DIR
                / "app"
                / "build"
                / "outputs"
                / "apk"
                / build_type
                / ("app-%s-%s.apk" % (abi, build_type))
            )
            if not src.is_file():
                fail("Gradle 产物不存在: %s" % src)
            asset_arch = ABI_TARGETS[abi][1]
            versioned = type_dir / (
                "EasyTier-EUI-android-%s-%s.apk" % (asset_arch, build_version)
            )
            legacy = type_dir / ("EasyTier-EUI-%s-%s.apk" % (abi, build_type))
            shutil.copy2(str(src), str(versioned))
            outputs.append(versioned)
            if not no_legacy_alias:
                shutil.copy2(str(src), str(legacy))
            log("APK: %s (%d B)" % (versioned, versioned.stat().st_size))
    return outputs


def write_build_info(
    out_dir, build_types, abis, build_version, ffi_version, version_code, et_version
):
    out_dir = Path(out_dir)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    for build_type in build_types:
        info = out_dir / build_type / "BUILD_INFO.txt"
        info.parent.mkdir(parents=True, exist_ok=True)
        info.write_text(
            "\n".join(
                [
                    "version=%s" % build_version,
                    "et_version=%s" % et_version,
                    "version_code=%s" % version_code,
                    "ffi_version=%s" % ffi_version,
                    "build_type=%s" % build_type,
                    "abis=%s" % ",".join(abis),
                    "",
                ]
            ),
            encoding="utf-8",
        )


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(
        description="EasyTier-EUI Android 统一打包（本地 / GitHub Actions 共用）"
    )
    parser.add_argument(
        "--version",
        "--build-version",
        dest="build_version",
        default=os.environ.get("EUI_BUILD_VERSION") or os.environ.get("BUILD_VER") or "",
        help="APK versionName / 内置 build_version（默认读取 settings_service.rs BUILD_VERSION）",
    )
    parser.add_argument(
        "--ffi-version",
        default=os.environ.get("EUI_FFI_VERSION") or os.environ.get("FFI_VERSION") or "",
        help="内置 FFI 版本号（默认从 libeasytier_ffi.so 自动识别）",
    )
    parser.add_argument(
        "--et-version",
        default=os.environ.get("EUI_ET_VERSION") or os.environ.get("ET_VER") or "",
        help="EasyTier 内核版本（默认读取 version.env 的 EUI_ET_VERSION）",
    )
    parser.add_argument(
        "--version-code",
        default=os.environ.get("EUI_VERSION_CODE") or "1",
        help="Android versionCode（默认 1）",
    )
    parser.add_argument(
        "--abis",
        default=os.environ.get("EUI_ABIS") or "arm64-v8a,x86_64",
        help="逗号分隔 ABI（默认 arm64-v8a,x86_64）",
    )
    parser.add_argument(
        "--build-type",
        choices=["release", "debug", "both"],
        default="release",
        help="构建类型（默认 release）",
    )
    parser.add_argument(
        "--out-dir",
        default=str(ROOT / "artifacts" / "android"),
        help="APK 输出目录（默认 artifacts/android）",
    )
    parser.add_argument(
        "--ffi-dir",
        default="",
        help="提供 libeasytier_ffi.so 的目录（支持 <dir>/<abi>/ 或 <dir>/<asset_arch>/ 或单 ABI 平铺）",
    )
    parser.add_argument(
        "--frontend-dist",
        default=os.environ.get("EUI_FRONTEND_DIST") or str(ROOT / "frontend" / "dist"),
        help="前端 dist 目录（默认 frontend/dist；不存在时自动 npm install/build）",
    )
    parser.add_argument(
        "--build-frontend",
        action="store_true",
        help="强制重新执行 npm install && npm run build 后再同步前端资源",
    )
    parser.add_argument(
        "--skip-frontend",
        action="store_true",
        help="跳过前端资源构建/同步",
    )
    parser.add_argument(
        "--skip-rust",
        action="store_true",
        help="跳过 cargo ndk 构建，复用 jniLibs 中已有 libeui_android.so",
    )
    parser.add_argument(
        "--offline",
        action="store_true",
        help="cargo/gradle 离线模式（本地离线构建；自动跳过 release lintVital 任务）",
    )
    parser.add_argument(
        "--skip-lint",
        action="store_true",
        help="跳过 release lintVital 任务",
    )
    parser.add_argument(
        "--no-legacy-alias",
        action="store_true",
        help="不额外输出兼容名 EasyTier-EUI-<abi>-<type>.apk，仅保留带版本号文件",
    )
    parser.add_argument(
        "--gradle-arg",
        action="append",
        default=[],
        help="追加 Gradle 参数（可多次）",
    )
    args = parser.parse_args()

    abis = parse_abis(args.abis)
    if args.build_type == "both":
        build_types = ["release", "debug"]
        rust_profile = "release"
    elif args.build_type == "release":
        build_types = ["release"]
        rust_profile = "release"
    else:
        build_types = ["debug"]
        rust_profile = "debug"

    build_version = resolve_build_version(args.build_version, prefix="package-android")
    et_version = resolve_et_version(args.et_version)
    prepare_ffi_libs(abis, args.ffi_dir)

    ffi_version = resolve_ffi_version(args.ffi_version)
    if not ffi_version:
        ffi_version = detect_ffi_version(abis) or ""
    if not ffi_version:
        fail(
            "无法从 %s 自动识别内置 FFI 版本号；请通过 --ffi-version 或 EUI_FFI_VERSION 指定"
            % FFI_LIB_NAME
        )
    if not et_versions_compatible(et_version, ffi_version):
        fail(
            "内置 FFI 版本 %s 与统一配置的 EasyTier 版本 %s 不一致；"
            "请更新 version.env 的 EUI_ET_VERSION/EUI_ET_REF 或传入匹配的 --ffi-version"
            % (ffi_version, et_version)
        )

    version_code = resolve_version_code(args.version_code)

    env = os.environ.copy()
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version
    env["EUI_FFI_VERSION"] = ffi_version
    env["EUI_VERSION_CODE"] = str(version_code)
    env["EUI_ABIS"] = ",".join(abis)
    ndk = detect_android_ndk()
    if ndk and not env.get("ANDROID_NDK_HOME"):
        env["ANDROID_NDK_HOME"] = ndk

    log("版本: build_version=%s et_version=%s version_code=%s ffi_version=%s" % (
        build_version, et_version, version_code, ffi_version
    ))
    log("ABI: %s  构建类型: %s" % (", ".join(abis), args.build_type))
    if ndk:
        log("Android NDK: %s" % ndk)

    ensure_keystore()
    ensure_frontend(
        args.frontend_dist, args.build_frontend, args.skip_frontend, env
    )

    if not args.skip_rust:
        build_rust(abis, rust_profile, args.offline, env)
    else:
        for abi in abis:
            lib = JNI_DIR / abi / JNI_LIB_NAME
            if not lib.is_file():
                fail("--skip-rust 但缺少 %s" % lib)
        log("跳过 Rust 构建，复用已有 %s" % JNI_LIB_NAME)

    build_gradle(build_types, args.offline, args.skip_lint, args.gradle_arg, env)
    write_build_info(
        args.out_dir,
        build_types,
        abis,
        build_version,
        ffi_version,
        version_code,
        et_version,
    )
    collect_apks(
        build_types, abis, build_version, args.out_dir, args.no_legacy_alias
    )
    out_dir = Path(args.out_dir)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    for build_type in build_types:
        write_artifact_manifest("package-android", out_dir / build_type)
    log("打包完成: version=%s ffi=%s out=%s" % (
        build_version, ffi_version, args.out_dir
    ))


if __name__ == "__main__":
    main()
