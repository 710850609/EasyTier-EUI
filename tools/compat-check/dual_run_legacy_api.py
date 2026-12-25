#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""legacy-data API 双跑：同一批只读/解析 API 用例分别调用 Python 参考后端与 Rust 后端，
逐字段比对返回的 {code,data}，并输出 artifacts/verify-legacy-api-dualrun.json。

用法（Windows 可用 backend/.venv/Scripts/python.exe；依赖缺失时用 --pydeps 指向临时安装目录）:
  backend/.venv/Scripts/python.exe tools/compat-check/dual_run_legacy_api.py \
      --legacy-dir temp/EasyTier-EUI \
      --rust-bin rust/target/release/eui.exe \
      --pydeps C:/Users/.../eui-pydeps \
      --out artifacts/verify-legacy-api-dualrun.json

注意：只读取 legacy-dir，所有运行数据复制到隔离临时目录后修改，不会触碰原目录。
"""
import argparse
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[2]

CASES = [
    (
        "settings.sys_info_subset",
        "GET",
        "/api/settings/sys_info?keys=build_version,log_level,webview_debug,system_tray_enabled,"
        "update_notify_kernel,update_notify_app_level,access_password_enabled,local_access_auth,"
        "access_token_ttl,is_local",
        None,
    ),
    ("settings.get_log_level", "GET", "/api/settings/get_log_level", None),
    ("configs.list_config_files", "GET", "/api/configs/list_config_files", None),
    ("configs.get", "GET", "/api/configs/get?profile=linbo.toml", None),
    ("configs.get_toml", "GET", "/api/configs/get_toml?profile=linbo.toml", None),
    ("configs.get_share_config_str", "GET", "/api/configs/get_share_config_str?profile=linbo.toml", None),
    ("configs.parse_toml", "POST", "/api/configs/parse_toml", "parse_toml"),
    ("et_eui.get_release_info", "GET", "/api/et_eui/get_release_info", None),
    ("et_core.version_list", "GET", "/api/et_core/version_list", None),
    ("et_app.get_download_url", "GET", "/api/et_app/get_download_url?arch=x86_64&type=apk&prerelease=false", None),
    ("et_app.get_download_url_windows", "GET", "/api/et_app/get_download_url?arch=x64&type=exe&prerelease=false", None),
    ("stun.list_stun", "GET", "/api/stun/list_stun", None),
    ("stun.natmap_version", "GET", "/api/stun/natmap_version", None),
]


def free_port():
    s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    s.bind(("127.0.0.1", 0))
    port = s.getsockname()[1]
    s.close()
    return port


def copy_legacy_subset(src, dst):
    src = Path(src)
    dst = Path(dst)
    for d in ("config", "data", "logs", "core"):
        (dst / d).mkdir(parents=True, exist_ok=True)
    for name in ("eui.toml",):
        p = src / name
        if p.is_file():
            shutil.copy2(str(p), str(dst / name))
    for p in sorted((src / "config").glob("*")):
        if p.is_file():
            shutil.copy2(str(p), str(dst / "config" / p.name))
    allowed_data_files = {
        "setting.json",
        "et_run.json",
        "eui_release.json",
        "et_release.json",
        "eui_repo_stars.json",
        "github_proxy.json",
        "peer-check-result.json",
        "peer-txt-meta.json",
    }
    for p in sorted((src / "data").glob("*")):
        if p.is_file() and p.name in allowed_data_files:
            shutil.copy2(str(p), str(dst / "data" / p.name))
    stun_dir = src / "data" / "stun"
    if stun_dir.is_dir():
        for p in sorted(stun_dir.glob("stun*.json")):
            (dst / "data" / "stun").mkdir(parents=True, exist_ok=True)
            shutil.copy2(str(p), str(dst / "data" / "stun" / p.name))
    # 关闭 HTTPS 便于直接 HTTP 双跑；不改变其他 legacy 字段
    setting_path = dst / "data" / "setting.json"
    if setting_path.is_file():
        data = json.loads(setting_path.read_text(encoding="utf-8"))
        data["https_enabled"] = False
        setting_path.write_text(json.dumps(data, ensure_ascii=False, indent=4), encoding="utf-8")
    # 两边写入相同的确定性日志，供后续日志相关端点扩展
    (dst / "logs" / "app.log").write_text(
        "\n".join("legacy line %d" % i for i in range(100)) + "\n", encoding="utf-8"
    )


def normalize(value):
    return json.loads(json.dumps(value, ensure_ascii=False, sort_keys=True))


def body_for(case, legacy_file_text):
    if case[4] == "parse_toml":
        return {"toml": legacy_file_text}
    return None


def setup_python_backend(py_dir, pydeps):
    backend = ROOT / "backend"
    sys.path.insert(0, str(backend))
    if pydeps:
        sys.path.insert(0, str(Path(pydeps)))
    import utils.run_configs as rc

    rc.CONFIG_DIR = str(py_dir / "config")
    rc.CORE_DIR = str(py_dir / "core")
    rc.NATIVE_LIB_DIR = None
    rc.DATA_DIR = str(py_dir / "data")
    rc.LOG_DIR = str(py_dir / "logs")
    rc.FRONTEND_PATH = str(ROOT / "frontend" / "dist")
    rc.UPGRADE_SCRIPT_PATH = str(py_dir / "upgrade.bat")
    rc.EUI_CONFIG_FILE = str(py_dir / "eui.toml")
    rc.IS_ANDROID = False
    rc._run_mode = 0
    rc._is_inited_evn = True
    from locales import set_lang

    set_lang("zh_CN")
    from http_dispatcher.dispatcher import http_handle

    return http_handle


def py_call(http_handle, method, path, body):
    parsed = urlsplit(path)
    data = None
    content_type = ""
    if body is not None:
        data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        content_type = "application/json"
    env = {
        "REQUEST_METHOD": method,
        "REQUEST_URI": path,
        "QUERY_STRING": parsed.query,
        "REMOTE_ADDR": "127.0.0.1",
        "HTTP_HOST": "127.0.0.1:5666",
        "CONTENT_TYPE": content_type,
        "CONTENT_LENGTH": str(len(data) if data else 0),
    }
    resp = http_handle(
        base_uri="/",
        body_data=data,
        cgi_module=False,
        accept_language="zh-CN",
        request_env=env,
    )
    if getattr(resp, "file", None):
        return {"status": resp.status_code, "file": True}
    return {"status": resp.status_code, "body": normalize(resp.json)}


def start_rust_server(rust_bin, rs_dir, port):
    env = os.environ.copy()
    env["EUI_HOME"] = str(rs_dir)
    env["EUI_HOST"] = "127.0.0.1"
    env["EUI_PORT"] = str(port)
    env["EUI_BASE_URI"] = "/"
    env["EUI_LOG_LEVEL"] = "warn"
    proc = subprocess.Popen(
        [str(rust_bin), "serve"],
        cwd=str(ROOT),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
    )
    deadline = time.time() + 15
    ready = False
    logs = []
    while time.time() < deadline:
        if proc.poll() is not None:
            break
        try:
            with urllib.request.urlopen(
                "http://127.0.0.1:%d/api/settings/sys_info?keys=build_version" % port,
                timeout=1,
            ) as resp:
                if resp.status == 200:
                    ready = True
                    break
        except Exception:
            time.sleep(0.1)
    if not ready:
        try:
            proc.terminate()
            out, _ = proc.communicate(timeout=5)
            logs.append(out)
        except Exception:
            proc.kill()
        raise RuntimeError("rust eui serve not ready: " + "\n".join(logs))
    return proc


def rs_call(port, method, path, body):
    data = None
    headers = {"Accept-Language": "zh-CN"}
    if body is not None:
        data = json.dumps(body, ensure_ascii=False).encode("utf-8")
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(
        "http://127.0.0.1:%d%s" % (port, path),
        data=data,
        headers=headers,
        method=method,
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            raw = resp.read()
            return {"status": resp.status, "body": normalize(json.loads(raw.decode("utf-8")))}
    except urllib.error.HTTPError as exc:
        raw = exc.read()
        try:
            parsed = json.loads(raw.decode("utf-8"))
        except Exception:
            parsed = {"raw": raw.decode("utf-8", errors="replace")}
        return {"status": exc.code, "body": normalize(parsed)}


def first_diff(a, b, path=""):
    if type(a) is not type(b):
        return "%s: type %s != %s" % (path or "$", type(a).__name__, type(b).__name__)
    if isinstance(a, dict):
        keys = sorted(set(a.keys()) | set(b.keys()))
        for k in keys:
            if k not in a:
                return "%s.%s: missing in python" % (path, k)
            if k not in b:
                return "%s.%s: missing in rust" % (path, k)
            d = first_diff(a[k], b[k], "%s.%s" % (path, k))
            if d:
                return d
        return None
    if isinstance(a, list):
        if len(a) != len(b):
            return "%s: len %d != %d" % (path, len(a), len(b))
        for i, (x, y) in enumerate(zip(a, b)):
            d = first_diff(x, y, "%s[%d]" % (path, i))
            if d:
                return d
        return None
    if a != b:
        return "%s: %r != %r" % (path, a, b)
    return None


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--legacy-dir", default=str(ROOT / "temp" / "EasyTier-EUI"))
    ap.add_argument("--rust-bin", default=str(ROOT / "rust" / "target" / "release" / "eui.exe"))
    ap.add_argument("--pydeps", default=os.environ.get("EUI_PY_DEPS", ""))
    ap.add_argument("--out", default=str(ROOT / "artifacts" / "verify-legacy-api-dualrun.json"))
    args = ap.parse_args()

    legacy_dir = Path(args.legacy_dir)
    rust_bin = Path(args.rust_bin)
    if not legacy_dir.is_dir():
        print("legacy dir not found: %s" % legacy_dir, file=sys.stderr)
        return 1
    if not rust_bin.is_file():
        print("rust binary not found: %s" % rust_bin, file=sys.stderr)
        return 1

    root = Path(tempfile.mkdtemp(prefix="eui-legacy-dualrun-"))
    try:
        py_dir = root / "python"
        rs_dir = root / "rust"
        copy_legacy_subset(legacy_dir, py_dir)
        copy_legacy_subset(legacy_dir, rs_dir)
        legacy_file_text = (legacy_dir / "config" / "linbo.toml").read_text(encoding="utf-8")

        http_handle = setup_python_backend(py_dir, args.pydeps)
        port = free_port()
        proc = start_rust_server(rust_bin, rs_dir, port)
        results = []
        try:
            for name, method, path, body_kind in CASES:
                body = body_for((name, method, path, body_kind, body_kind), legacy_file_text)
                py_resp = py_call(http_handle, method, path, body)
                rs_resp = rs_call(port, method, path, body)
                diff = first_diff(py_resp, rs_resp)
                # 列表端点按 profile 排序消除文件系统枚举顺序差异
                if diff and name == "configs.list_config_files":
                    py_sorted = dict(py_resp)
                    rs_sorted = dict(rs_resp)
                    data = py_resp.get("body", {}).get("data")
                    if isinstance(data, list):
                        py_sorted["body"]["data"] = sorted(data, key=lambda x: x.get("profile", ""))
                    data = rs_resp.get("body", {}).get("data")
                    if isinstance(data, list):
                        rs_sorted["body"]["data"] = sorted(data, key=lambda x: x.get("profile", ""))
                    diff = first_diff(py_sorted, rs_sorted)
                results.append(
                    {
                        "name": name,
                        "method": method,
                        "path": path,
                        "pass": diff is None,
                        "diff": diff or "",
                        "python": py_resp,
                        "rust": rs_resp,
                    }
                )
                print("[%s] %s%s" % ("PASS" if diff is None else "FAIL", name, "" if diff is None else " :: " + diff))
        finally:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except Exception:
                proc.kill()

        passed = sum(1 for r in results if r["pass"])
        report = {
            "legacy_dir": str(legacy_dir),
            "count": len(results),
            "pass": passed,
            "fail": len(results) - passed,
            "cases": results,
        }
        out_path = Path(args.out)
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(
            json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
        )
        print("SUMMARY pass=%d fail=%d -> %s" % (passed, len(results) - passed, out_path))
        return 0 if passed == len(results) else 1
    finally:
        shutil.rmtree(root, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
