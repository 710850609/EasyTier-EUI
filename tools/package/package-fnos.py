#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""飞牛 fnOS .fpk 统一打包脚本（本地 / GitHub Actions 共用）。

一份核心脚本负责：
- 可选构建 `eui`（默认 `--no-default-features --features cgi,embed-frontend`）
- 同步/构建前端 `frontend/dist` 与用户版 `frontend/dist-user` 并分别内嵌到各自 `eui` 二进制
- 按统一 ET 版本准备并内置 `easytier-core` / `easytier-cli`
- 生成标准版 `EasyTier-EUI` 与用户版 `EasyTier-EUI.User`（`--appname both`），包内不再外置 `frontend/`
- `auto` 模式下有签名证书 + fnpack 时签名，否则输出无签名容器
- 写入 `<out-dir>/BUILD_INFO.txt`

用法：
  python3 tools/package/package-fnos.py --appname both --arch x86_64
  python3 tools/package/package-fnos.py --appname both --arch aarch64 \
      --version 3.0.020701-123456 --et-version 2.7.1 --target aarch64-unknown-linux-musl
  python3 tools/package/package-fnos.py --eui-bin path/to/eui-standard \
      --user-eui-bin path/to/eui-user --et-core-dir /path/to/et \
      --sign-mode unsigned --out-dir artifacts/fnos
"""

import argparse
import base64
import os
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    ROOT,
    add_tar_dir,
    add_tar_file,
    add_tree_to_tar,
    apply_frontend_embed_env,
    cargo_build,
    copy_tree,
    ensure_frontend,
    ensure_frontend_user,
    fail,
    feature_enabled,
    load_version_defaults,
    out,
    prepare_et_core,
    resolve_build_version,
    resolve_et_version,
    write_artifact_manifest,
    write_build_info,
    write_text_lf,
)

PREFIX = "package-fnos"
APPNAMES_ALL = ["EasyTier-EUI", "EasyTier-EUI.User"]


def normalize_arch(raw):
    value = str(raw).strip().lower()
    mapping = {
        "x86_64": ("x86_64", "x86", "x86_64-unknown-linux-musl"),
        "amd64": ("x86_64", "x86", "x86_64-unknown-linux-musl"),
        "aarch64": ("aarch64", "arm", "aarch64-unknown-linux-musl"),
        "arm64": ("aarch64", "arm", "aarch64-unknown-linux-musl"),
        "riscv64": ("riscv64", "riscv64", "riscv64gc-unknown-linux-musl"),
    }
    if value in mapping:
        return mapping[value]
    return value, value, ""


def replace_manifest_line(text, key, value):
    pattern = re.compile(r"(?m)^(\s*%s\s*=).*$" % re.escape(key))
    return pattern.sub(lambda m: m.group(1) + value, text, count=1)


def stage_app_with_platform(
    work_dir,
    appname,
    platform,
    template_root,
    eui_bin,
    et_core_dir,
    version,
    et_version,
    change_notes,
):
    stage = Path(work_dir) / appname
    stage.mkdir(parents=True, exist_ok=True)
    app_dir = stage / "app"
    (app_dir / "bin").mkdir(parents=True, exist_ok=True)
    (app_dir / "ui" / "images").mkdir(parents=True, exist_ok=True)

    for name in ("ICON.PNG", "ICON_256.PNG"):
        shutil.copy2(str(Path(template_root) / name), str(stage / name))
    for name in ("cmd", "config", "i18n", "wizard"):
        copy_tree(Path(template_root) / name, stage / name)
    cmd_dir = stage / "cmd"
    for item in cmd_dir.iterdir():
        if item.is_file():
            try:
                os.chmod(str(item), 0o755)
            except OSError:
                pass
    copy_tree(
        Path(template_root) / "app" / "ui" / "images",
        app_dir / "ui" / "images",
    )
    shutil.copy2(
        str(Path(template_root) / "app" / "ui" / "config"),
        str(app_dir / "ui" / "config"),
    )
    shutil.copy2(str(Path(template_root) / "manifest"), str(stage / "manifest"))

    shutil.copy2(str(eui_bin), str(app_dir / "bin" / "eui"))
    try:
        os.chmod(str(app_dir / "bin" / "eui"), 0o755)
    except OSError:
        pass

    core_files = ["bin/eui"]
    if et_core_dir is not None:
        for name in ("easytier-core", "easytier-cli"):
            src = Path(et_core_dir) / name
            if not src.is_file():
                fail(PREFIX, "EasyTier core 目录缺少 %s: %s" % (name, et_core_dir))
            shutil.copy2(str(src), str(app_dir / "bin" / name))
            try:
                os.chmod(str(app_dir / "bin" / name), 0o755)
            except OSError:
                pass
            core_files.append("bin/%s" % name)

    manifest_path = stage / "manifest"
    manifest = manifest_path.read_text(encoding="utf-8", errors="replace")
    manifest = manifest.replace("\r\n", "\n")
    manifest = replace_manifest_line(manifest, "version", version)
    manifest = replace_manifest_line(manifest, "platform", platform)
    manifest = replace_manifest_line(manifest, "os_min_version", "1.1.8")
    if change_notes:
        safe_notes = change_notes.replace("\r\n", "\n").replace("`", "\\`")
        manifest = replace_manifest_line(manifest, "changelog", " `" + safe_notes + "`")
    manifest_path.write_bytes(manifest.encode("utf-8"))

    base_uri = "/cgi/ThirdParty/%s/index.cgi" % appname
    config_path = app_dir / "ui" / "config"
    config_text = config_path.read_text(encoding="utf-8", errors="replace")
    config_text = config_text.replace("\r\n", "\n")
    config_text = config_text.replace(
        "/cgi/ThirdParty/EasyTier-EUI.User/index.cgi", base_uri
    ).replace("/cgi/ThirdParty/EasyTier-EUI/index.cgi", base_uri)
    write_text_lf(config_path, config_text)

    index_cgi = app_dir / "ui" / "index.cgi"
    write_text_lf(
        index_cgi,
        """#!/bin/sh
# Rust EasyTier-EUI CGI 入口（package-fnos.py 生成）
DIR="$(cd "$(dirname "$0")" && pwd)"
APPDEST="$(cd "$DIR/.." && pwd)"
APPNAME="${TRIM_APPNAME:-$(basename "$APPDEST")}"
if [ "$APPNAME" = "target" ]; then
  APPNAME="$(basename "$(dirname "$APPDEST")")"
fi
export TRIM_APPNAME="${TRIM_APPNAME:-$APPNAME}"
export TRIM_APPDEST="${TRIM_APPDEST:-/var/apps/$APPNAME/target}"
export TRIM_PKGVAR="${TRIM_PKGVAR:-/var/apps/$APPNAME/var}"
export TRIM_SHARE_DIR="${TRIM_SHARE_DIR:-/var/apps/$APPNAME/shares/$APPNAME}"
export EUI_BASE_URI="${EUI_BASE_URI:-%s}"
if [ -f "$APPDEST/bin/eui" ] && [ ! -x "$APPDEST/bin/eui" ]; then
  chmod +x "$APPDEST/bin/eui" 2>/dev/null || true
fi
exec "$APPDEST/bin/eui" cgi
"""
        % base_uri,
    )
    try:
        os.chmod(str(index_cgi), 0o755)
    except OSError:
        pass
    return stage, core_files


def resolve_fnpack(arg_fnpack, work_dir):
    candidates = []
    if arg_fnpack:
        candidates.append(Path(arg_fnpack))
    env_fnpack = os.environ.get("FNPACK", "").strip()
    if env_fnpack:
        candidates.append(Path(env_fnpack))
    candidates.extend(
        [
            ROOT / "fnpack",
            ROOT / "fnpack-1.3.4-linux-amd64",
        ]
    )
    for candidate in candidates:
        if candidate.is_file():
            try:
                os.chmod(str(candidate), 0o755)
            except OSError:
                pass
            return candidate
    url = os.environ.get(
        "FNPACK_URL", "https://static2.fnnas.com/fnpack/fnpack-1.3.4-linux-amd64"
    )
    target = Path(work_dir) / "fnpack"
    part = Path(str(target) + ".part")
    out(PREFIX, "下载 fnpack: %s" % url)
    attempts = 4
    timeout = 90
    retry_delays = (3, 8, 20)
    for attempt in range(1, attempts + 1):
        if part.exists():
            part.unlink()
        try:
            request = urllib.request.Request(
                url, headers={"User-Agent": "EasyTier-EUI-package-fnos/1.0"}
            )
            with urllib.request.urlopen(request, timeout=timeout) as resp:
                with open(str(part), "wb") as fh:
                    shutil.copyfileobj(resp, fh)
            if part.stat().st_size <= 0:
                raise RuntimeError("下载内容为空")
            os.chmod(str(part), 0o755)
            os.replace(str(part), str(target))
            return target
        except Exception as exc:
            if part.exists():
                part.unlink()
            if attempt >= attempts:
                fail(
                    PREFIX,
                    "无法获取 fnpack（已重试 %d 次）: %s" % (attempts, exc),
                )
            delay = retry_delays[min(attempt - 1, len(retry_delays) - 1)]
            out(
                PREFIX,
                "下载 fnpack 失败（第 %d/%d 次）: %s，%d 秒后重试"
                % (attempt, attempts, exc, delay),
            )
            time.sleep(delay)
    return target


def create_unsigned_fpk(stage, appname, out_path, core_files):
    stage = Path(stage)
    app_dir = stage / "app"
    file_modes = {path: 0o755 for path in core_files}
    file_modes["ui/index.cgi"] = 0o755
    app_tgz = stage / "app.tgz"
    with tarfile.open(str(app_tgz), "w:gz", format=tarfile.GNU_FORMAT) as tar:
        add_tree_to_tar(
            tar,
            app_dir,
            arc_prefix=".",
            file_modes=file_modes,
            default_mode=0o644,
        )
    out_path = Path(out_path)
    if out_path.exists():
        out_path.unlink()
    out_path.parent.mkdir(parents=True, exist_ok=True)
    with tarfile.open(str(out_path), "w:gz", format=tarfile.GNU_FORMAT) as tar:
        add_tar_file(tar, app_tgz, "app.tgz", mode=0o644)
        add_tar_file(tar, stage / "manifest", "manifest", mode=0o644)
        add_tar_file(tar, stage / "ICON.PNG", "ICON.PNG", mode=0o644)
        add_tar_file(tar, stage / "ICON_256.PNG", "ICON_256.PNG", mode=0o644)
        for name in ("cmd", "config", "i18n", "wizard"):
            file_modes = None
            if name == "cmd":
                cmd_dir = stage / "cmd"
                file_modes = {
                    item.name: 0o755
                    for item in cmd_dir.iterdir()
                    if item.is_file()
                }
            add_tree_to_tar(
                tar,
                stage / name,
                arc_prefix=name,
                file_modes=file_modes,
                default_mode=0o644,
            )
        add_tar_dir(tar, "META-INF", mode=0o755)


def create_signed_fpk(
    stage,
    appname,
    out_path,
    fnpack,
    key_file,
    crt_file,
    work_dir,
):
    env = os.environ.copy()
    try:
        subprocess.run(
            [str(fnpack), "cert", "import", "-key", str(key_file), "-crt", str(crt_file)],
            cwd=str(ROOT),
            env=env,
            check=True,
        )
    except subprocess.CalledProcessError as exc:
        fail(PREFIX, "fnpack cert import 失败 (exit %s)" % exc.returncode)
    except OSError as exc:
        fail(PREFIX, "无法执行 fnpack: %s" % exc)
    try:
        subprocess.run(
            [str(fnpack), "build", "--directory", "%s/" % appname],
            cwd=str(work_dir),
            env=env,
            check=True,
        )
    except subprocess.CalledProcessError as exc:
        fail(PREFIX, "fnpack build 失败 (exit %s)" % exc.returncode)
    except OSError as exc:
        fail(PREFIX, "无法执行 fnpack: %s" % exc)
    produced = Path(work_dir) / (appname + ".fpk")
    if not produced.is_file():
        fail(PREFIX, "fnpack 未生成 %s" % produced)
    out_path = Path(out_path)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(str(produced), str(out_path))
    return out_path


def main():
    load_version_defaults()
    parser = argparse.ArgumentParser(description="EasyTier-EUI fnOS fpk 统一打包")
    parser.add_argument("--eui-bin", default="",
                        help="标准版已有 eui 二进制（需启用 embed-frontend；跳过 cargo 构建）")
    parser.add_argument("--user-eui-bin", default="",
                        help="用户版已有 eui 二进制（需内嵌 dist-user；跳过 cargo 构建）")
    parser.add_argument("--version", dest="build_version", default=None,
                        help="已解析完整版本号覆盖（留空由 EUI_APP_VERSION/EUI_ET_VERSION/EUI_PRERELEASE 自动生成）")
    parser.add_argument("--et-version", default=None, help="EasyTier 内核版本")
    parser.add_argument("--appname", default="EasyTier-EUI",
                        choices=APPNAMES_ALL + ["both"], help="标准版/用户版/both")
    parser.add_argument("--arch", default="x86_64", help="x86_64/aarch64/riscv64")
    parser.add_argument("--target", default="", help="Rust target（默认按 arch 推导）")
    parser.add_argument("--features", default="cgi,embed-frontend",
                        help="eui cargo features（默认 cgi,embed-frontend）")
    parser.add_argument("--skip-build", action="store_true", help="跳过 cargo 构建")
    parser.add_argument("--offline", action="store_true", help="cargo --offline")
    parser.add_argument("--frontend-dist", default=str(ROOT / "frontend" / "dist"))
    parser.add_argument("--user-frontend-dist", default=str(ROOT / "frontend" / "dist-user"),
                        help="用户版前端 dist（BASE_URI=/cgi/ThirdParty/EasyTier-EUI.User/index.cgi）")
    parser.add_argument("--build-frontend", action="store_true", help="强制重新构建前端")
    parser.add_argument("--skip-frontend", action="store_true", help="跳过前端资源")
    parser.add_argument("--et-core-dir", default="", help="已有 EasyTier core/cli 目录")
    parser.add_argument("--et-zip", default="", help="EasyTier release zip 缓存路径")
    parser.add_argument("--skip-et-core", action="store_true", help="不内置 EasyTier core")
    parser.add_argument("--out-dir", default=str(ROOT / "artifacts" / "fnos"))
    parser.add_argument("--sign-mode", choices=["auto", "sign", "unsigned"],
                        default=os.environ.get("FNPACK_SIGN", "auto"))
    parser.add_argument("--fnpack", default="", help="fnpack 可执行文件路径")
    parser.add_argument("--key", default=os.environ.get("FNPACK_KEY", ""), help="签名证书 key")
    parser.add_argument("--crt", default=os.environ.get("FNPACK_CRT", ""), help="签名证书 crt")
    parser.add_argument("--change-notes", default=os.environ.get("CHANGE_NOTES", ""),
                        help="manifest changelog 文案")
    args = parser.parse_args()

    et_version = resolve_et_version(args.et_version)
    build_version = resolve_build_version(
        args.build_version, prefix=PREFIX, et_version=et_version
    )
    arch, platform, default_target = normalize_arch(args.arch)
    target = args.target.strip() or default_target
    appnames = APPNAMES_ALL if args.appname == "both" else [args.appname]
    env = os.environ.copy()
    env["EUI_BUILD_VERSION"] = build_version
    env["EUI_ET_VERSION"] = et_version

    out(PREFIX, "版本: version=%s et_version=%s arch=%s app=%s" % (
        build_version, et_version, arch, ",".join(appnames)
    ))

    if not feature_enabled(args.features, "embed-frontend"):
        fail(PREFIX, "fnOS 包要求前端内嵌，--features 必须包含 embed-frontend")

    def resolve_bin_arg(label, raw):
        if not raw:
            return None
        path = Path(raw)
        if not path.is_absolute() and not path.is_file():
            candidate = ROOT / path
            if candidate.is_file():
                path = candidate
        if not path.is_file():
            fail(PREFIX, "%s 不存在: %s" % (label, raw))
        return path

    need_standard = "EasyTier-EUI" in appnames
    need_user = "EasyTier-EUI.User" in appnames
    eui_bins = {}
    standard_explicit = resolve_bin_arg("--eui-bin", args.eui_bin)
    user_explicit = resolve_bin_arg("--user-eui-bin", args.user_eui_bin)
    if standard_explicit:
        eui_bins["EasyTier-EUI"] = standard_explicit
    if user_explicit:
        eui_bins["EasyTier-EUI.User"] = user_explicit
    build_standard = need_standard and "EasyTier-EUI" not in eui_bins
    build_user = need_user and "EasyTier-EUI.User" not in eui_bins
    building_any = build_standard or build_user
    if args.skip_frontend and building_any:
        fail(PREFIX, "fnOS 前端内嵌构建需要前端产物，不能使用 --skip-frontend")
    if args.skip_build and building_any:
        missing = []
        if build_standard:
            missing.append("--eui-bin")
        if build_user:
            missing.append("--user-eui-bin")
        fail(PREFIX, "缺少 %s 或请去掉 --skip-build" % "/".join(missing))
    if building_any and not target:
        fail(PREFIX, "无法推导 Rust target，请传入 --target")

    out_dir = Path(args.out_dir)
    if not out_dir.is_absolute():
        out_dir = ROOT / out_dir
    out_dir.mkdir(parents=True, exist_ok=True)

    with tempfile.TemporaryDirectory(prefix="eui-fnos-pkg-") as tmp:
        work = Path(tmp)
        if build_standard:
            frontend = ensure_frontend(
                PREFIX, args.frontend_dist, args.build_frontend, False, env
            )
            build_env = apply_frontend_embed_env(
                PREFIX, env.copy(), frontend, args.features, True
            )
            built = cargo_build(
                PREFIX,
                "eui",
                args.features,
                target=target,
                profile="release",
                offline=args.offline,
                env=build_env,
                bin_name="eui",
            )
            saved = work / "eui-standard"
            shutil.copy2(str(built), str(saved))
            try:
                os.chmod(str(saved), 0o755)
            except OSError:
                pass
            eui_bins["EasyTier-EUI"] = saved
        if build_user:
            user_frontend = ensure_frontend_user(
                PREFIX, args.user_frontend_dist, args.build_frontend, env
            )
            build_env = apply_frontend_embed_env(
                PREFIX, env.copy(), user_frontend, args.features, True
            )
            built = cargo_build(
                PREFIX,
                "eui",
                args.features,
                target=target,
                profile="release",
                offline=args.offline,
                env=build_env,
                bin_name="eui",
            )
            saved = work / "eui-user"
            shutil.copy2(str(built), str(saved))
            try:
                os.chmod(str(saved), 0o755)
            except OSError:
                pass
            eui_bins["EasyTier-EUI.User"] = saved
        for appname in appnames:
            if appname not in eui_bins:
                fail(PREFIX, "缺少 %s 对应的 eui 二进制" % appname)

        et_core_dir = prepare_et_core(
            PREFIX,
            et_version,
            arch,
            args.et_core_dir or os.environ.get("ET_CORE_DIR", ""),
            args.et_zip or os.environ.get("ET_ZIP", ""),
            work,
            allow_download=True,
            skip=args.skip_et_core,
        )

        key_file = Path(args.key) if args.key else ROOT / "developer.key"
        crt_file = Path(args.crt) if args.crt else ROOT / "developer.crt"
        key_b64 = (os.environ.get("FN_DEVELOPER_KEY_BASE64") or "").strip()
        crt_b64 = (os.environ.get("FN_DEVELOPER_CRT_BASE64") or "").strip()
        if bool(key_b64) != bool(crt_b64):
            fail(PREFIX, "FN_DEVELOPER_KEY_BASE64 与 FN_DEVELOPER_CRT_BASE64 必须同时提供")
        if key_b64:
            key_file = work / "developer.key"
            try:
                key_file.write_bytes(base64.b64decode("".join(key_b64.split())))
            except Exception as exc:
                fail(PREFIX, "FN_DEVELOPER_KEY_BASE64 解码失败: %s" % exc)
        if crt_b64:
            crt_file = work / "developer.crt"
            try:
                crt_file.write_bytes(base64.b64decode("".join(crt_b64.split())))
            except Exception as exc:
                fail(PREFIX, "FN_DEVELOPER_CRT_BASE64 解码失败: %s" % exc)

        fnpack_bin = None
        actually_sign = False
        if args.sign_mode == "sign":
            if os.name == "nt":
                fail(PREFIX, "Windows 无法直接执行 Linux fnpack；请在 WSL/Linux 中签名或使用 --sign-mode unsigned")
            actually_sign = True
        elif args.sign_mode == "auto":
            actually_sign = (
                os.name != "nt"
                and key_file.is_file()
                and crt_file.is_file()
            )
        if actually_sign:
            if not key_file.is_file() or not crt_file.is_file():
                fail(PREFIX, "缺少签名文件: key=%s crt=%s" % (key_file, crt_file))
            fnpack_bin = resolve_fnpack(args.fnpack, work)
            out(PREFIX, "签名模式: key=%s crt=%s fnpack=%s" % (key_file, crt_file, fnpack_bin))
        else:
            out(PREFIX, "使用未签名 fpk 容器（sign-mode=%s）" % args.sign_mode)

        outputs = []
        for appname in appnames:
            template = ROOT / appname
            if not (template / "manifest").is_file():
                fail(PREFIX, "fnOS 模板缺失: %s/manifest" % template)
            app_work = work / ("stage-" + appname)
            app_work.mkdir(parents=True, exist_ok=True)
            stage, core_files = stage_app_with_platform(
                app_work,
                appname,
                platform,
                template,
                eui_bins[appname],
                et_core_dir,
                build_version,
                et_version,
                args.change_notes,
            )
            target_fpk = out_dir / (
                "%s-fnos-%s-%s.fpk" % (appname, arch, build_version)
            )
            if actually_sign:
                create_signed_fpk(
                    stage,
                    appname,
                    target_fpk,
                    fnpack_bin,
                    key_file,
                    crt_file,
                    app_work,
                )
            else:
                create_unsigned_fpk(stage, appname, target_fpk, core_files)
            outputs.append(target_fpk)
            out(PREFIX, "已生成: %s (%d B)" % (target_fpk, target_fpk.stat().st_size))

    write_build_info(
        out_dir / "BUILD_INFO.txt",
        {
            "version": build_version,
            "et_version": et_version,
            "arch": arch,
            "target": target,
            "apps": ",".join(appnames),
            "features": args.features,
            "frontend_embed": "true",
            "user_frontend_base": "/cgi/ThirdParty/EasyTier-EUI.User/index.cgi"
            if "EasyTier-EUI.User" in appnames
            else "",
            "signed": "true" if actually_sign else "false",
            "artifacts": ",".join(p.name for p in outputs),
        },
    )
    write_artifact_manifest(PREFIX, out_dir)
    out(PREFIX, "打包完成: version=%s et_version=%s out=%s" % (
        build_version, et_version, out_dir
    ))


if __name__ == "__main__":
    main()
