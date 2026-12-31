#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import json
import logging
import os
import shutil
import sys
import time
import zipfile
from pathlib import Path

import tomlkit

from actions import et_eui
from actions.peers import get_peer_source
from et_adapters import get_facade
from http_dispatcher import auth
from http_dispatcher.dispatcher import HttpException, HttpResponse
from locales import get_message
from utils import run_configs, github_util, log_util, app_settings, et_run_info

logger = logging.getLogger(__name__)

# 应用更新提醒档位（进阶式）：off < stable < prerelease（prerelease 同时包含稳定版提醒）
APP_NOTIFY_LEVELS = ('off', 'stable', 'prerelease')
DEFAULT_APP_NOTIFY_LEVEL = 'prerelease'

def _app_notify_level():
    """读取应用更新提醒档位，兼容旧版的两个布尔开关"""
    level = app_settings.get('update_notify_app_level')
    if level in APP_NOTIFY_LEVELS:
        return level
    if not app_settings.get('update_notify_stable', True):
        return 'off'
    if app_settings.get('update_notify_prerelease', True):
        return 'prerelease'
    return 'stable'

def sys_info(params=None, *args, **kwargs):
    params = params or {}
    client_ip = (kwargs or {}).get('client_ip')
    keys_param = params.get('keys')
    if keys_param:
        keys = [k.strip() for k in keys_param.split(',') if k.strip()]
    else:
        keys = None

    def _platform():
        if run_configs.is_fn_system():
            return 'trim'
        if run_configs.IS_ANDROID:
            return 'android'
        if run_configs.is_openwrt():
            return 'openwrt'
        return sys.platform

    def _https_supported():
        return not run_configs.is_fn_system() and not run_configs.is_openwrt()

    def _install_path():
        return str(Path(run_configs.log_dir()).parent.resolve())

    def _et_version():
        try:
            ver = get_facade().get_version()
            dash_idx = ver.find('-')
            return ver[:dash_idx] if dash_idx > 0 else ver
        except Exception:
            logger.exception('获取内核版本失败')
            return ''

    def _et_log_level():
        try:
            return et_run_info.get_log_level()
        except Exception:
            logger.exception('获取内核日志级别失败')
            return 'error'

    getters = {
        'build_version': run_configs.build_version,
        'install_path': _install_path,
        'platform': _platform,
        'for_user': lambda: run_configs.is_fn_system() and run_configs.DEFAULT_TRIM_APPNAME == 'EasyTier-EUI.User',
        'is_docker': run_configs.is_docker,
        'log_level': get_log_level,
        'et_version': lambda: f'{_et_version()}',
        'et_log_level': _et_log_level,
        'peer_source_list': get_peer_source,
        'webview_debug': lambda: app_settings.get('webview_debug', False),
        'ignore_ssl_errors': lambda: app_settings.get('ignore_ssl_errors', False),
        'system_tray_enabled': lambda: app_settings.get('system_tray_enabled', True),
        'update_notify_kernel': lambda: app_settings.get('update_notify_kernel', True),
        'update_notify_app_level': _app_notify_level,
        'access_password_enabled': auth.is_enabled,
        'local_access_auth': auth.is_local_auth_enabled,
        'access_token_ttl': auth.get_token_ttl,
        'is_local': lambda: auth.is_local_ip(client_ip),
        'https_available': _https_supported,
        'https_enabled': lambda: _https_supported() and app_settings.get('https_enabled', False),
    }

    # 重字段（需访问 GitHub，耗时且可能超时），仅在显式传入 keys 时才返回，避免拖慢默认请求
    heavy_getters = {
        'release_info': lambda: et_eui.get_release_info({'refresh': 'false', 'no_assets': 'true'}) or {},
        'repo_stars': lambda: et_eui.get_repo_stars({'refresh': 'false'}) or {},
    }

    if keys is None:
        result = {}
        for key, getter in getters.items():
            result[key] = getter()
        return result

    all_getters = {**getters, **heavy_getters}
    return {key: all_getters[key]() for key in keys if key in all_getters}

def github_mirrors(params:dict, *args, **kwargs):
    try:
        params = params or {}
        refresh = params.get('refresh', 'false').lower() == 'true'
        url_list = github_util.get_proxy_urls(refresh=refresh)
        url_list = [ {**item, 'label': item.get('url').replace('https://', '')} for item in url_list]
        return url_list
    except Exception as e:
        logging.warning(f"读取代理配置失败: {e}")
        raise HttpException(get_message('settings.proxy_config_failed', error=str(e))) from e

def release_eui_config(params=None, *args, **kwargs):
    if run_configs.is_fn_system() or run_configs.is_openwrt():
        raise HttpException(get_message('settings.current_system_not_support'))
    eui_config_file = run_configs.EUI_CONFIG_FILE
    if os.path.exists(eui_config_file):
        return get_message('settings.eui_config_file_exists', path=eui_config_file)
    doc = {
        'server': {
            'host': '0.0.0.0',
            'port': 5666,
            }
        }
    with open(eui_config_file, "w", encoding="utf-8") as f:
        f.write(tomlkit.dumps(doc))
        logging.info(f"生成配置文件: {eui_config_file}")
        if sys.platform != 'win32':
            os.chmod(eui_config_file, 0o666)
    return get_message('settings.eui_config_released', path=eui_config_file)

def delete_cache(params=None, *args, **kwargs):
    download_path = Path(run_configs.data_dir(), 'download')
    total_bytes = _delete_dir(download_path)
    logging.info(f"删除缓存目录: {download_path}, 累计删除 {total_bytes} 字节")
    tasks_path = Path(run_configs.data_dir(), 'tasks')
    total_bytes += _delete_dir(tasks_path)
    logging.info(f"删除任务目录: {tasks_path}, 累计删除 {total_bytes} 字节")
    if total_bytes == 0:
        return get_message('settings.cache_cleared')
    units = ["B", "KB", "MB", "GB", "TB"]
    i = 0
    while total_bytes >= 1024 and i < len(units) - 1:
        total_bytes /= 1024
        i += 1
    size = f"{total_bytes:.2f} {units[i]}"
    logging.info(f"删除缓存目录: {download_path}, 任务目录: {tasks_path}, 累计删除 {size}")
    return get_message('settings.cache_deleted', size=size)

def _delete_dir(delete_path: Path):
    total_bytes = 0
    if delete_path.exists():
        for entry in delete_path.rglob('*'):
            try:
                if entry.is_file() and not entry.is_symlink():
                    total_bytes += entry.stat().st_size
            except (OSError, PermissionError):
                pass
    shutil.rmtree(delete_path, ignore_errors=True)
    return total_bytes

def delete_log(params=None, *args, **kwargs):
    log_path = Path(run_configs.log_dir())
    total_bytes = 0
    keep_names = {'app.log', 'app_kt.log', 'easytier_py.log', 'easytier_py_crash.log', 'easytier_py_stderr.log'}
    if log_path.exists():
        for entry in log_path.iterdir():
            if entry.is_dir():
                try:
                    total_bytes += _delete_dir(entry)
                except (OSError, PermissionError):
                    pass
            elif entry.is_file():
                try:
                    total_bytes += entry.stat().st_size
                    if entry.name in keep_names:
                        entry.write_text('', encoding='utf-8')
                    else:
                        entry.unlink()
                except (OSError, PermissionError):
                    if entry.name in keep_names:
                        try:
                            entry.write_text('', encoding='utf-8')
                        except (OSError, PermissionError):
                            pass
    if total_bytes == 0:
        return get_message('settings.logDeleted')
    units = ["B", "KB", "MB", "GB", "TB"]
    i = 0
    size = total_bytes
    while size >= 1024 and i < len(units) - 1:
        size /= 1024
        i += 1
    size_str = f"{size:.2f} {units[i]}"
    logging.info(f"清空日志目录: {log_path}, 累计释放 {size_str}")
    return get_message('settings.log_deleted', size=size_str)

def download_log(params=None, *args, **kwargs):
    log_path = Path(run_configs.log_dir())
    if not log_path.exists():
        raise HttpException(get_message('settings.log_not_found'))
    download_dir = Path(run_configs.data_dir(), 'download')
    download_dir.mkdir(parents=True, exist_ok=True)
    zip_name = f"easytier_eui_logs_{time.strftime('%Y%m%d_%H%M%S')}.zip"
    zip_path = download_dir / zip_name
    try:
        with zipfile.ZipFile(zip_path, 'w', zipfile.ZIP_DEFLATED) as zf:
            for entry in sorted(log_path.rglob('*')):
                if not entry.is_file() or entry.is_symlink():
                    continue
                try:
                    zf.write(entry, arcname=str(entry.relative_to(log_path)))
                except (OSError, PermissionError):
                    continue
    except Exception as e:
        zip_path.unlink(missing_ok=True)
        raise HttpException(get_message('settings.log_zip_failed', error=str(e))) from e
    return HttpResponse(file=str(zip_path), download_name=zip_name, mime_type='application/zip')

def get_log_level(params=None, *args, **kwargs):
    return app_settings.get('log_level', 'warn')

def set_log_level(params=None, *args, **kwargs):
    params = params or {}
    log_level = params.get('log_level', 'info').upper()
    try:
        if run_configs.IS_ANDROID:
            from java import jclass
            MainActivity = jclass(run_configs.ANDROID_MAIN_ACTIVITY)
            manager = MainActivity.getEasyTierManager()
            if manager is not None:
                manager.setLogLevel(log_level)
    except Exception as e:
        logger.exception(f"fail to set android log level: {e}")
    excluded_console = run_configs.is_docker()
    log_util.set_log_level(log_level, None, excluded_console)
    app_settings.save('log_level', log_level.lower())

def set_webview_debug(params=None, *args, **kwargs):
    params = params or {}
    enabled = params.get('enabled', False)
    app_settings.save('webview_debug', enabled)
    try:
        if run_configs.IS_ANDROID:
            from java import jclass
            MainActivity = jclass(run_configs.ANDROID_MAIN_ACTIVITY)
            MainActivity.setWebviewDebug(enabled)
    except Exception as e:
        logger.exception(f"fail to set android webview debug: {e}")

def set_ignore_ssl_errors(params=None, *args, **kwargs):
    params = params or {}
    enabled = params.get('enabled', False)
    app_settings.save('ignore_ssl_errors', enabled)
    try:
        if run_configs.IS_ANDROID:
            from java import jclass
            MainActivity = jclass(run_configs.ANDROID_MAIN_ACTIVITY)
            MainActivity.setIgnoreSslErrors(enabled)
    except Exception as e:
        logger.exception(f"fail to set android ignore ssl errors: {e}")

def set_https_enabled(params=None, *args, **kwargs):
    params = params or {}
    enabled = params.get('enabled', False)
    if run_configs.is_fn_system() or run_configs.is_openwrt():
        raise HttpException(get_message('settings.current_system_not_support'))
    # 先尝试生成证书，成功后再持久化开关，避免生成失败时留下不一致状态
    if enabled:
        from utils import https_cert
        try:
            https_cert.ensure_cert(force=True)
        except Exception as e:
            raise HttpException(get_message('settings.https_cert_failed', error=str(e))) from e
    app_settings.save('https_enabled', enabled)
    return {'enabled': enabled}

def set_system_tray_enabled(params=None, *args, **kwargs):
    params = params or {}
    enabled = params.get('enabled', True)
    app_settings.save('system_tray_enabled', enabled)

def set_update_notify_kernel(params=None, *args, **kwargs):
    params = params or {}
    enabled = params.get('enabled', True)
    app_settings.save('update_notify_kernel', enabled)

def set_update_notify_app_level(params=None, *args, **kwargs):
    params = params or {}
    level = str(params.get('level', DEFAULT_APP_NOTIFY_LEVEL)).lower()
    if level not in APP_NOTIFY_LEVELS:
        level = DEFAULT_APP_NOTIFY_LEVEL
    app_settings.save('update_notify_app_level', level)

# def enabled_start_recovery(params=None, *args, **kwargs):
#     params = params or {}
#     enabled = params.get('enabled', False)
#     if enabled != app_settings.get('enabled_start_recovery', False):
#         app_settings.save('enabled_start_recovery', enabled)

def shutdown(params=None, *args, **kwargs):
    import os
    import threading
    logging.info("Received shutdown request, exiting...")

    def do_exit():
        time.sleep(0.5)
        os._exit(0)

    threading.Thread(target=do_exit, daemon=True).start()
    return {"status": "success", "message": get_message('settings.shutting_down')}

def restart_web(params=None, *args, **kwargs):
    import threading
    from http_dispatcher import http_server
    logging.info("Received restart web service request...")
    if run_configs.is_openwrt():
        # OpenWrt 由 uhttpd 托管，不存在进程内 TCP 服务可重启；安全 no-op。
        return {"status": "success", "message": get_message('settings.restarting')}

    def do_restart():
        # 延迟片刻，确保重启响应已返回给客户端
        time.sleep(0.5)
        try:
            http_server.restart()
        except Exception as e:
            logger.exception(f"重启 Web 服务失败: {e}")

    threading.Thread(target=do_restart, daemon=True).start()
    return {"status": "success", "message": get_message('settings.restarting')}