#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import json
import logging
import os
import platform
import re as _re
import shutil
import sys
import tarfile
import threading
import time
import zipfile
from pathlib import Path

import actions.configs as configs
import utils.common_util as common_util
import utils.github_util as github_util
from http_dispatcher.dispatcher import HttpResponse
from locales import get_message
from utils import run_configs
from utils.async_task import DownloadTask, UpdateTask

logger = logging.getLogger(__name__)

def update(params: dict, *args, **kwargs):
    params = params or {}
    ver_tag = params.get('ver_tag', '')
    if ver_tag not in ('release', 'prerelease'):
        raise HttpResponse(get_message('update.invalid_version_tag', ver_tag=ver_tag))
    if kwargs.get('request_uri', '').startswith('/cgi/ThirdParty/EasyTier-EUI.User/'):
        raise HttpResponse(get_message('update.lite_not_supported'))

    task = UpdateTask(params)
    task.update_progress(0, get_message('update.init_task'))
    task.start(_do_update, ver_tag)
    return HttpResponse(data={'update_id': task.update_id})


def _do_update(task: UpdateTask, ver_tag: str):
    task.update_progress(5, get_message('update.fetch_info'))
    download_url, filename, version = __get_download_url(ver_tag == 'release')
    task.set_update_version(version)
    download_dir = os.path.join(run_configs.data_dir(), 'download')
    download_file = os.path.join(download_dir, filename)

    if not os.path.exists(download_file):
        task.update_progress(5, get_message('update.downloading'))

        def on_download_progress(percent, desc):
            mapped = 5 + int(percent * 0.66)
            task.update_progress(mapped, get_message('update.downloading') + f'({desc or f"{percent}%"})')

        github_util.download_release_file(download_url, download_file, progress_callback=on_download_progress)
    else:
        task.update_progress(71, get_message('update.cached_skip_download'))

    extract_dir = os.path.join(download_dir, 'temp', str(int(time.time())))
    if run_configs.is_fn_system():
        task.update_progress(75, get_message('update.extracting'))
        os.makedirs(extract_dir, exist_ok=True)
        with tarfile.open(download_file, 'r:gz') as tar:
            tar.extractall(path=extract_dir)
        app_dir = os.path.join(extract_dir, 'app')
        with tarfile.open(os.path.join(extract_dir, 'app.tgz'), 'r:gz') as tar:
            tar.extractall(path=app_dir)

        task.update_progress(85, get_message('update.updating_backend'))
        backend_path = Path(run_configs.core_dir()).parent.joinpath('backend')
        shutil.copytree(os.path.join(app_dir, 'backend'), backend_path, dirs_exist_ok=True)
        logger.info(f"更新backend： {backend_path}")

        task.update_progress(92, get_message('update.updating_frontend'))
        frontend_path = Path(run_configs.core_dir()).parent.joinpath('frontend')
        shutil.copytree(os.path.join(app_dir, 'frontend'), frontend_path, dirs_exist_ok=True)
        logger.info(f"更新frontend： {frontend_path}")

        task.update_progress(97, get_message('update.installing_deps'))
        cmd = f"{backend_path}/.venv/bin/pip install --no-index --find-links={backend_path}/wheels -r {backend_path}/requirements-base.txt"
        common_util.run_cmd(cmd)
        logger.info(f"安装依赖完成")
        logger.info(f"更新到 {ver_tag} 版本完成")
        task.set_completed(get_message('update.update_completed', ver_tag=ver_tag))
    elif run_configs.IS_ANDROID:
        task.update_progress(78, get_message('update.extracting'))
        task.set_file_path(download_file)
        task.set_completed(get_message('update.completed'))
    else:
        # task.update_progress(72, '正在停止服务...')
        # services.stop_all()

        task.update_progress(78, get_message('update.extracting'))
        _extract_package(download_file, extract_dir)

        task.update_progress(90, get_message('update.copying_files'))
        app_path = Path(run_configs.core_dir()).parent
        shutil.copytree(os.path.join(extract_dir, 'EasyTier-EUI'), app_path.joinpath('_update'), dirs_exist_ok=True)
        upgrade_script = run_configs.upgrade_script_path()
        script_name = os.path.basename(upgrade_script)
        persistent_script = os.path.join(str(app_path), script_name)
        shutil.copy2(upgrade_script, persistent_script)

        task.update_progress(97, get_message('update.starting_upgrade_script'))
        if sys.platform != 'win32':
            cmd = ['sh', persistent_script, str(app_path)]
        else:
            cmd = [persistent_script, str(app_path)]
        logger.info(f"执行升级脚本：{' '.join(cmd)}")
        import subprocess as _sp
        import time as _time
        _clean_env = _clean_env_for_upgrade()
        if sys.platform != 'win32':
            _sp.Popen(cmd, start_new_session=True,
                      stdout=_sp.DEVNULL, stderr=_sp.DEVNULL,
                      cwd=str(app_path), env=_clean_env)
        else:
            _sp.Popen(cmd, stdout=_sp.DEVNULL, stderr=_sp.DEVNULL,
                      cwd=str(app_path), env=_clean_env)
        logger.info("升级脚本已脱离当前进程启动，即将退出当前进程")
        task.set_completed(get_message('update.completed'))
        import threading
        def _delayed_shutdown():
            _time.sleep(1)
            logging.shutdown()
            os._exit(0)
        threading.Thread(target=_delayed_shutdown, daemon=True).start()


def get_update_progress(params: dict, *args, **kwargs):
    update_id = params.get('update_id', '')
    if not update_id:
        raise HttpResponse(get_message('download.id_required', param='update_id'))
    progress = UpdateTask.load(update_id)
    if progress is None:
        raise HttpResponse(get_message('download.task_not_found', id=update_id))
    return HttpResponse(data=progress)

RELEASE_CACHE_FILE = 'eui_release.json'
# 缓存有效期 3 分钟。GitHub 未认证 API 限额仅 60 次/小时，
# 该值在「数据新鲜度」与「配额消耗」之间取折中。
RELEASE_CACHE_TTL = 1000 * 60 * 3

_release_refresh_lock = threading.Lock()


def _empty_release_info() -> dict:
    return {'update_time': 0, 'total_download': 0, 'stars': 0,
            'latest_release': {}, 'latest_prerelease': {}}


# 限流退避：GitHub 未认证 API 限额 60 次/小时。一旦触发限流，
# 在退避窗口内不再发起请求，避免每次前端轮询都白白消耗一次配额。
_EUI_BACKOFF_UNTIL = 0.0
_EUI_BACKOFF_SECONDS = 10 * 60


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


def _read_json_cache(cache_file: Path):
    if not os.path.exists(cache_file):
        return None
    try:
        with open(cache_file, "r", encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        logger.warning('读取本地缓存失败, 忽略缓存文件', exc_info=True)
        return None


def _strip_release_assets(release_info: dict) -> dict:
    for key in ('latest_release', 'latest_prerelease'):
        info = release_info.get(key)
        if isinstance(info, dict):
            info.pop('assets', None)
    return release_info


def _fetch_release_info() -> dict:
    """一次刷新同时拉取 releases 与 stars。

    GitHub REST 没有把两者放在同一响应的接口（releases 响应不含 stargazers_count），
    所以仍是两次 HTTP 请求，但合并到同一个刷新流程里：
    共用一次 TTL 判断、一把锁、一个缓存文件，避免两套 TTL 错开导致重复刷新。

    stars 获取失败不影响 releases 结果（反之亦然），互不阻塞。
    """
    cur_time = int(time.time() * 1000)
    release_info = _empty_release_info()
    release_info['update_time'] = cur_time

    # stars 单独失败不应导致整个刷新失败，先取再合并
    try:
        repo = github_util.get_api('https://api.github.com/repos/710850609/EasyTier-EUI')
        if isinstance(repo, dict):
            release_info['stars'] = int(repo.get('stargazers_count', 0) or 0)
    except Exception:
        logger.warning('获取仓库 stars 失败，本次仅刷新 release 信息', exc_info=True)

    releases = github_util.get_api('https://api.github.com/repos/710850609/EasyTier-EUI/releases?per_page=100')
    if not releases:
        return release_info
    total_download = 0
    for item in releases:
        item_download_count = 0
        assets = {}
        ver = item.get('name')
        is_latest_prerelease = item['prerelease'] and not release_info['latest_prerelease']
        is_latest_release = not item['prerelease'] and not release_info['latest_release']
        for asset in item['assets']:
            download_count = asset.get('download_count', 0)
            item_download_count += download_count
            total_download += download_count
            if is_latest_prerelease or is_latest_release:
                filename = asset.get('name')
                download_url = asset.get('browser_download_url')
                platform_arch = filename.replace('EasyTier-EUI-', '').replace(f'-{ver}', '').replace('.zip', '').replace('.fpk', '').replace('.apk', '')
                assets[platform_arch] = {'download_url': download_url, 'download_count': download_count}
                info = {'version': ver, 'download_count': item_download_count, 'assets': assets, 'changelog': item.get('body')}
                if is_latest_prerelease:
                    release_info['latest_prerelease'] = info
                elif is_latest_release:
                    release_info['latest_release'] = info
        release_info['total_download'] = total_download
    return release_info


def _refresh_release_cache(release_file: Path) -> dict:
    global _EUI_BACKOFF_UNTIL
    if time.time() < _EUI_BACKOFF_UNTIL:
        logger.info('EUI release 请求处于限流退避期，跳过本次刷新')
        cached = _read_json_cache(release_file)
        return cached if cached else _empty_release_info()
    try:
        release_info = _fetch_release_info()
    except Exception as e:
        logger.warning('获取 GitHub release 信息失败', exc_info=True)
        # 命中限流则进入退避窗口，避免持续消耗配额
        if _is_rate_limited(e):
            _EUI_BACKOFF_UNTIL = time.time() + _EUI_BACKOFF_SECONDS
            logger.warning('GitHub API 限流，%d 秒内不再请求', _EUI_BACKOFF_SECONDS)
        # 失败时不要覆盖已有缓存：写入空结果会让前端长期拿不到数据（一直 loading）。
        # 优先复用磁盘上的旧缓存，让 UI 至少显示上次成功的结果。
        cached = _read_json_cache(release_file)
        if cached:
            logger.info('沿用磁盘旧缓存，避免覆盖有效数据')
            return cached
        return _empty_release_info()
    # 空结果同样不应覆盖有效缓存（可能是限流或网络异常导致的空响应）
    if not release_info.get('versions') and not release_info.get('latest_release') \
            and not release_info.get('latest_prerelease'):
        cached = _read_json_cache(release_file)
        if cached and (cached.get('versions') or cached.get('latest_release')
                       or cached.get('latest_prerelease')):
            logger.warning('本次获取结果为空，保留磁盘旧缓存')
            return cached
    # stars 单独失败时（本次为 0）沿用旧值，避免「关于」页 Star 数闪成 0
    if not release_info.get('stars'):
        cached = _read_json_cache(release_file)
        if cached and cached.get('stars'):
            release_info['stars'] = cached['stars']
            logger.info('本次 stars 获取失败，沿用旧值 stars=%s', cached['stars'])
    try:
        with open(release_file, "w", encoding="utf-8") as f:
            f.write(json.dumps(release_info, ensure_ascii=False, indent=2))
    except OSError:
        logger.warning('写入 release 缓存失败', exc_info=True)
    return release_info


def _refresh_release_cache_in_background(release_file: Path) -> None:
    if not _release_refresh_lock.acquire(blocking=False):
        return

    def _worker():
        try:
            _refresh_release_cache(release_file)
        finally:
            _release_refresh_lock.release()

    threading.Thread(target=_worker, daemon=True, name='release-info-refresh').start()


def get_release_info(params: dict, *args, **kwargs):
    params = params or {}
    no_assets = params.get('no_assets', 'false').lower() == 'true'
    refresh = params.get('refresh', 'false').lower() == 'true'
    release_file = Path(run_configs.data_dir()).joinpath(RELEASE_CACHE_FILE)

    release_info = _read_json_cache(release_file)
    cur_diff_time = int(time.time() * 1000) - (release_info or {}).get('update_time', 0)
    is_fresh = release_info is not None and cur_diff_time < RELEASE_CACHE_TTL

    if release_info is not None and is_fresh and not refresh:
        logger.info(f'上次刷新时间距离当前时间仅隔 {cur_diff_time} ms, 直接返回上次刷新结果')
        return _strip_release_assets(release_info) if no_assets else release_info

    if release_info is not None and not refresh:
        logger.info(f'release 缓存已过期 {cur_diff_time} ms, 返回旧数据并后台刷新')
        _refresh_release_cache_in_background(release_file)
        return _strip_release_assets(release_info) if no_assets else release_info

    # 无任何缓存（首次启动）：立即返回空数据并后台拉取，避免阻塞请求
    if release_info is None and not refresh:
        logger.info('release 缓存不存在, 返回空数据并后台刷新')
        _refresh_release_cache_in_background(release_file)
        return _empty_release_info()

    with _release_refresh_lock:
        cached = _read_json_cache(release_file)
        if cached is not None and not refresh:
            cached_diff = int(time.time() * 1000) - cached.get('update_time', 0)
            if cached_diff < RELEASE_CACHE_TTL:
                return _strip_release_assets(cached) if no_assets else cached
        release_info = _refresh_release_cache(release_file)

    return _strip_release_assets(release_info) if no_assets else release_info


STARS_CACHE_FILE = 'eui_repo_stars.json'
STARS_EMPTY = {'stars': 0, 'update_time': 0}

# 说明：stars 已并入 eui_release.json，与 releases 共用一次刷新流程
# （见 _fetch_release_info）。旧的独立 stars 缓存/锁/刷新逻辑已移除，
# STARS_CACHE_FILE 仅保留用于识别历史遗留文件。


def get_repo_stars(params: dict, *args, **kwargs):
    """返回仓库 stars。

    stars 已并入 eui_release.json（与 releases 同一次刷新），这里直接读该缓存，
    不再单独发请求、不再维护独立的 TTL 与锁。参数 ``refresh`` 保留以兼容旧调用。
    """
    release_info = get_release_info({'no_assets': 'true'})
    return {'stars': int(release_info.get('stars', 0) or 0),
            'update_time': int(release_info.get('update_time', 0) or 0)}

def download_easytier_eui(params: dict, *args, **kwargs):
    if not params:
        raise HttpResponse(get_message('download.task_not_found'))
    platform = params.get('platform', '')
    arch = params.get('arch', '')
    profile = params.get('profile', '')
    if not platform or not arch:
        raise HttpResponse(get_message('download.id_required', param='platform/arch'))

    task = DownloadTask(params)
    task.update_progress(0, get_message('download.init_task'))
    task.start(_do_download_easytier_eui, platform, arch, profile)
    return HttpResponse(data={'download_id': task.download_id})


def get_download_progress(params: dict, *args, **kwargs):
    download_id = params.get('download_id', '')
    if not download_id:
        raise HttpResponse(get_message('download.id_required', param='download_id'))
    progress = DownloadTask.load(download_id)
    if progress is None:
        raise HttpResponse(get_message('download.task_not_found', id=download_id))
    progress.pop('file_path', None)
    # progress.pop('file_name', None)
    return HttpResponse(data=progress)


def download_result(params: dict, *args, **kwargs):
    download_id = params.get('download_id', '')
    if not download_id:
        raise HttpResponse(get_message('download.id_required', param='download_id'))
    progress = DownloadTask.load(download_id)
    if progress is None:
        raise HttpResponse(get_message('download.task_not_found', id=download_id))
    status = progress.get('status')
    if status == 0:
        raise HttpResponse(get_message('download.not_completed'))
    if status == 2:
        raise HttpResponse(get_message('download.failed', error=progress.get('description')))
    file_path = progress.get('file_path')
    file_name = progress.get('file_name')
    if not file_path or not os.path.exists(file_path):
        raise HttpResponse(get_message('download.file_not_found'))
    return HttpResponse(file=file_path, download_name=file_name)


def _do_download_easytier_eui(task: DownloadTask, platform: str, arch: str, profile: str):
    download_dir = os.path.join(run_configs.data_dir(), 'download')
    task.update_progress(5, get_message('download.fetching_version'))
    release_info = get_release_info({'refresh': 'false'})
    latest_release = release_info.get('latest_release', {})
    et_lite_version = latest_release.get('version', '')
    platform_arch_key = f'{platform}-{arch}'
    download_url = latest_release.get('assets', {}).get(platform_arch_key, {}).get('download_url', '')
    if not et_lite_version or not download_url:
        raise HttpResponse(get_message('download.resource_not_found', url=download_url))
    task.update_progress(10, get_message('download.preparing') + f' ({et_lite_version})')

    def on_download_progress(percent, desc):
        mapped = 10 + int(percent * 0.80)
        task.update_progress(mapped, get_message('download.progress', percent=percent, desc=desc or ''))

    et_lite_package = _get_et_eui_package_async(platform, arch, et_lite_version, download_dir, download_url=download_url, progress_callback=on_download_progress)

    if platform in ('fnos', 'android'):
        task.update_progress(95, get_message('download.preparing'))
        task.set_completed(et_lite_package, os.path.basename(et_lite_package))
    else:
        task.update_progress(90, get_message('download.merging_package'))
        et_lite_filename = Path(et_lite_package).name
        output_file = f"{download_dir}/temp/{et_lite_filename.replace('.zip', '_merge.zip')}"
        _merge_package(profile, et_lite_package, output_file, download_dir)
        task.update_progress(95, get_message('download.merging_package'))
        task.set_completed(output_file, et_lite_filename)


def _get_et_eui_package_async(platform: str, arch: str, et_lite_version: str, download_dir: str, download_url: str = None, progress_callback=None):
    support_platforms = ['windows', 'linux', 'linux-musl', 'macos', 'fnos', 'android']
    if platform not in support_platforms:
        raise HttpResponse(get_message('download.platform_not_supported', platform=platform, list_str=str(support_platforms)))
    support_arches = ['x86_64', 'aarch64', 'riscv64', 'armv7', 'arm64', 'arm', 'x86']
    if arch not in support_arches:
        raise HttpResponse(get_message('download.arch_not_supported', arch=arch, list_str=str(support_arches)))

    last_version = et_lite_version
    file_name = f"EasyTier-EUI-{platform}-{arch}-{last_version}.zip"
    if platform == 'fnos':
        file_name = file_name.replace('.zip', '.fpk')
    if platform == 'android':
        file_name = file_name.replace('.zip', '.apk')
    download_file = download_dir + '/' + file_name
    if Path(download_file).exists():
        logger.debug(f"已存在缓存:{download_file}")
        return download_file
    if not download_url:
        download_url = f"https://github.com/710850609/EasyTier-EUI/releases/download/{last_version}/{file_name}"
    logger.debug(f"不存在缓存，开始下载 {download_url}")
    github_util.download_release_file(download_url, download_file, Path(download_file).name, progress_callback=progress_callback)
    logger.debug(f"已下载： {download_file}")
    return download_file

# def _get_et_eui_latest_version():
#     api_url = "https://api.github.com/repos/710850609/EasyTier-EUI/releases/latest"
#     return github_util.get_latest_version(api_url)

    
def _merge_package(profile, et_lite_package, output_file, unzip_dir):
    unzip_temp_dir = f"{unzip_dir}/temp/{int(time.time())}"
    logger.info(f"解压: {et_lite_package} -> {unzip_temp_dir}")
    with zipfile.ZipFile(et_lite_package, 'r') as zf:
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
    if profile:
        logger.info(f"内置配置文件：{profile}")
        config_file = configs.copy(profile)
        cfg_target_file = Path(unzip_temp_dir, 'EasyTier-EUI', 'config', profile)
        Path(cfg_target_file).parent.mkdir(parents=True, exist_ok=True)
        logger.info(f"复制: {config_file}  ->  {cfg_target_file}")
        common_util.move(f"{config_file}", f"{cfg_target_file}")
    else:
        logger.info(f"未指定profile，不内置配置文件")
    

    logger.info(f"开始打包: {output_file}")
    Path(output_file).parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(output_file, 'w', zipfile.ZIP_DEFLATED) as zf:
        for item in Path(unzip_temp_dir).rglob('*'):
            if item.is_file():
                arch_name = item.relative_to(unzip_temp_dir)
                zf.write(item, arch_name)
    common_util.delete(unzip_temp_dir)

def _extract_package(package_file:str, extract_dir:str):
    logger.info(f"解压: {package_file} -> {extract_dir}")
    with zipfile.ZipFile(package_file, 'r') as zf:
        # zf.extractall(unzip_temp_dir)
        for info in zf.infolist():
            # 🔴 关键：统一转换为系统分隔符，再处理
            # zipfile 读取的 filename 可能是 / 或 \，统一用 /
            normalized_path = info.filename.replace('\\', '/')
            # 构建本地文件系统路径（自动适应 Windows/Unix）
            local_path = os.path.join(extract_dir, *normalized_path.split('/'))
            if info.is_dir():
                os.makedirs(local_path, exist_ok=True)
            else:
                os.makedirs(os.path.dirname(local_path), exist_ok=True)
                with zf.open(info) as src, open(local_path, 'wb') as dst:
                    dst.write(src.read())

def __get_download_url(is_release: bool) -> tuple[str, str, str]:
    """获取下载链接, 文件名, 版本"""
    # 系统映射
    sys_map = {
        "win32": "windows",
        "linux": "linux",
        "darwin": "macos"
    }
    # 架构映射
    arch_map = {
        "x86_64": "x86_64",
        "amd64": "x86_64",
        "i686": "x86",
        "aarch64": "aarch64",
        "arm64": "aarch64",
        "riscv64": "riscv64",
        "armv7l": "armv7"
    }
    system = sys.platform
    system = 'android' if run_configs.IS_ANDROID else system
    machine = os.uname().machine if hasattr(os, 'uname') else platform.machine()
    sys_name = sys_map.get(system, system)
    arch_name = arch_map.get(machine.lower())

    if run_configs.is_fn_system():
        sys_name = 'fnos'
    if run_configs.is_musl_sys():
        sys_name = f"{sys_name}-musl"

    try:
        release_infos = get_release_info({'refresh': 'true'})
    except Exception as e:
        logger.exception(f"获取release信息失败，尝试使用本地缓存")
        release_infos = get_release_info({'refresh': 'false'})

    latest_info = release_infos.get('latest_release', {}) if is_release else release_infos.get('latest_prerelease', {})
    asset = latest_info.get('assets', {}).get(f"{sys_name}-{arch_name}", {})
    download_url = asset.get('download_url', '')
    if not download_url or download_url == '':
        raise HttpResponse(get_message('download.no_url'))
    return download_url, download_url.split('/')[-1], latest_info.get('version', '')

def _clean_env_for_upgrade():
    """为升级脚本准备干净的环境变量"""
    logger.info(f"当前环境变量: {json.dumps(dict(os.environ), indent=0, ensure_ascii=False)}")
    clean = {}
    for k, v in os.environ.items():
        # 过滤 PyInstaller 内部变量
        if k.startswith(('_PYI', 'LD_LIBRARY_PATH')):
            continue
        # 过滤 CGI/WebServer 注入的变量
        if k.startswith(('REQUEST_', 'QUERY_', 'CONTENT_', 'HTTP_', 'SERVER_')):
            continue
        # 清理 PATH 中的 _MEI* 临时路径
        if k.upper() == 'PATH':
            v = _re.sub(r'[^;]*_MEI\d+[^;]*(;|$)', '', v).rstrip(';')
            while ';;' in v:
                v = v.replace(';;', ';')
        clean[k] = v
    return clean