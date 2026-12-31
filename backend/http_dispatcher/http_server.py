#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import atexit
import json
import logging
import os
import socket
import ssl
import sys
import threading
import urllib.parse
from http.server import HTTPServer, BaseHTTPRequestHandler
from socketserver import ThreadingMixIn

from typing import Optional

try:
    import psutil
except ImportError:
    psutil = None

from http_dispatcher import dispatcher
from utils import run_configs, log_util, process_util


class CGIProxyHandler(BaseHTTPRequestHandler):
    """处理 HTTP 请求并转发给 CGI 脚本"""

    base_uri = ''  # 默认值，build() 时可覆盖

    def log_message(self, format, *args):
        if sys.stdout is None:
            return
        logging.debug("[%s] - %s\n" %
                         (self.address_string(),
                          format % args))

    def do_GET(self):
        """处理 GET 请求"""
        self.handle_request()

    def do_POST(self):
        """处理 POST 请求"""
        self.handle_request()

    def _redirect_to_https_if_needed(self) -> bool:
        """HTTPS 已开启但当前连接为明文 HTTP 时，返回 301 重定向到同地址的 https。"""
        server = self.server
        if not getattr(server, 'https_enabled', False):
            return False
        # 已通过 TLS 包装的连接无需重定向
        if isinstance(self.connection, ssl.SSLSocket):
            return False
        host = self.headers.get('Host', '')
        if not host:
            host = f"127.0.0.1:{server.server_port}"
        location = f"https://{host}{self.path}"
        self.send_response(301)
        self.send_header('Location', location)
        self.send_header('Connection', 'close')
        self.end_headers()
        self.close_connection = True
        logging.debug(f"明文 HTTP 请求重定向到 HTTPS: {location}")
        return True

    def handle_request(self):
        """处理请求的核心逻辑"""
        try:
            if self._redirect_to_https_if_needed():
                return
            # 解析请求路径
            parsed_path = urllib.parse.urlparse(self.path)
            path = parsed_path.path
            # 构建完整的 REQUEST_URI
            request_uri = path
            if parsed_path.query:
                request_uri = f"{path}?{parsed_path.query}"
            self.run_cgi(parsed_path.query, request_uri)

        except Exception as e:
            logging.error(f"Request handling error: {e}", exc_info=True)
            self.send_error(500, f"Internal server error: {str(e)}")

    def run_cgi(self, query_string, request_uri):
        """执行 CGI 脚本并返回结果"""
        try:
            # 获取请求体（POST 请求）
            stdin_data = None
            content_length = self.headers.get('Content-Length')
            if self.command == 'POST' and content_length:
                try:
                    content_length = int(content_length)
                    if content_length > 0:
                        stdin_data = self.rfile.read(content_length)
                except ValueError:
                    pass

            # 构建请求上下文：不再写全局 os.environ（多线程下会竞态串号），
            # 而是作为 request_env 显式传给 dispatcher，由鉴权逻辑逐层取值。
            env = {
                'REQUEST_METHOD': self.command,
                'QUERY_STRING': query_string,
                'REQUEST_URI': request_uri,
                'SERVER_PROTOCOL': self.request_version,
                'SERVER_NAME': self.headers.get('Host', 'localhost').split(':')[0],
                'SERVER_PORT': str(self.server.server_port),
                'REMOTE_ADDR': self.client_address[0],
                'CONTENT_TYPE': self.headers.get('Content-Type', ''),
                'CONTENT_LENGTH': str(content_length) if content_length else '',
            }
            # 将所有请求头映射为 CGI 的 HTTP_* 变量（Host/Cookie/Origin/X-Real-IP 等）
            for header, value in self.headers.items():
                header_key = f"HTTP_{header.upper().replace('-', '_')}"
                env[header_key] = value

            resp = dispatcher.http_handle(base_uri=self.base_uri, body_data=stdin_data, cgi_module=False, request_env=env)
            self.send_response(resp.status_code)
            if resp.headers is not None:
                for key, value in resp.headers.items():
                    self.send_header(key, value)
            self.end_headers()
            # 发送内容
            if resp.file:
                with open(resp.file, "rb") as f:
                    while chunk := f.read(65536):
                        self.wfile.write(chunk)
            else:
                self.wfile.write(json.dumps(resp.json, ensure_ascii=False, indent=2).encode())

        except Exception as e:
            logging.error(f"CGI execution error: {e}", exc_info=True)
            self.send_error(500, f"CGI execution error: {str(e)}")


class ThreadedHTTPServer(ThreadingMixIn, HTTPServer):
    """支持多线程的 HTTP 服务器，可选同端口 HTTP/HTTPS 协议嗅探"""
    daemon_threads = True
    allow_reuse_address = True

    https_enabled = False
    tls_context = None

    def __init__(self, server_address, RequestHandlerClass):
        super().__init__(server_address, RequestHandlerClass)

    def get_request(self):
        """accept 后对每条连接做协议嗅探：TLS ClientHello 则包装为 HTTPS，否则按明文 HTTP 处理。"""
        sock, addr = super().get_request()
        if not self.https_enabled or self.tls_context is None:
            return sock, addr
        try:
            sock.settimeout(5.0)
            # MSG_PEEK 只窥探不消费，后续 wrap_socket 仍能完整读到 ClientHello
            first = sock.recv(1, socket.MSG_PEEK)
        except Exception:
            return sock, addr
        finally:
            sock.settimeout(None)
        # TLS ClientHello 首字节为 0x16（handshake 内容类型）
        if first == b'\x16':
            try:
                tls_sock = self.tls_context.wrap_socket(sock, server_side=True)
                return tls_sock, addr
            except Exception as e:
                if isinstance(e, ssl.SSLError) and e.reason == 'SSLV3_ALERT_CERTIFICATE_UNKNOWN':
                    logging.debug(f"客户端未信任证书")
                else:
                    logging.warning(f"[http_server] TLS 握手失败，按明文 HTTP 处理: {e}")
                return sock, addr
        return sock, addr


# 当前运行中的 HTTP 服务器实例及其启动参数，供运行时重启 Web 服务使用
_current_server: Optional[ThreadedHTTPServer] = None
_current_host: str = ''
_current_port: int = 5666
_current_base_uri: str = ''
_current_serve_thread: Optional[threading.Thread] = None


def _acquire_instance_lock() -> bool:
    """获取单实例锁（PID 文件），失败则说明已有实例在运行"""
    pid_file = os.path.join(run_configs.data_dir(), 'server.pid')
    if os.path.exists(pid_file):
        try:
            with open(pid_file, 'r') as f:
                existing_pid = int(f.read().strip())
            if process_util.pid_exists(existing_pid):
                logging.warning(f"HTTP 服务已在运行中，{pid_file} 【{existing_pid}】")
                cmdline_list = process_util.get_cmdline(existing_pid)
                cmdline = ' '.join(cmdline_list)
                logging.info(f"上次运行命令行参数： 【{cmdline}】")
                
                # 判断是否是同一个实例
                is_same_instance = False
                if run_configs.is_docker():
                    is_same_instance = (existing_pid == os.getpid())
                    if not is_same_instance and 'EasyTier-EUI' not in cmdline:
                        # PID 不同且 cmdline 不包含 EasyTier-EUI，说明旧进程已被 kill 且 PID 被其他进程回收
                        logging.warning(f"PID {existing_pid} 已被其他进程回收（cmdline={cmdline}），清理旧锁文件")
                        os.remove(pid_file)
                elif run_configs.IS_ANDROID:
                    is_same_instance = (existing_pid == os.getpid())
                    if not is_same_instance and 'easytiereui' not in cmdline.lower():
                        # PID 不同且 cmdline 不包含 easytiereui，说明旧进程已被 kill 且 PID 被其他进程回收
                        logging.warning(f"PID {existing_pid} 已被其他进程回收（cmdline={cmdline}），清理旧锁文件")
                        os.remove(pid_file)
                else:
                    # 其他平台，检查 PID 和 cmdline，防止 PID 被其他进程回收后误判为仍在运行
                    is_same_instance = (existing_pid == os.getpid())
                    cmdline_lower = cmdline.lower()
                    eui_markers = (
                        'easytier-eui', 'main_noui', 'main_desktop', 'main_ui',
                        'http_dispatcher.http_server', 'http_dispatcher/http_server',
                    )
                    is_eui_process = any(m in cmdline_lower for m in eui_markers)
                    if not is_same_instance and cmdline and not is_eui_process:
                        logging.warning(f"PID {existing_pid} 已被其他进程回收（cmdline={cmdline}），清理旧锁文件")
                        os.remove(pid_file)
                if is_same_instance:
                    logging.info(f"服务 pid 未变，继续运行： 【{existing_pid}】")
                    return True
                if os.path.exists(pid_file):
                    return False
                # pid_file 已被清理（Android PID 回收场景），继续执行创建新锁文件
            else:
                os.remove(pid_file)
        except (ValueError, OSError):
            os.remove(pid_file)

    os.makedirs(os.path.dirname(pid_file), exist_ok=True)
    with open(pid_file, 'w') as f:
        f.write(str(os.getpid()))
    return True


def _release_instance_lock():
    """释放单实例锁"""
    pid_file = os.path.join(run_configs.data_dir(), 'server.pid')
    if os.path.exists(pid_file):
        try:
            with open(pid_file, 'r') as f:
                pid = int(f.read().strip())
            if pid == os.getpid():
                os.remove(pid_file)
        except (ValueError, OSError):
            pass

def _configure_tls(server: ThreadedHTTPServer) -> None:
    """按配置启用 HTTPS（自签证书），飞牛系统或证书不可用时保持纯 HTTP。

    不直接 wrap 监听 socket，而是把 SSLContext 挂到 server 上，
    由 get_request() 对每条连接做协议嗅探后按需包装。
    """
    if run_configs.is_fn_system():
        logging.info("飞牛系统不启用 HTTPS，回退为纯 HTTP 服务")
        return
    if run_configs.is_openwrt():
        logging.info("OpenWrt 由 uhttpd 提供 HTTPS，跳过内置 HTTPS")
        return
    from utils import app_settings, https_cert
    if not app_settings.get('https_enabled', False):
        logging.info("HTTPS 未启用，回退为纯 HTTP 服务")
        return
    try:
        cert, key = https_cert.ensure_cert()
    except Exception as e:
        logging.warning(f"HTTPS 自签证书不可用，回退为纯 HTTP 服务: {e}")
        return
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(certfile=cert, keyfile=key)
    server.https_enabled = True
    server.tls_context = context
    logging.info("HTTPS 已启用（同端口 HTTP 自动重定向到 HTTPS）")


def build(host:str, port:int=5666, base_uri: str = '') -> Optional[ThreadedHTTPServer]:
    """构建 HTTP 服务器，不阻塞。由调用方调用 serve_forever() 进入事件循环"""
    try:
        if not _acquire_instance_lock():
            logging.warning(f"HTTP 服务已在运行中，不能重复启动")
            return None
        atexit.register(_release_instance_lock)

        logging.info(f"运行的构建版本：{run_configs.build_version()}")
        if not host:
            host = '0.0.0.0'
        if host == '0.0.0.0' and sys.platform == 'win32' and run_configs.get_run_mode() == 0:
            # win本地开发模式下，默认绑定到 127.0.0.1，优化启动速度
            # logging.info(f"本地Windows系统开发模式下，默认绑定到 127.0.0.1，优化启动速度")
            # host = '127.0.0.1'
            pass
        logging.info(f"WEB 服务[{port}]启动中 ....")
        CGIProxyHandler.base_uri = base_uri
        server = ThreadedHTTPServer((host, port), CGIProxyHandler)
        _configure_tls(server)
        logging.info(f"Starting HTTP server on {host}, port: {port}")
        # logging.info(f"Virtual base URI: {BASE_URI}")
        global _current_server, _current_host, _current_port, _current_base_uri
        _current_server = server
        _current_host = host
        _current_port = port
        _current_base_uri = base_uri
        return server
    except Exception as e:
        logging.error(f"HTTP 服务启动失败: {e}")
        raise e

def serve_forever(http_server:ThreadedHTTPServer) -> None:
    """启动 HTTP 服务器事件循环"""
    global _current_serve_thread
    _current_serve_thread = threading.current_thread()
    try:
        http_server.serve_forever()
    except KeyboardInterrupt:
        logging.info("Server stopped by user")
        http_server.shutdown()
    finally:
        _release_instance_lock()
        _current_serve_thread = None


def restart() -> Optional[ThreadedHTTPServer]:
    """重启当前 HTTP 服务：停止旧服务并重建，以应用最新的 HTTPS 配置。"""
    global _current_server
    if run_configs.is_openwrt():
        logging.info("OpenWrt 由 uhttpd 托管，跳过重启内置 Web 服务")
        return _current_server
    old = _current_server
    old_thread = _current_serve_thread
    if old is not None:
        try:
            old.shutdown()
        except Exception as e:
            logging.warning(f"停止旧 HTTP 服务失败: {e}")
        try:
            old.server_close()
        except Exception as e:
            logging.warning(f"关闭旧 HTTP socket 失败: {e}")
        # 等待旧服务线程完全退出（其 finally 已释放实例锁），避免与新实例的锁竞争
        if old_thread is not None and old_thread is not threading.current_thread():
            old_thread.join(timeout=5)
        _release_instance_lock()

    _current_server = None
    new_server = build(_current_host or '0.0.0.0', _current_port or 5666, _current_base_uri or '')
    if new_server is None:
        logging.error("重启 Web 服务失败：无法重新构建 HTTP 服务器")
        return None
    _current_server = new_server
    threading.Thread(target=serve_forever, args=(new_server,), daemon=True, name='http-server').start()
    logging.info("Web 服务已重启")
    return new_server


def start(host:str, port:int, base_uri: str) -> None:
    """启动 HTTP 服务器"""
    server = build(host, port, base_uri)
    if server:
        serve_forever(server)
    else:
        sys.exit(1)

if __name__ == '__main__':
    run_configs.setup_env()
    run_mode = run_configs.get_run_mode()
    log_util.setup_log(log_file=os.path.join(run_configs.log_dir(), 'app.log'),
                       log_level=logging.INFO if run_mode > 0 else logging.DEBUG,
                       enabled_console=run_mode == 0)
    import argparse
    parser = argparse.ArgumentParser(description='CGI Proxy HTTP Server')
    parser.add_argument('--host', default='0.0.0.0', help='Host to bind to (default: 0.0.0.0)')
    parser.add_argument('--port', type=int, default=5666, help='Port to bind to (default: 5666)')
    parser.add_argument('--base_uri', default='', help='Base URI for virtual requests (default: empty)')
    args = parser.parse_args()
    start(args.host, args.port, args.base_uri)