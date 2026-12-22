#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import json
import logging
import os
import platform
import shutil
import sys
import tarfile
import tempfile
import threading
import time
import zipfile
from pathlib import Path

import utils.github_util as github_util
from actions import services
from et_adapters import get_facade, ffi_adapter, et_util
from http_dispatcher.dispatcher import HttpException, HttpResponse
from locales import get_message
from utils import run_configs, et_run_info
from utils.async_task import InstallCoreTask
from utils.validators import Validator

logger = logging.getLogger(__name__)

def set_log_level(params:dict, *args, **kwargs):
    params = params or {}
    log_level = params.get("level", 'error')
    et_run_info.set_log_level(log_level)
    get_facade().change_log_level(log_level)
    # services.change_log_level(log_level)

ET_RELEASE_CACHE_FILE = 'et_release.json'
# 缓存有效期 3 分钟，与 eui_release.json 保持一致。GitHub 未认证 API 限额仅
# 60 次/小时，该值在「数据新鲜度」与「配额消耗」之间取折中。
ET_RELEASE_CACHE_TTL = 1000 * 60 * 3

_et_release_refresh_lock = threading.Lock()


def _empty_et_release_info() -> dict:
    return {'update_time': 0, 'total_download': 0, 'versions': []}


# 限流退避：GitHub 未认证 API 限额 60 次/小时。一旦触发限流，
# 在退避窗口内不再发起请求，避免每次前端轮询都白白消耗一次配额。
_ET_BACKOFF_UNTIL = 0.0
_ET_BACKOFF_SECONDS = 10 * 60


def _read_et_release_cache(release_file: Path):
    if not os.path.exists(release_file):
        return None
    try:
        with open(release_file, "r", encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        logger.warning('读取内核 release 缓存失败, 忽略缓存文件', exc_info=True)
        return None


def _fetch_et_release_info() -> dict:
    cur_time = int(time.time() * 1000)
    total_download = 0
    versions = []
    release_info = {'update_time': cur_time, 'total_download': total_download, 'versions': versions}
    releases = github_util.get_api('https://api.github.com/repos/EasyTier/EasyTier/releases?per_page=100')
    if not releases:
        return release_info
    for item in releases:
        item_download_count = 0
        assets = {}
        ver = item.get('name')
        info = {'version': ver, 'prerelease': item['prerelease'], 'download_count': item_download_count, 'assets': assets, 'changelog': item.get('body')}
        versions.append(info)
        for asset in item['assets']:
            download_count = asset.get('download_count', 0)
            item_download_count += download_count
            total_download += download_count
            filename = asset.get('name')
            need_platform = ['linux', 'windows', 'macos']
            need_arch = ['x86_64', 'x86', 'aarch64', 'armv7', 'riscv64']
            if filename.startswith('easytier-') and filename.endswith(f'.zip'):
                # 只取核心包 只适配部分平台架构
                # Nightly 版本规则是 easytier-windows-x86_64-v2.7.0.zip、 easytier-linux-aarch64-v2.7.0.zip
                platform_arch = filename.replace('easytier-', '').replace(f'.zip', '').replace(f'-{ver}', '')
                t_p_a = platform_arch.split('-')
                if t_p_a[0] in need_platform and t_p_a[1] in need_arch:
                    assets[platform_arch] = {'download_url': asset.get('browser_download_url', ''), 'download_count': download_count}
            elif filename.startswith('app-') and filename.endswith('-release.apk'):
                # 只取安卓应用包
                platform_arch = filename.replace('app-', '').replace('release.', '')
                assets[platform_arch] = {'download_url': asset.get('browser_download_url', ''), 'download_count': download_count}
            elif filename.startswith('easytier-gui') :
                # 只取gui包
                rel_ver = ver.replace('v', '')
                platform_arch = filename.replace(f'easytier-gui_{rel_ver}_', '')
                platform_arch = platform_arch.replace(f'easytier-gui-{rel_ver}-1.', '') # 针对rpm包 特殊处理 easytier-gui-2.6.4-1.x86_64.rpm
                platform_arch = platform_arch.replace(f'-setup', '') # 针对exe包 特殊处理 easytier-gui_2.6.4_x86-setup.exe
                platform_arch = platform_arch.replace('.', '-')
                assets[platform_arch] = {'download_url': asset.get('browser_download_url', ''), 'download_count': download_count}

        info['download_count'] = item_download_count
    release_info['total_download'] = total_download
    return release_info


def _is_rate_limited(e: BaseException) -> bool:
    """判断异常是否为 GitHub API 限流。

    ``github_util.get_api`` 在直连失败后会依次尝试代理，全部失败时抛出的是
    最后一次异常，其消息形如 ``403 Client Error: rate limit exceeded for url: ...``。
    同时兜底检查 ``response.status_code``，兼容 requests 的 HTTPError。
    """
    text = str(e).lower()
    if 'rate limit' in text or '403' in text or '429' in text:
        return True
    resp = getattr(e, 'response', None)
    return getattr(resp, 'status_code', None) in (403, 429)


def _refresh_et_release_cache(release_file: Path) -> dict:
    global _ET_BACKOFF_UNTIL
    if time.time() < _ET_BACKOFF_UNTIL:
        logger.info('内核 release 请求处于限流退避期，跳过本次刷新')
        cached = _read_et_release_cache(release_file)
        return cached if cached and cached.get('versions') else _empty_et_release_info()
    try:
        release_info = _fetch_et_release_info()
    except Exception as e:
        logger.warning('获取内核 GitHub release 信息失败', exc_info=True)
        # 命中限流则进入退避窗口，避免持续消耗配额
        if _is_rate_limited(e):
            _ET_BACKOFF_UNTIL = time.time() + _ET_BACKOFF_SECONDS
            logger.warning('GitHub API 限流，%d 秒内不再请求', _ET_BACKOFF_SECONDS)
        # 失败时不要覆盖已有缓存：写入空结果会让「内核可选版本」列表长期为空
        cached = _read_et_release_cache(release_file)
        if cached and cached.get('versions'):
            logger.info('沿用磁盘旧缓存，避免覆盖有效数据')
            return cached
        return _empty_et_release_info()
    # 空结果同样不应覆盖有效缓存
    if not release_info.get('versions'):
        cached = _read_et_release_cache(release_file)
        if cached and cached.get('versions'):
            logger.warning('本次获取结果为空，保留磁盘旧缓存')
            return cached
    try:
        with open(release_file, "w", encoding="utf-8") as f:
            f.write(json.dumps(release_info, ensure_ascii=False, indent=2))
    except OSError:
        logger.warning('写入内核 release 缓存失败', exc_info=True)
    return release_info


def _refresh_et_release_cache_in_background(release_file: Path) -> None:
    if not _et_release_refresh_lock.acquire(blocking=False):
        return

    def _worker():
        try:
            _refresh_et_release_cache(release_file)
        finally:
            _et_release_refresh_lock.release()

    threading.Thread(target=_worker, daemon=True, name='et-release-info-refresh').start()


def get_release_info(params: dict, *args, **kwargs) -> dict:
    params = params or {}
    refresh = params.get('refresh', 'false').lower() == 'true'
    release_file = Path(run_configs.data_dir()).joinpath(ET_RELEASE_CACHE_FILE)

    release_info = _read_et_release_cache(release_file)
    cur_diff_time = int(time.time() * 1000) - (release_info or {}).get('update_time', 0)
    is_fresh = release_info is not None and cur_diff_time < ET_RELEASE_CACHE_TTL

    if release_info is not None and is_fresh and not refresh:
        logger.info(f'上次刷新时间距离当前时间仅隔 {cur_diff_time} ms, 直接返回上次刷新结果')
        return release_info

    if release_info is not None and not refresh:
        logger.info(f'内核 release 缓存已过期 {cur_diff_time} ms, 返回旧数据并后台刷新')
        _refresh_et_release_cache_in_background(release_file)
        return release_info

    # 无任何缓存（首次启动）：立即返回空数据并后台拉取，避免阻塞请求
    if release_info is None and not refresh:
        logger.info('内核 release 缓存不存在, 返回空数据并后台刷新')
        _refresh_et_release_cache_in_background(release_file)
        return _empty_et_release_info()

    with _et_release_refresh_lock:
        cached = _read_et_release_cache(release_file)
        if cached is not None and not refresh:
            cached_diff = int(time.time() * 1000) - cached.get('update_time', 0)
            if cached_diff < ET_RELEASE_CACHE_TTL:
                return cached
        return _refresh_et_release_cache(release_file)

def version_list(params: dict, *args, **kwargs):
    release_info = get_release_info(params)
    # 减少返回数据量
    for ver in release_info.get('versions', []):
        ver.pop('assets', None)
        ver.pop('changelog', None)
    return release_info

def version_changelog(params: dict, *args, **kwargs):
    params = params or {}
    select_ver, _ = Validator.not_empty(params, 'version', 'validate.version_required')
    release_info = get_release_info({})
    changelog = ''
    for ver in release_info.get('versions', []):
        if ver.get('version') == select_ver:
            changelog = ver.get('changelog')
            break
    return changelog

def install(data, *args, **kwargs):
    et_version = data['version']
    if not et_version:
        raise HttpException(get_message('download.id_required', param='version'))
    arch = __get_arch()
    sys_platform = 'linux' if sys.platform == 'linux' else ('windows' if sys.platform == 'win32' else 'macos')
    sys_platform = 'android' if run_configs.IS_ANDROID else sys_platform
    task = InstallCoreTask(data or {})
    task.update_progress(0, get_message('download.preparing'))
    task.start(_do_install, et_version, arch, sys_platform)
    return HttpResponse(data={'install_id': task.install_id})


def get_install_progress(params: dict, *args, **kwargs):
    install_id = params.get('install_id', '')
    if not install_id:
        raise HttpException(get_message('download.id_required', param='install_id'))
    progress = InstallCoreTask.load(install_id)
    if progress is None:
        raise HttpException(get_message('download.task_not_found', id=install_id))
    return HttpResponse(data=progress)


def _do_install(task: InstallCoreTask, et_version, arch, sys_platform):
    if get_facade().et_mode == 'ffi':
        __install_ffi(task, et_version, arch, sys_platform)
    else:
        __install_et_core(task, et_version, arch, sys_platform)
    task.set_completed(get_message('download.install_completed'))

def __get_arch():
    machine = platform.machine()
    machine = machine.lower()
    arch_map = {
        'amd64': 'x86_64',
        'x86_64': 'x86_64',
        'aarch64': 'aarch64',
        'arm64': 'aarch64',  # macOS 叫 arm64，Linux 叫 aarch64
        'i386': 'x86',
        'i686': 'x86',
        'armv7l': 'armv7',
    }
    return arch_map.get(machine, machine)

def __unzip(zip_file, unzip_dir):
    unzip_temp_dir = f"{unzip_dir}/{int(time.time())}"
    logger.info(f"解压: {zip_file} -> {unzip_temp_dir}")
    with zipfile.ZipFile(zip_file, 'r') as zf:
        # zf.extractall(unzip_temp_dir)
        for info in zf.infolist():
            # 🔴 关键：统一转换为系统分隔符，再处理
            # zipfile 读取的 filename 可能是 / 或 \，统一用 /
            normalized_path = info.filename.replace('\\', '/')            
            # 构建本地文件系统路径（自动适应 Windows/Unix）
            local_path = os.path.join(unzip_temp_dir, *normalized_path.split('/'))            
            if info.is_dir():
                os.makedirs(local_path, exist_ok=True)
            else:
                os.makedirs(os.path.dirname(local_path), exist_ok=True)
                with zf.open(info) as src, open(local_path, 'wb') as dst:
                    dst.write(src.read())
    logger.info(f"解压完成: {zip_file} -> {unzip_temp_dir}")
    return unzip_temp_dir

def __install_et_core(task: InstallCoreTask, et_version, arch, sys_platform):
    url = f"https://github.com/easyTier/easytier/releases/download/{et_version}/easytier-{sys_platform}-{arch}-{et_version}.zip"
    versions = get_release_info({}).get('versions', [])
    for ver in versions:
        if ver.get('version') == et_version:
            download_url = ''
            if et_version != 'Nightly':
                download_url = ver.get('assets', {}).get(f'{sys_platform}-{arch}', {}).get('download_url', '')
            else:
                for asset_ver, asset in ver.get('assets', {}).items():
                    if asset_ver.startswith(f'{sys_platform}-{arch}'):
                        download_url = asset.get('download_url', '')
                        break
            if download_url:
                url = download_url
                break

    logger.info(f"内核下载地址: {url}")
    core_dir = run_configs.core_dir()
    run_configs.data_dir()
    output_dir = os.path.join(run_configs.data_dir(), 'download')
    zip_file = f'{output_dir}/easytier-{sys_platform}-{arch}-{et_version}.zip'

    task.update_progress(5, get_message('download.downloading_core'))

    def on_download_progress(percent, desc):
        mapped = 5 + int(percent * 0.75)
        task.update_progress(mapped, get_message('download.downloading_core') + f' ({desc or f"{percent}%"})')

    github_util.download_release_file(url, zip_file, progress_callback=on_download_progress)
    task.update_progress(80, get_message('download.merging_package'))
    unzip_temp_dir = __unzip(zip_file, os.path.join(run_configs.data_dir(), 'download', 'temp'))

    stop_profiles = services.stop_all()
    task.update_progress(90, get_message('download.merging_package'))
    for item in Path(os.path.join(unzip_temp_dir, f'easytier-{sys_platform}-{arch}')).iterdir():
        dst = os.path.join(core_dir, item.name)
        shutil.move(str(item), dst)
        if sys.platform != 'win32':
            # unzip 出来是 rw-r--r-- ，需要添加执行权限
            import stat
            os.chmod(dst, os.stat(dst).st_mode | stat.S_IEXEC)
        logger.info(f"移动: {item.name}")
    Path(zip_file).unlink()
    shutil.rmtree(unzip_temp_dir)
    if et_version == 'Nightly':
        # Nightly 版本，设置版本号，避免通过 命令获取得到数字版本
        get_facade().set_version(et_version)
    else:
        get_facade().set_version(None)
    logger.info(f'安装{et_version}版本成功')
    for profile in stop_profiles:
        logger.info(f'启动配置：{profile}')
        services.start({'profile': profile})

def __install_ffi(task: InstallCoreTask, et_version, arch, sys_platform):
    services.stop_all()
    logger.info(f"停止所有服务")
    ffi_dir = run_configs.core_dir()
    build_in_vers = ffi_adapter.get_built_in_version()
    task.update_progress(5, get_message('download.downloading_core'))
    if et_util.normalize_version(build_in_vers) == et_util.normalize_version(et_version):
        shutil.rmtree(ffi_dir)
        get_facade().set_version(None)
        task.update_progress(95, get_message('download.merging_package'))
        logger.info(f'选择内置FFI版本：{et_version}，无需下载，已删除旧FFI文件。重启后生效')
        task.set_completed(get_message('download.install_completed'))
        return
    ffi_version = et_version
    if ffi_version == 'Nightly':
        ffi_version = ffi_version.lower()
    ffi_url = f"https://github.com/710850609/easytier-ffi/releases/download/{ffi_version}/easytier-ffi-{sys_platform}-{arch}-{ffi_version}.tar.gz"
    logger.info(f"FFI 下载地址: {ffi_url}")
    download_file = os.path.join(run_configs.data_dir(), "download", f"easytier-ffi-{sys_platform}.tar.gz")
    if os.path.exists(download_file):
        os.remove(download_file)

    def on_download_progress(percent, desc):
        mapped = 5 + int(percent * 0.75)
        task.update_progress(mapped, get_message('download.downloading_core') + f' ({desc or f"{percent}%"})')

    github_util.download_release_file(ffi_url, download_file, progress_callback=on_download_progress)
    if os.path.getsize(download_file) == 0:
        os.remove(download_file)
        raise HttpException(get_message('download.download_failed'))

    ffi_lib_name = ffi_adapter.get_ffi_lib_name()
    os.makedirs(ffi_dir, exist_ok=True)
    ffi_path = os.path.join(ffi_dir, ffi_lib_name)
    logger.info(f"FFI 保存路径: {ffi_path}")

    task.update_progress(80, get_message('download.merging_package'))
    extract_dir = tempfile.mkdtemp(prefix="ffi_extract_")
    try:
        with tarfile.open(download_file, "r:gz") as tar:
            tar.extractall(extract_dir, filter='data')
        extracted_so = None
        for root, dirs, files in os.walk(extract_dir):
            for f in files:
                if f == ffi_lib_name:
                    extracted_so = os.path.join(root, f)
                    break
            if extracted_so:
                break
        if not extracted_so:
            raise HttpException(f"FFI .tar.gz 中未找到 {ffi_lib_name}")
        logger.info(f"解压完成，找到: {extracted_so}")
        if os.path.exists(ffi_path):
            os.remove(ffi_path)
        shutil.copy2(extracted_so, ffi_path)
        os.chmod(ffi_path, 0o555)
        get_facade().set_version(et_version)
        logger.info(f'FFI {et_version} 安装成功，重启后生效')
    finally:
        shutil.rmtree(extract_dir, ignore_errors=True)
        os.remove(download_file)