#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import argparse
import base64
import ctypes
import logging
import os
import subprocess
import sys
import threading
import webbrowser

import main_noui
from locales import get_message, get_last_lang, get_system_lang
from utils import run_configs, permissions_util, app_settings

logger = logging.getLogger(__name__)

ROLE_CONTROLLER = 'controller'
ROLE_WEBVIEW = 'webview'
APP_NAME = 'EasyTier-EUI'


def _is_frozen():
    return getattr(sys, 'frozen', False)


def _resource_dir():
    return sys._MEIPASS if _is_frozen() else os.path.dirname(os.path.abspath(__file__))


def _asset_path(name):
    return os.path.join(_resource_dir(), 'assets', name)


def _connect_host(host):
    if not host or host in ('0.0.0.0', '::', '::0', '0:0:0:0:0:0:0:0'):
        return '127.0.0.1'
    return host


def _webview_ready_flag():
    """webview 主窗口「正在显示」标志文件路径。

    webview 子进程在主窗口 Shown 时写入、Closed 时删除。控制器据此区分
    「窗口仍显示」与「窗口已关闭、进程仍在退出」两种 poll() 均为存活的状态，
    避免关闭窗口后立即点击托盘被误判为「webview 已在运行」而无法重新打开。
    """
    return os.path.join(run_configs.data_dir(), 'webview_ready.flag')


def _enable_dark_mode():
    """让 Windows 托盘原生弹出菜单跟随系统暗色主题。

    pystray 的 Windows 后端用原生 Win32 菜单（CreatePopupMenu + TrackPopupMenuEx），
    默认只渲染浅色。这里调用 uxtheme.dll 未公开导出的 SetPreferredAppMode(AllowDark)，
    使本进程主动选择加入暗色模式。

    必须在创建任何窗口（即托盘窗口）之前调用，否则不生效。
    该 API 未公开（uxtheme.dll 序数 135/136），仅 Windows 10 1809+ 有效；
    macOS 由 AppKit 原生跟随系统主题，无需处理，故此处跳过。

    注意：菜单主题存在进程级缓存，程序运行期间切换系统深浅色不会即时跟随，
    需重启程序（重新创建菜单）后才会应用新主题。
    """
    if sys.platform != 'win32':
        return
    try:
        uxtheme = ctypes.windll.uxtheme
        get_proc = ctypes.windll.kernel32.GetProcAddress
        get_proc.restype = ctypes.c_void_p
        get_proc.argtypes = [ctypes.c_void_p, ctypes.c_void_p]

        # 序数 135：SetPreferredAppMode(mode)；1=AllowDark 跟随系统，2=ForceDark 强制暗色
        set_preferred = ctypes.WINFUNCTYPE(ctypes.c_int, ctypes.c_int)(
            get_proc(uxtheme._handle, 135))
        # 序数 136：FlushMenuThemes()，刷新已缓存的菜单主题
        flush_menus = ctypes.WINFUNCTYPE(None)(
            get_proc(uxtheme._handle, 136))

        set_preferred(1)
        flush_menus()
    except Exception as e:
        logger.warning('启用 Windows 暗色菜单失败: %s', e)


def _configure_macos_regular():
    if sys.platform != 'darwin':
        return
    try:
        from AppKit import NSApplication, NSApplicationActivationPolicyRegular
        app = NSApplication.sharedApplication()
        app.setActivationPolicy_(NSApplicationActivationPolicyRegular)
        app.activateIgnoringOtherApps_(True)
    except Exception as e:
        logger.debug('macOS 激活窗口失败: %s', e)


def _configure_macos_accessory():
    if sys.platform != 'darwin':
        return
    try:
        from AppKit import NSApplication, NSApplicationActivationPolicyAccessory
        app = NSApplication.sharedApplication()
        app.setActivationPolicy_(NSApplicationActivationPolicyAccessory)
    except Exception as e:
        logger.debug('macOS 隐藏 Dock 图标失败: %s', e)


def _center_window_coords(width, height):
    """计算 webview 窗口在主显示器工作区内的居中坐标。

    pywebview 在 Windows 的 EdgeChromium 后端对缺省 x/y 不做居中处理，
    导致窗口落到系统级联位置、每次启动还会偏移。这里显式给出居中坐标，
    让窗口固定居中且位置稳定。

    :return: (x, y) 居中坐标；非 Windows 平台返回 (None, None)，沿用 pywebview 默认居中。
    """
    if sys.platform != 'win32':
        return None, None
    try:
        user32 = ctypes.windll.user32

        class _Rect(ctypes.Structure):
            _fields_ = [('left', ctypes.c_long), ('top', ctypes.c_long),
                        ('right', ctypes.c_long), ('bottom', ctypes.c_long)]

        rect = _Rect()
        # SPI_GETWORKAREA = 0x0030：主显示器工作区（已排除任务栏等占位）
        if not user32.SystemParametersInfoW(0x0030, 0, ctypes.byref(rect), 0):
            return None, None
        work_w = rect.right - rect.left
        work_h = rect.bottom - rect.top
        return rect.left + (work_w - width) // 2, rect.top + (work_h - height) // 2
    except Exception:
        logger.warning('计算 webview 窗口居中坐标失败，沿用默认', exc_info=True)
        return None, None


def _probe_server_https(host, port):
    """探测服务器端口是否已实际启用 HTTPS（TLS 握手成功即视为 https）。

    用于解决「设置已切换为 HTTPS 但服务器尚未重启、仍以 HTTP 监听」时，
    webview 按设置用 https 访问 http 服务器会报 ERR_SSL_PROTOCOL_ERROR 的问题：
    若探测发现服务器仍为 HTTP，则回退 http 协议加载。
    """
    import socket
    import ssl
    try:
        ctx = ssl.create_default_context()
        ctx.check_hostname = False
        ctx.verify_mode = ssl.CERT_NONE
        with socket.create_connection((host, port), timeout=2) as sock:
            with ctx.wrap_socket(sock, server_hostname=host):
                return True
    except Exception:
        return False


def _terminate_child_processes():
    """结束当前进程遗留的 WebView2 浏览器子进程。

    webview 窗口关闭后（非私有模式下 pywebview 不会显式 Dispose WebView2 控件），
    其浏览器子进程(msedgewebview2.exe)可能不会随宿主进程立即退出，成为孤儿进程
    继续占用共享的用户数据目录。若在「打开-关闭-打开」快速重复时未清理，新进程
    会因数据目录锁冲突导致 WebView2 初始化失败。这里在 webview.start() 返回后、
    子进程退出前，强制杀掉本进程的所有后代进程，确保退出时浏览器进程已释放锁。
    """
    if sys.platform != 'win32':
        return
    try:
        import psutil
    except ImportError:
        logger.warning('[splash] 未安装 psutil，跳过浏览器子进程清理')
        return
    try:
        current = psutil.Process(os.getpid())
        children = current.children(recursive=True)
        if not children:
            return
        for child in children:
            try:
                child.kill()
            except Exception:
                pass
        psutil.wait_procs(children, timeout=3)
        logger.warning('[splash] 已清理 %d 个浏览器子进程', len(children))
    except Exception:
        logger.warning('[splash] 清理浏览器子进程失败', exc_info=True)


def _system_prefers_dark():
    """探测系统是否启用深色外观，用于 splash 配色（失败时回退浅色）。"""
    if sys.platform != 'win32':
        return False
    try:
        import winreg
        with winreg.OpenKey(
            winreg.HKEY_CURRENT_USER,
            r'Software\Microsoft\Windows\CurrentVersion\Themes\Personalize',
        ) as key:
            value, _ = winreg.QueryValueEx(key, 'AppsUseLightTheme')
            return int(value) == 0
    except Exception:
        return False


def _splash_page():
    """生成无框 splash 的 HTML 与其背景色，返回 (html, background_color)。

    splash 与主窗口共用同一条 WinForms UI 线程，作为第一个窗口（master）先显示，
    待主窗口 DOM 加载完成后再销毁。页面资源全部内联，不触发网络请求，加载完成
    即代表 WebView2 已就绪。
    """
    lang = get_system_lang()
    title = get_message('splash.starting', lang=lang)
    dark = _system_prefers_dark()
    if dark:
        background = '#1f1f1f'
        foreground = '#e8e8e8'
        accent = '#4c8dff'
        bar_track = '#2f2f2f'
    else:
        background = '#ffffff'
        foreground = '#2b2b2b'
        accent = '#2b6de0'
        bar_track = '#ececec'

    # 使用应用图标作为 logo（PNG 保留透明背景），内联为 data URI 避免额外网络请求
    logo_b64 = ''
    try:
        with open(_asset_path('icon.png'), 'rb') as f:
            logo_b64 = base64.b64encode(f.read()).decode('ascii')
    except Exception:
        logger.warning('[splash] 读取应用图标失败，splash 将不显示 logo', exc_info=True)

    logo_img = (
        f'<img class="logo" src="data:image/png;base64,{logo_b64}" alt="">'
        if logo_b64
        else ''
    )

    favicon_svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">'
        '<circle cx="32" cy="32" r="28" fill="#2b6de0"/>'
        '<path d="M32 16l4 14h14l-11 9 4 14-11-9-11 9 4-14-11-9h14z" fill="#ffffff"/>'
        '</svg>'
    )
    favicon_b64 = base64.b64encode(favicon_svg.encode('utf-8')).decode('ascii')

    html = f'''<!DOCTYPE html>
<html>
<head>
<meta charset="utf-8">
<meta http-equiv="X-UA-Compatible" content="IE=edge">
<link rel="icon" href="data:image/svg+xml;base64,{favicon_b64}">
<style>
  html, body {{
    margin: 0;
    height: 100%;
    background: {background};
    font-family: "Microsoft YaHei UI", "PingFang SC", "Segoe UI", sans-serif;
    -webkit-user-select: none;
    user-select: none;
    overflow: hidden;
  }}
  body {{
    display: flex;
    align-items: center;
    justify-content: center;
  }}
  .splash {{
    text-align: center;
    animation: fadein 0.4s ease-out;
  }}
  .logo {{
    display: block;
    width: 76px;
    height: 76px;
    margin: 0 auto 20px;
  }}
  .title {{
    color: {foreground};
    font-size: 15px;
    font-weight: 600;
    letter-spacing: 0.5px;
  }}
  .bar {{
    margin: 22px auto 0;
    width: 160px;
    height: 3px;
    border-radius: 2px;
    background: {bar_track};
    overflow: hidden;
  }}
  .bar::after {{
    content: "";
    display: block;
    width: 40%;
    height: 100%;
    border-radius: 2px;
    background: {accent};
    animation: slide 1.1s ease-in-out infinite;
  }}
  @keyframes slide {{
    0% {{ transform: translateX(-100%); }}
    100% {{ transform: translateX(400%); }}
  }}
  @keyframes fadein {{
    from {{ opacity: 0; transform: translateY(6px); }}
    to {{ opacity: 1; transform: translateY(0); }}
  }}
</style>
</head>
<body>
  <div class="splash">
    {logo_img}
    <div class="title">{title}</div>
    <div class="bar"></div>
  </div>
</body>
</html>'''

    return html, background


def run_webview_role(host, port):
    main_noui.init_env()
    logger.warning('[splash] webview 子进程启动 PID=%s', os.getpid())

    connect_host = _connect_host(host)
    if not port:
        port = run_configs.EUI_RUN_PORT or 5666

    import webview
    webview.settings['OPEN_EXTERNAL_LINKS_IN_BROWSER'] = True
    webview.settings['IGNORE_SSL_ERRORS'] = True

    # 根据 HTTPS 是否启用直接选择协议，避免先 http 再被 301 重定向到 https 的失败绕路
    scheme = 'https' if main_noui._is_https_enabled() else 'http'
    if scheme == 'https' and not _probe_server_https(connect_host, port):
        # 设置已启用 HTTPS 但服务器仍以 HTTP 监听（尚未重启），回退 http 避免 SSL 协议错误
        logger.warning('[splash] 设置已启用 HTTPS 但服务器仍为 HTTP，回退 http 协议加载')
        scheme = 'http'

    title = f'易组网 {run_configs.build_version()}'

    class Api:
        def window_open(self, url):
            full_url = url if url.startswith('http') else f'{scheme}://{connect_host}:{port}{url}'
            logger.info('JS_API 浏览器打开地址: %s', full_url)
            webbrowser.open_new_tab(full_url)

    _configure_macos_regular()

    icon_path = _asset_path('icon.ico')
    # 按协议隔离 WebView2 用户数据目录：历史 HTTPS 会话会在 profile 中留下
    # 「该源支持 HTTPS」的记忆，导致 http 会话被 WebView2 自动升级为 https，
    # 向纯 HTTP 服务发送 TLS 握手包、被服务端返回 400 Bad Request。http/https
    # 分目录后，http profile 不再被 https 记忆污染。
    webview_data_dir = os.path.join(run_configs.data_dir(), 'webview', scheme)
    os.makedirs(webview_data_dir, exist_ok=True)
    if scheme == 'http':
        # 兜底：显式禁用 Chromium 的 http→https 自动升级与 HTTPS-First 模式，
        # 防止个别环境（组策略/新版本默认开启）仍把 http 地址升级为 https。
        os.environ['WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS'] = (
            '--disable-features=HttpsUpgrades,HttpsFirstModeV2'
        )

    # 1) 无框 Splash：作为第一个窗口（master），承载单条 WinForms UI 线程的
    #    消息循环，与主窗口共用同一线程。这样彻底消除了旧方案中 Tkinter splash
    #    跑在独立线程、与 webview 跨线程/跨进程握手所引入的竞态。
    splash_html, splash_bg = _splash_page()
    splash_w, splash_h = 360, 220
    splash_x, splash_y = _center_window_coords(splash_w, splash_h)
    splash = webview.create_window(
        'splash',
        html=splash_html,
        width=splash_w,
        height=splash_h,
        x=splash_x,
        y=splash_y,
        frameless=True,
        easy_drag=False,
        shadow=False,
        background_color=splash_bg,
    )

    # 2) 主窗口：以 hidden=True 创建，创建时只做一次 Show→Hide（Opacity=0）标记
    #    已显示，不会在页面上真正出现。等页面加载完成（loaded 事件）再 Show，保证
    #    白屏期始终被 splash 覆盖、不遮挡 splash。
    win_width, win_height = 1200, 750
    win_x, win_y = _center_window_coords(win_width, win_height)
    window = webview.create_window(
        title,
        f'{scheme}://{connect_host}:{port}',
        width=win_width,
        height=win_height,
        x=win_x,
        y=win_y,
        hidden=True,
        text_select=True,
        js_api=Api(),
    )

    def _on_main_shown(*_args):
        # 主窗口一显示（Shown 事件）即写入标志，通知控制器主进程：窗口已在显示。
        try:
            flag = _webview_ready_flag()
            os.makedirs(os.path.dirname(flag), exist_ok=True)
            with open(flag, 'w', encoding='utf-8') as f:
                f.write('ready')
            logger.warning('[splash] webview 窗口已显示，已写入标志 %s', flag)
        except Exception:
            logger.warning('[splash] 写入 webview 就绪标志失败', exc_info=True)

    def _dismiss_splash():
        # 幂等销毁 splash：pywebview 对已销毁窗口的 destroy 会自动忽略。
        try:
            splash.destroy()
            logger.warning('[splash] splash 已销毁，切换到主窗口')
        except Exception:
            logger.warning('[splash] 销毁 splash 失败', exc_info=True)

    def _on_main_loaded(*_args):
        # 主窗口页面（含 pywebview 注入）加载完成，才显示主窗口并销毁 splash。
        # 主窗口以 hidden=True 创建，整个 WebView2 白屏期都由 splash 覆盖，
        # 直到页面真正渲染完成后才让主窗口 Show，避免主窗口提前弹出造成闪烁。
        try:
            window.show()
            logger.warning('[splash] 主窗口页面已加载，显示主窗口')
        except Exception:
            logger.warning('[splash] 显示主窗口失败', exc_info=True)
        _dismiss_splash()

    def _on_main_closed(*_args):
        # 主窗口关闭（Closed 事件）即删除就绪标志，让控制器能区分「窗口仍显示」
        # 与「窗口已关闭、进程仍在退出」，避免关闭后立即点托盘无法重开。
        try:
            flag = _webview_ready_flag()
            if os.path.exists(flag):
                os.remove(flag)
                logger.warning('[splash] webview 窗口已关闭，已删除标志 %s', flag)
        except Exception:
            logger.warning('[splash] 删除 webview 就绪标志失败', exc_info=True)

    window.events.shown += _on_main_shown
    window.events.loaded += _on_main_loaded
    window.events.closed += _on_main_closed

    try:
        webview.start(
            private_mode=False,
            storage_path=webview_data_dir,
            icon=icon_path,
            debug=not _is_frozen(),
        )
    finally:
        # 窗口关闭后 webview.start 返回，确保在子进程退出前清掉遗留的
        # WebView2 浏览器子进程，释放共享用户数据目录锁，避免快速重开时锁冲突。
        _terminate_child_processes()


class DesktopController:
    def __init__(self, host, port):
        self.host = host
        self.port = port
        self.http_handle = None
        self.webview_proc = None
        self.icon = None
        self._proc_lock = threading.Lock()
        self._stopped = False
        self._stop_network_quitting = False

    def start(self):
        # 确保运行环境已初始化（幂等），供后续使用 data_dir 等路径
        main_noui.init_env()
        self._clear_ready_flag()
        # splash 已移入 webview 子进程内，与主窗口共用同一条 UI 线程，主进程不再托管
        result = main_noui.start_server(self.host, self.port)
        self.http_handle = result['handle']
        self.host = result['host']
        self.port = result['port']
        # 提前拉起 webview 子进程，让 WebView2 冷启动与后续托盘 / 服务初始化并行
        self._open_window()
        if app_settings.get('system_tray_enabled', True):
            self._create_tray()
            try:
                self.icon.run()
            finally:
                self.stop_all()
        else:
            # 关闭系统托盘：窗口关闭即退出整个应用
            try:
                if self.webview_proc is not None:
                    self.webview_proc.wait()
            finally:
                self.stop_all()

    def _clear_ready_flag(self):
        try:
            flag = _webview_ready_flag()
            if os.path.exists(flag):
                os.remove(flag)
                logger.warning('[splash] 已清除旧就绪标志 %s', flag)
        except Exception:
            logger.warning('[splash] 清除就绪标志失败', exc_info=True)

    def _create_tray(self):
        import pystray
        from PIL import Image

        icon_path = _asset_path('icon.png' if sys.platform == 'darwin' else 'icon.ico')
        image = Image.open(icon_path)
        if sys.platform == 'darwin':
            image = image.convert('RGBA').resize((22, 22), Image.LANCZOS)

        show_label = get_message('tray.show_window', lang=get_last_lang())
        stop_network_quit_label = get_message('tray.stop_network_quit', lang=get_last_lang())
        quit_label = get_message('tray.quit', lang=get_last_lang())
        menu = pystray.Menu(
            pystray.MenuItem(show_label, self._on_show_window, default=True),
            pystray.Menu.SEPARATOR,
            pystray.MenuItem(stop_network_quit_label, self._on_stop_network_and_quit),
            pystray.MenuItem(quit_label, self._on_quit),
        )
        self.icon = pystray.Icon(APP_NAME, image, APP_NAME, menu)
        _configure_macos_accessory()

    def _webview_cmd(self):
        args = ['--webview-role', ROLE_WEBVIEW, '--host', str(self.host), '--port', str(self.port)]
        if _is_frozen():
            return [sys.executable] + args
        return [sys.executable, os.path.abspath(__file__)] + args

    def _open_window(self):
        with self._proc_lock:
            if self.webview_proc is not None and self.webview_proc.poll() is None:
                logger.warning('[splash] _open_window：webview 子进程已在运行，跳过启动')
                return
            cmd = self._webview_cmd()
            creationflags = subprocess.CREATE_NO_WINDOW if sys.platform == 'win32' else 0
            # PyInstaller onefile 的引导器在启动主进程后会把 _MEIPASS2 从环境变量中清除，
            # 导致用 subprocess 拉起的子进程默认走「父模式」：重新解压到独立临时目录。
            # 重新解压既耗时，又会在「窗口刚出现即关闭」时触发清理竞态——
            # 子进程刚退出，其 WebView2 浏览器子进程(msedgewebview2.exe)仍占用
            # 该独立目录下的 DLL，引导器清理目录失败/部分删除，连锁报
            # FileNotFoundError: Cannot find Microsoft.Web.WebView2.Core.dll。
            # 这里显式回填 _MEIPASS2=sys._MEIPASS，让 webview 子进程走「子模式」：
            # 直接复用主进程已解压的临时目录、不再重复解压，且子进程作为复用者
            # 不负责清理该目录。清理统一由最外层引导器在主进程退出后进行，
            # 从启动顺序上彻底消除解压目录被提前删除的竞态。
            env = os.environ.copy()
            if _is_frozen():
                env['_MEIPASS2'] = _resource_dir()
            logger.warning('[splash] _open_window：准备拉起 webview 子进程 cmd=%s', cmd)
            try:
                self.webview_proc = subprocess.Popen(cmd, creationflags=creationflags, env=env)
                logger.warning('[splash] _open_window：已启动 webview 子进程 PID=%s', self.webview_proc.pid)
            except Exception as e:
                logger.exception('[splash] 启动 webview 子进程失败: %s', e)

    def _stop_webview(self):
        with self._proc_lock:
            proc = self.webview_proc
            self.webview_proc = None
        if proc is None or proc.poll() is not None:
            return
        # 结束整个进程树：webview 子进程会再拉起 WebView2 浏览器子进程
        # (msedgewebview2.exe)，单独 terminate 只杀主进程会遗留浏览器子进程
        # 继续占用共享临时目录，导致主进程退出清理临时目录时撞车。
        # Windows 下用 taskkill /T 一并结束；其余平台退回 terminate/kill。
        try:
            if sys.platform == 'win32':
                subprocess.run(
                    ['taskkill', '/PID', str(proc.pid), '/T', '/F'],
                    stdout=subprocess.DEVNULL,
                    stderr=subprocess.DEVNULL,
                    timeout=10,
                )
            else:
                proc.terminate()
        except Exception:
            try:
                proc.kill()
            except Exception:
                pass
        try:
            proc.wait(timeout=5)
        except Exception:
            pass

    def _on_show_window(self, icon, item):
        proc = self.webview_proc
        if proc is not None and proc.poll() is None:
            # 进程仍存活时需区分两种状态：
            # 1) 窗口仍显示 → 就绪标志存在，直接返回，避免重复拉起；
            # 2) 窗口已关闭但进程仍在退出 → 就绪标志已被子进程在 Closed 事件中删除，
            #    此时应重新打开窗口，否则关闭窗口后立即点击托盘会误判为「已在运行」。
            if os.path.exists(_webview_ready_flag()):
                logger.warning('[splash] 托盘触发：webview 已在运行，跳过')
                return
            # 窗口已关但旧进程未退：先结束它，避免与新进程争抢 WebView2 数据目录
            self._stop_webview()
        # 重新打开窗口：清就绪标志 → 拉起子进程（splash 在子进程内与窗口同线程编排）
        logger.warning('[splash] 托盘触发：重新打开窗口')
        self._clear_ready_flag()
        self._open_window()

    def _on_stop_network_and_quit(self, icon, item):
        if self._stop_network_quitting:
            return
        self._stop_network_quitting = True
        try:
            from actions import services
            services.stop_all()
        except Exception:
            logger.exception('停组网并退出UI：停止组网失败')
        finally:
            self._on_quit(icon, item)

    def _on_quit(self, icon, item):
        self.stop_all()
        icon.stop()

    def stop_all(self):
        if self._stopped:
            return
        self._stopped = True
        self._stop_webview()
        if self.http_handle is not None:
            main_noui.stop_server(self.http_handle, self.port)


def main():
    permissions_util.handle_elevated_run()

    parser = argparse.ArgumentParser(description='EasyTier-EUI 桌面控制器')
    # --webview-role: 指定当前进程的角色（同一脚本两种运行模式）
    #   controller（默认）: 控制器进程，常驻托盘 + 启动 HTTP 服务
    #   webview          : 窗口进程，由控制器以子进程方式拉起，仅负责显示 webview，关闭即退出释放内存
    parser.add_argument('--webview-role', choices=[ROLE_CONTROLLER, ROLE_WEBVIEW], default=ROLE_CONTROLLER)
    # --host: HTTP 服务监听地址；不传时由 start_server 自动决定
    parser.add_argument('--host', default=None)
    # --port: HTTP 服务监听端口；不传时自动分配或使用默认端口（run_configs.EUI_RUN_PORT / 5666）
    parser.add_argument('--port', type=int, default=None)
    args = parser.parse_args()

    if args.webview_role == ROLE_WEBVIEW:
        run_webview_role(args.host, args.port)
        return

    _enable_dark_mode()
    controller = DesktopController(args.host, args.port)
    try:
        controller.start()
    except BaseException:
        logger.exception('程序异常退出')
        raise
    finally:
        controller.stop_all()


if __name__ == '__main__':
    main()