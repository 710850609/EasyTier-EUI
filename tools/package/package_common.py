#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""EasyTier-EUI 打包脚本公共函数（Python 3.7+，Windows/Linux/macOS 通用）。

所有 `package-*.py` 通过本模块共享：
- 读取根目录 `version.env`，统一解析应用主版本 / ET 版本 / 预发布 / versionCode，
  并生成最终应用版本号；
- 前端 dist 构建与同步；
- cargo 构建、命令执行与错误输出；
- EasyTier core release zip 下载与解压；
- tar.gz / BUILD_INFO 等归档辅助。

最终版本号格式保持旧版兼容：`<EUI_APP_VERSION>.<base36_6(EUI_ET_VERSION)>[-<分钟时间戳>]`。
版本优先级：命令行参数 > 环境变量 > version.env；`EUI_BUILD_VERSION` 不再作为配置项，
仅由打包脚本内部在构建期注入 Rust/Gradle。
"""

import fnmatch
import hashlib
import json
import os
import re
import shutil
import stat
import subprocess
import sys
import tarfile
import time
import urllib.request
import zipfile
from pathlib import Path, PurePosixPath

# GitHub Actions Windows runners use cp1252 stdout by default; Chinese log
# messages must not crash packaging with UnicodeEncodeError.
for _stream in (sys.stdout, sys.stderr):
    _reconfigure = getattr(_stream, "reconfigure", None)
    if _reconfigure is not None:
        try:
            _reconfigure(encoding="utf-8", errors="replace")
        except Exception:
            pass

ROOT = Path(__file__).resolve().parents[2]
RUST_DIR = ROOT / "rust"
VERSION_ENV = ROOT / "version.env"

BASE36_ALPHABET = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ"
FFI_VERSION_RE = re.compile(
    rb"(\d+\.\d+\.\d+-[0-9a-fA-F]{6,40}(?:-\d{8})?)"
)


def out(prefix, msg):
    print("[%s] %s" % (prefix, msg), flush=True)


def fail(prefix, msg):
    print("[%s] ERROR: %s" % (prefix, msg), file=sys.stderr, flush=True)
    raise SystemExit(1)


def parse_env_file(path):
    values = {}
    path = Path(path)
    if not path.is_file():
        return values
    for line in path.read_text(encoding="utf-8-sig", errors="replace").splitlines():
        line = line.strip()
        if not line or line.startswith("#") or "=" not in line:
            continue
        key, value = line.split("=", 1)
        key = key.strip()
        value = value.strip()
        if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
            value = value[1:-1]
        if key:
            values[key] = value
    return values


def load_version_defaults():
    """把 version.env 中尚未通过环境变量指定的 EUI_* 注入 os.environ。

    若用户通过别名环境变量（如 ET_VER）覆盖，则不再注入对应 EUI_*，
    避免 version.env 默认值遮蔽环境变量的更高优先级。
    """
    values = parse_env_file(VERSION_ENV)
    alias_groups = {
        "EUI_APP_VERSION": ("EUI_APP_VERSION",),
        "EUI_ET_VERSION": ("EUI_ET_VERSION", "ET_VER"),
        "EUI_PRERELEASE": ("EUI_PRERELEASE",),
        "EUI_ANDROID_VERSION_CODE": (
            "EUI_ANDROID_VERSION_CODE",
            "EUI_VERSION_CODE",
            "ANDROID_VERSION_CODE",
        ),
        "EUI_VERSION_CODE": (
            "EUI_ANDROID_VERSION_CODE",
            "EUI_VERSION_CODE",
            "ANDROID_VERSION_CODE",
        ),
    }
    for key, value in values.items():
        if not key.startswith("EUI_"):
            continue
        aliases = alias_groups.get(key, (key,))
        if any(os.environ.get(alias, "").strip() for alias in aliases):
            continue
        os.environ[key] = value
    return values


def _first_value(cli_value, env_keys, config_value=None, fallback=""):
    if cli_value is not None and str(cli_value).strip():
        return str(cli_value).strip()
    for key in env_keys:
        value = os.environ.get(key, "").strip()
        if value:
            return value
    if config_value is not None and str(config_value).strip():
        return str(config_value).strip()
    return fallback


def encode_et_version(et_version):
    """把 EasyTier 版本 x.y.z 编码为 6 位 base36（与 version-util.sh -x 一致）。"""
    raw = str(et_version or "").strip().lstrip("vV")
    m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", raw)
    if not m:
        raise ValueError("EasyTier 版本格式应为 x.y.z: %s" % et_version)
    parts = []
    for text in m.groups():
        value = int(text)
        if value < 0 or value > 1295:
            raise ValueError("EasyTier 版本段超出范围 0-1295: %s" % et_version)
        chars = []
        for _ in range(2):
            chars.append(BASE36_ALPHABET[value % 36])
            value //= 36
        parts.append("".join(reversed(chars)))
    return "".join(parts)


def prerelease_suffix(now=None):
    """第 4 段预发布后缀（所有平台统一使用）：分钟级 Unix 时间戳取后 6 位。

    与旧 build-info.sh 公式一致，满足飞牛等系统版本号规范。
    """
    ts = time.time() if now is None else float(now)
    return str((int(ts) // 60) % 1000000)


def compose_build_version(app_version, et_version, prerelease, suffix=None):
    app = str(app_version or "").strip()
    if not re.fullmatch(r"\d+\.\d+", app):
        raise ValueError("应用主版本号格式应为 X.Y: %s" % app_version)
    try:
        et_raw = encode_et_version(et_version)
    except ValueError as exc:
        raise ValueError(str(exc))
    version = "%s.%s" % (app, et_raw)
    if prerelease:
        tail = str(suffix).strip() if suffix is not None else prerelease_suffix()
        if not tail:
            tail = prerelease_suffix()
        if not re.fullmatch(r"\d+", tail):
            raise ValueError("预发布后缀必须为数字: %s" % tail)
        version = "%s-%s" % (version, tail)
    return version


def resolve_app_version(cli_value=None, prefix="package", required=True):
    load_version_defaults()
    value = _first_value(cli_value, ("EUI_APP_VERSION",), fallback="")
    if value and not re.fullmatch(r"\d+\.\d+", value):
        fail(prefix, "应用主版本号格式应为 X.Y: %s" % value)
    if not value and required:
        fail(prefix, "无法确定应用主版本号；请设置 version.env 的 EUI_APP_VERSION（格式 X.Y）")
    return value


def resolve_prerelease(cli_value=None, prefix="package"):
    load_version_defaults()
    raw = _first_value(cli_value, ("EUI_PRERELEASE",), fallback="false")
    text = str(raw).strip().lower()
    if text in ("1", "true", "yes", "on"):
        return True
    if text in ("0", "false", "no", "off", ""):
        return False
    fail(prefix, "EUI_PRERELEASE 必须为 true/false: %s" % raw)


def resolve_build_version(cli_value=None, prefix="package", required=True,
                          et_version=None, prerelease=None, app_version=None):
    if cli_value is not None and str(cli_value).strip():
        return str(cli_value).strip()
    app = str(app_version).strip() if app_version is not None else ""
    if not app:
        app = resolve_app_version(None, prefix=prefix, required=required)
    if not app:
        return ""
    et = str(et_version).strip() if et_version is not None else ""
    if not et:
        et = resolve_et_version(None)
    pre = prerelease if prerelease is not None else resolve_prerelease(None, prefix=prefix)
    try:
        return compose_build_version(app, et, pre)
    except ValueError as exc:
        fail(prefix, str(exc))


def resolve_et_version(cli_value=None, fallback="2.7.1"):
    load_version_defaults()
    return _first_value(
        cli_value,
        ("EUI_ET_VERSION", "ET_VER"),
        fallback=fallback,
    )


def resolve_version_code(cli_value=None):
    load_version_defaults()
    value = _first_value(
        cli_value,
        (
            "EUI_ANDROID_VERSION_CODE",
            "EUI_VERSION_CODE",
            "ANDROID_VERSION_CODE",
        ),
        fallback="1",
    )
    try:
        code = int(str(value).strip())
    except ValueError:
        fail("package", "--version-code 必须为整数: %s" % value)
    if code <= 0:
        fail("package", "--version-code 必须大于 0")
    return code


def build_env(build_version, et_version=None):
    env = os.environ.copy()
    env["EUI_BUILD_VERSION"] = build_version
    if et_version:
        env["EUI_ET_VERSION"] = et_version
    return env


def run_cmd(prefix, cmd, cwd=None, env=None):
    cmd = [str(c) for c in cmd]
    out(prefix, "cwd=%s" % (cwd or os.getcwd()))
    out(prefix, "$ " + " ".join(cmd))
    try:
        subprocess.run(cmd, cwd=str(cwd) if cwd else None, env=env, check=True)
    except subprocess.CalledProcessError as exc:
        fail(prefix, "命令失败 (exit %s): %s" % (exc.returncode, " ".join(cmd)))
    except OSError as exc:
        fail(prefix, "无法执行命令 %s: %s" % (cmd[0], exc))


def ensure_frontend(prefix, frontend_dist_arg, force_build, skip_frontend, env):
    if skip_frontend:
        out(prefix, "跳过前端资源")
        return None
    dist = Path(frontend_dist_arg or (ROOT / "frontend" / "dist"))
    if not dist.is_absolute():
        dist = ROOT / dist
    if force_build or not (dist / "index.html").is_file():
        npm = "npm.cmd" if os.name == "nt" else "npm"
        out(prefix, "构建前端: npm install && npm run build")
        run_cmd(prefix, [npm, "install"], ROOT / "frontend", env)
        run_cmd(prefix, [npm, "run", "build"], ROOT / "frontend", env)
    if not (dist / "index.html").is_file():
        fail(prefix, "前端构建产物不存在: %s/index.html" % dist)
    return dist


def find_frontend_vite():
    bin_dir = ROOT / "frontend" / "node_modules" / ".bin"
    candidates = ["vite.cmd", "vite"] if os.name == "nt" else ["vite"]
    for name in candidates:
        path = bin_dir / name
        if path.is_file():
            return path
    return None


def ensure_frontend_with_base_uri(
    prefix, frontend_dist_arg, default_dir_name, base_uri, force_build, env
):
    """按指定 `BASE_URI` 构建前端目录（fnOS 用户版 / 桌面 serve 根路径）。"""
    dist = Path(frontend_dist_arg or (ROOT / "frontend" / default_dir_name))
    if not dist.is_absolute():
        dist = ROOT / dist
    if force_build or not (dist / "index.html").is_file():
        npm = "npm.cmd" if os.name == "nt" else "npm"
        if not (ROOT / "frontend" / "node_modules").is_dir():
            out(prefix, "安装前端依赖: npm install")
            run_cmd(prefix, [npm, "install"], ROOT / "frontend", env)
        vite = find_frontend_vite()
        if vite is None:
            fail(prefix, "未找到 frontend/node_modules/.bin/vite，请先执行 npm install")
        out(prefix, "构建前端: BASE_URI=%s -> %s" % (base_uri, dist))
        build_env = env.copy()
        build_env["BASE_URI"] = base_uri
        try:
            out_arg = dist.resolve().relative_to((ROOT / "frontend").resolve()).as_posix()
        except ValueError:
            out_arg = str(dist)
        run_cmd(
            prefix,
            [str(vite), "build", "--outDir", out_arg],
            ROOT / "frontend",
            build_env,
        )
    if not (dist / "index.html").is_file():
        fail(prefix, "前端构建产物不存在: %s/index.html" % dist)
    return dist


def ensure_frontend_user(prefix, frontend_dist_arg, force_build, env):
    return ensure_frontend_with_base_uri(
        prefix,
        frontend_dist_arg,
        "dist-user",
        "/cgi/ThirdParty/EasyTier-EUI.User/index.cgi",
        force_build,
        env,
    )


def feature_enabled(features, name):
    return name in [item.strip() for item in str(features or "").split(",") if item.strip()]


def apply_frontend_embed_env(prefix, env, frontend, features, building):
    """为 `embed-frontend` 构建注入前端目录并要求必须成功内嵌。"""
    if not feature_enabled(features, "embed-frontend"):
        return env
    if frontend is None:
        if building:
            fail(
                prefix,
                "features 含 embed-frontend，但缺少前端构建产物（不能跳过前端构建或使用 --skip-frontend）",
            )
        return env
    env["EUI_FRONTEND_DIST"] = str(Path(frontend).resolve())
    env["EUI_REQUIRE_FRONTEND_EMBED"] = "1"
    return env


def copy_tree(src, dst):
    src = Path(src)
    dst = Path(dst)
    dst.mkdir(parents=True, exist_ok=True)
    for dirpath, _dirnames, filenames in os.walk(str(src)):
        rel = Path(dirpath).relative_to(src)
        target_dir = dst / rel
        target_dir.mkdir(parents=True, exist_ok=True)
        for name in sorted(filenames):
            shutil.copy2(os.path.join(dirpath, name), str(target_dir / name))


def _read_ffi_meta_version(lib_path):
    lib_path = Path(lib_path)
    for meta_name in ("BUILD_INFO.txt", "ffi-version.txt"):
        meta = lib_path.parent / meta_name
        if not meta.is_file():
            continue
        kv = {}
        for line in meta.read_text(encoding="utf-8", errors="replace").splitlines():
            if "=" in line:
                key, value = line.split("=", 1)
                kv[key.strip()] = value.strip()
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


def _detect_ffi_version_from_file(path):
    path = Path(path)
    if not path.is_file():
        return None
    try:
        data = path.read_bytes()
    except OSError:
        data = b""
    m = FFI_VERSION_RE.search(data)
    if m:
        return m.group(1).decode("ascii", errors="replace")
    return _read_ffi_meta_version(path)


def detect_ffi_version(paths):
    """从候选 FFI 库路径按顺序识别 EasyTier FFI 版本号。

    对每个路径先扫描二进制内嵌版本串，再回退读取同目录 BUILD_INFO.txt /
    ffi-version.txt。找到首个可用版本即返回；全部失败返回空字符串。
    """
    for path in paths:
        version = _detect_ffi_version_from_file(path)
        if version:
            return version
    return ""


def normalize_semver_base(version):
    value = str(version or "").strip().lstrip("vV")
    return value


def et_versions_compatible(et_version, ffi_version):
    et = normalize_semver_base(et_version)
    ffi = normalize_semver_base(ffi_version)
    if not et or not ffi:
        return True
    if ffi == et:
        return True
    if ffi.startswith(et + "-") or ffi.startswith(et + "+"):
        return True
    return False


def cargo_binary_path(bin_name, target=None, profile="release"):
    base = RUST_DIR / "target"
    if target:
        base = base / target
    return base / profile / bin_name


def cargo_build(
    prefix,
    package,
    features,
    target=None,
    profile="release",
    offline=False,
    env=None,
    extra_args=None,
    bin_name="eui",
):
    cmd = ["cargo", "build"]
    if profile == "release":
        cmd.append("--release")
    cmd.extend(["-p", package, "--no-default-features"])
    if features:
        cmd.extend(["--features", features])
    if target:
        cmd.extend(["--target", target])
    if offline:
        cmd.append("--offline")
    if extra_args:
        cmd.extend(extra_args)
    run_cmd(prefix, cmd, RUST_DIR, env)
    return cargo_binary_path(bin_name, target=target, profile=profile)


def et_arch_for_arch(arch):
    value = str(arch).strip().lower()
    mapping = {
        "x86_64": "x86_64",
        "amd64": "x86_64",
        "x64": "x86_64",
        "aarch64": "aarch64",
        "arm64": "aarch64",
        # EasyTier Linux release uses:
        #   armv7    = armv7-unknown-linux-musleabi (soft-float)
        #   armv7hf  = armv7-unknown-linux-musleabihf (hard-float)
        # Our Rust Linux/OpenWrt armv7 targets are both *hf.
        "armv7": "armv7hf",
        "armv7l": "armv7hf",
        "armv7hf": "armv7hf",
        "riscv64": "riscv64",
    }
    if value in mapping:
        return mapping[value]
    if value.startswith("aarch64") or value.startswith("arm64"):
        return "aarch64"
    if value.startswith("armv7") or value.startswith("arm_cortex"):
        return "armv7hf"
    if value.startswith("riscv64"):
        return "riscv64"
    if value.startswith("x86_64"):
        return "x86_64"
    if value.startswith("mipsel"):
        return "mipsel"
    if value.startswith("mips"):
        return "mips"
    if value.startswith("loongarch64"):
        return "loongarch64"
    return value


def download_file(prefix, url, dest):
    dest = Path(dest)
    dest.parent.mkdir(parents=True, exist_ok=True)
    out(prefix, "下载: %s" % url)
    try:
        with urllib.request.urlopen(url, timeout=180) as resp:
            with open(str(dest), "wb") as fh:
                shutil.copyfileobj(resp, fh)
    except Exception as exc:
        fail(prefix, "下载失败 %s: %s" % (url, exc))
    if not dest.is_file() or dest.stat().st_size <= 0:
        fail(prefix, "下载产物为空: %s" % dest)
    return dest


def prepare_et_core(
    prefix,
    et_version,
    et_arch,
    et_core_dir,
    et_zip,
    work_dir,
    allow_download=True,
    skip=False,
    et_platform="linux",
):
    """定位/下载 EasyTier release 中的 easytier-core 与 easytier-cli。

    返回仅包含运行时文件的目录（Windows 额外保留 Packet.dll / wintun.dll /
    WinDivert64.sys 等同目录依赖；排除体积较大的 easytier-web* 服务端程序）。
    """
    platform = str(et_platform or "linux").strip().lower()
    if platform in ("darwin", "mac", "osx"):
        platform = "macos"
    if platform not in ("linux", "windows", "macos"):
        fail(prefix, "不支持的 EasyTier 平台: %s" % et_platform)
    exe_ext = ".exe" if platform == "windows" else ""
    core_name = "easytier-core%s" % exe_ext
    cli_name = "easytier-cli%s" % exe_ext

    if et_core_dir:
        core_dir = Path(et_core_dir)
        if not core_dir.is_absolute():
            core_dir = ROOT / core_dir
        core = core_dir / core_name
        cli = core_dir / cli_name
        if not core.is_file() or not cli.is_file():
            fail(prefix, "ET_CORE_DIR 缺少 %s / %s: %s" % (core_name, cli_name, core_dir))
        out(prefix, "使用已有 EasyTier core: %s (platform=%s version=%s)" % (
            core_dir, platform, et_version
        ))
        return core_dir
    if skip:
        out(prefix, "跳过内置 EasyTier core")
        return None

    zpath = None
    if et_zip:
        zpath = Path(et_zip)
        if not zpath.is_absolute():
            zpath = ROOT / zpath
        if not zpath.is_file():
            fail(prefix, "--et-zip 不存在: %s" % zpath)
    else:
        zpath = ROOT / ("easytier-%s-%s-%s.zip" % (platform, et_arch, et_version))
        if not zpath.is_file():
            if not allow_download:
                fail(prefix, "缺少 EasyTier release 缓存: %s" % zpath)
            url = (
                "https://github.com/EasyTier/EasyTier/releases/download/"
                "v%s/easytier-%s-%s-v%s.zip"
                % (et_version, platform, et_arch, et_version)
            )
            proxy = (os.environ.get("GITHUB_PROXY") or "").strip()
            if proxy:
                url = proxy.rstrip("/") + "/" + url
            zpath = download_file(prefix, url, zpath)

    extract_root = Path(work_dir) / ("et-core-%s-%s" % (platform, et_arch))
    extract_root.mkdir(parents=True, exist_ok=True)
    out(prefix, "解压 EasyTier core: %s (platform=%s arch=%s)" % (
        zpath, platform, et_arch
    ))
    try:
        with zipfile.ZipFile(str(zpath), "r") as zf:
            for info in zf.infolist():
                if info.is_dir():
                    continue
                name = PurePosixPath(info.filename).name
                if name.startswith("easytier-web"):
                    continue
                zf.extract(info, str(extract_root))
    except Exception as exc:
        fail(prefix, "解压 EasyTier zip 失败: %s" % exc)
    core = None
    cli = None
    for found in extract_root.rglob(core_name):
        if found.is_file():
            core = found
            break
    if core is not None:
        candidate = core.parent / cli_name
        if candidate.is_file():
            cli = candidate
    if core is None or cli is None:
        fail(prefix, "EasyTier zip 中未找到 %s / %s: %s" % (
            core_name, cli_name, zpath
        ))
    for path in (core, cli):
        try:
            os.chmod(str(path), 0o755)
        except OSError:
            pass
    out(prefix, "EasyTier core 就绪: %s (platform=%s arch=%s version=%s)" % (
        core.parent, platform, et_arch, et_version
    ))
    return core.parent


def et_core_runtime_files(prefix, et_core_dir):
    """返回需要随包分发的 EasyTier 运行时文件（排除 easytier-web*）。"""
    core_dir = Path(et_core_dir)
    if not core_dir.is_dir():
        fail(prefix, "EasyTier core 目录不存在: %s" % core_dir)
    files = [
        p for p in sorted(core_dir.iterdir())
        if p.is_file() and not p.name.startswith("easytier-web")
    ]
    names = {p.name for p in files}
    has_core = any(n in names for n in ("easytier-core", "easytier-core.exe"))
    has_cli = any(n in names for n in ("easytier-cli", "easytier-cli.exe"))
    if not has_core or not has_cli:
        fail(prefix, "EasyTier core 目录缺少 easytier-core/easytier-cli: %s" % core_dir)
    return files


def copy_et_core_runtime(prefix, et_core_dir, dest_dir):
    """复制 EasyTier 运行时文件到目标目录，返回已复制文件名列表。"""
    dest_dir = Path(dest_dir)
    dest_dir.mkdir(parents=True, exist_ok=True)
    copied = []
    for src in et_core_runtime_files(prefix, et_core_dir):
        dst = dest_dir / src.name
        shutil.copy2(str(src), str(dst))
        try:
            os.chmod(str(dst), 0o755)
        except OSError:
            pass
        copied.append(src.name)
    return copied


def write_build_info(path, values):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    lines = []
    for key, value in values.items():
        if value is None:
            continue
        lines.append("%s=%s" % (key, value))
    data = ("\n".join(lines) + "\n").encode("utf-8")
    path.write_bytes(data)
    return path


def write_text_lf(path, text):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(str(text).replace("\r\n", "\n").encode("utf-8"))


def load_size_baseline():
    path = ROOT / "tools" / "ci" / "size-baseline.json"
    if not path.is_file():
        return []
    try:
        data = json.loads(path.read_text(encoding="utf-8", errors="replace"))
        rules = data.get("rules", [])
        return rules if isinstance(rules, list) else []
    except Exception:
        return []


def write_artifact_manifest(prefix, out_dir, files=None):
    """写入 checksums.txt + artifact-sizes.json（记录体积，超阈值仅告警）。"""
    out_dir = Path(out_dir)
    if not out_dir.is_dir():
        return
    manifest_names = {"checksums.txt", "artifact-sizes.json"}
    if files is None:
        candidates = [
            p for p in sorted(out_dir.iterdir())
            if p.is_file() and p.name not in manifest_names
        ]
    else:
        candidates = [Path(p) for p in files if Path(p).is_file()]
    entries = []
    warnings = []
    rules = load_size_baseline()
    for path in candidates:
        size = path.stat().st_size
        sha = hashlib.sha256(path.read_bytes()).hexdigest()
        entries.append({"name": path.name, "size": size, "sha256": sha})
        for rule in rules:
            pattern = str(rule.get("match", ""))
            max_mb = rule.get("max_mb")
            if not pattern or not max_mb:
                continue
            if fnmatch.fnmatch(path.name, pattern) and size > float(max_mb) * 1024 * 1024:
                msg = "%s 体积 %.1f MB 超过阈值 %s MB (%s)" % (
                    path.name,
                    size / (1024.0 * 1024.0),
                    max_mb,
                    rule.get("note", ""),
                )
                warnings.append(msg)
                out(prefix, "WARNING: " + msg)
    checksums = out_dir / "checksums.txt"
    checksums.write_bytes(
        "".join("%s  %s\n" % (e["sha256"], e["name"]) for e in entries).encode("utf-8")
    )
    report = {
        "generated_by": "tools/package/package_common.py",
        "files": entries,
        "total_bytes": sum(e["size"] for e in entries),
        "warnings": warnings,
    }
    (out_dir / "artifact-sizes.json").write_bytes(
        (json.dumps(report, ensure_ascii=False, indent=2) + "\n").encode("utf-8")
    )


def add_tar_file(tar, src, arcname, mode=0o644, mtime=None):
    src = Path(src)
    info = tarfile.TarInfo(arcname)
    info.size = src.stat().st_size
    info.mtime = int(mtime if mtime is not None else src.stat().st_mtime)
    info.mode = mode
    info.uid = 0
    info.gid = 0
    info.uname = ""
    info.gname = ""
    with open(str(src), "rb") as fh:
        tar.addfile(info, fh)


def add_tar_dir(tar, arcname, mode=0o755, mtime=0):
    info = tarfile.TarInfo(arcname)
    info.type = tarfile.DIRTYPE
    info.size = 0
    info.mtime = int(mtime)
    info.mode = mode
    info.uid = 0
    info.gid = 0
    info.uname = ""
    info.gname = ""
    tar.addfile(info)


def add_tar_bytes(tar, arcname, data, mode=0o644, mtime=0):
    import io

    info = tarfile.TarInfo(arcname)
    info.size = len(data)
    info.mtime = int(mtime)
    info.mode = mode
    info.uid = 0
    info.gid = 0
    info.uname = ""
    info.gname = ""
    tar.addfile(info, io.BytesIO(data))


def add_tree_to_tar(tar, src_root, arc_prefix=".", file_modes=None, default_mode=0o644):
    """将目录树加入 tar；目录 0755、普通文件 0644，可通过 file_modes 覆盖。

    file_modes 的 key 使用相对 src_root 的 posix 路径（如 bin/eui）。
    """
    src_root = Path(src_root)
    file_modes = file_modes or {}
    prefix = arc_prefix.rstrip("/")
    if prefix:
        add_tar_dir(tar, prefix, mtime=int(src_root.stat().st_mtime))
    for dirpath, dirnames, filenames in os.walk(str(src_root)):
        dirnames.sort()
        filenames.sort()
        current = Path(dirpath)
        rel_dir = current.relative_to(src_root)
        if str(rel_dir) == ".":
            arc_dir = prefix if prefix else "."
        else:
            rel_posix = rel_dir.as_posix()
            arc_dir = ("%s/%s" % (prefix, rel_posix)) if prefix else ("./" + rel_posix)
            if not arc_dir.startswith("."):
                arc_dir = arc_dir
            add_tar_dir(tar, arc_dir, mtime=int(current.stat().st_mtime))
        for name in filenames:
            fpath = current / name
            rel_file = (rel_dir / name).as_posix()
            if str(rel_dir) == ".":
                rel_file = name
            mode = file_modes.get(rel_file, default_mode)
            if prefix:
                arc_file = "%s/%s" % (prefix, rel_file)
            else:
                arc_file = "./" + rel_file
            add_tar_file(tar, fpath, arc_file, mode=mode)


def write_unix_bundle(
    prefix,
    package_root,
    bundle_dir_name,
    tarball_path,
    eui_bin,
    version,
    et_version,
    extra_info=None,
    et_core_dir=None,
):
    """构建 Linux 无头发行包（eui（内嵌前端）+ 可选内置 core/ + 示例配置 + BUILD_INFO）。"""
    package_root = Path(package_root)
    package_root.mkdir(parents=True, exist_ok=True)
    stage = package_root / bundle_dir_name
    if stage.exists():
        shutil.rmtree(str(stage))
    stage.mkdir(parents=True, exist_ok=True)
    shutil.copy2(str(eui_bin), str(stage / "eui"))
    try:
        os.chmod(str(stage / "eui"), 0o755)
    except OSError:
        pass
    core_files = []
    if et_core_dir is not None:
        core_files = copy_et_core_runtime(prefix, et_core_dir, stage / "core")
    write_text_lf(
        stage / "eui.toml.example",
        """# 复制为 eui.toml 后按需修改（环境变量 EUI_* 优先于 eui.toml）
[server]
host = "0.0.0.0"
port = 5666
base_uri = "/cgi/ThirdParty/EasyTier-EUI/index.cgi"
# https = true
# socket = "/tmp/easytier-eui.sock"
""",
    )
    info = {
        "name": bundle_dir_name,
        "version": version,
        "et_version": et_version,
        "eui_core": "bundled" if et_core_dir is not None else "external",
    }
    if extra_info:
        info.update(extra_info)
    write_build_info(stage / "BUILD_INFO.txt", info)
    core_note = (
        "内置 EasyTier core: core/easytier-core、core/easytier-cli（版本 %s）"
        % et_version
        if et_core_dir is not None
        else "未内置 EasyTier core：请将 easytier-core/easytier-cli 放入 core/ 或在界面下载安装"
    )
    write_text_lf(
        stage / "README.txt",
        """EasyTier-EUI %s (%s)

用法:
  cd %s && ./eui serve
  浏览器访问: http://127.0.0.1:5666/
  前端已内嵌到 eui 可执行文件；EUI_FRONTEND_DIR 可显式覆盖为外部目录
环境变量: EUI_HOST / EUI_PORT / EUI_BASE_URI / EUI_HOME / EUI_FRONTEND_DIR
%s
"""
        % (version, bundle_dir_name, bundle_dir_name, core_note),
    )
    tarball_path = Path(tarball_path)
    tarball_path.parent.mkdir(parents=True, exist_ok=True)
    if tarball_path.exists():
        tarball_path.unlink()
    with tarfile.open(str(tarball_path), "w:gz", format=tarfile.GNU_FORMAT) as tar:
        file_modes = {"eui": 0o755}
        for name in core_files:
            file_modes["core/%s" % name] = 0o755
        add_tree_to_tar(
            tar,
            stage,
            arc_prefix=bundle_dir_name,
            file_modes=file_modes,
        )
    out(prefix, "已生成: %s (%d B)" % (tarball_path, tarball_path.stat().st_size))
    return tarball_path
