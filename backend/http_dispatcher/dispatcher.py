#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
CGI模式实现，兼容飞牛CGI应用和普通http服务
"""
import importlib
import json
import logging
import os
import sys
from pathlib import Path
from typing import Optional
from urllib.parse import quote
from urllib.parse import unquote

from locales import get_message, parse_accept_language, set_lang
from utils import run_configs
from http_dispatcher import auth

logger = logging.getLogger(__name__)

class HttpException(Exception):

    def __init__(self, message, status_code=200, headers=None):
        self.status_code = status_code
        self.message = message
        self.headers = headers

class HttpRequest:

    def __init__(self, method, request_uri, resource_uri, headers=None, query_string=None, request_body=None,
                 module_name=None, function_name=None, function_params=None, accept_language=None, client_ip=None):
        self.method = method
        self.request_uri = request_uri
        self.resource_uri = resource_uri
        self.headers = headers
        self.query_string = query_string
        self.request_body = request_body
        self.module_name = module_name
        self.function_name = function_name
        self.function_params = self.__build_fun_params()
        self.accept_language = accept_language
        self.lang = parse_accept_language(accept_language) if accept_language else 'zh_CN'
        self.client_ip = client_ip
        pass

    def __build_fun_params(self):
        fun_params = None
        if self.request_body:
            try:
                fun_params = json.loads(self.request_body)
            except json.JSONDecodeError:
                fun_params = None
        query_params = {}
        if self.query_string:
            for param in self.query_string.split('&'):
                if '=' in param:
                    key, value = param.split('=', 1)
                    query_params[unquote(key)] = unquote(value)
            if fun_params is None:
                fun_params = query_params
            else:
                fun_params.update(query_params)
        return fun_params

class HttpResponse(Exception):
    def __init__(self, code=0, data=None, file: Optional[str]=None, mime_type=None, download_name:str=None, status_code=200, headers=None):
        if data and file:
            raise AssertionError(f"不能同时存在data和file")
        self.code = code
        self.status_code = status_code
        self.headers = headers or {}
        self.data = data
        self.json = {'code': self.code, 'data': self.data} if file is None else None
        self.file = file
        self.download_name = download_name
        self.mime_type = mime_type

    def _get_file_disposition(self):
        # 检查文件
        if not self.download_name:
            return None
        disposition = None
        if Path(self.file).is_file():
            # 文件名处理
            filename = self.download_name
            if not filename:
                filename = os.path.basename(self.file)

            # RFC 5987 编码（只编码非 ASCII）
            try:
                filename.encode('ascii')
                # 纯 ASCII，简单处理
                disposition = f'attachment; filename="{filename}"'
            except UnicodeEncodeError:
                # 含中文，需要编码
                encoded = quote(filename, safe='')
                # 同时提供 filename 和 filename* 兼容所有浏览器
                ascii_name = filename.encode('ascii', 'ignore').decode().replace('"', '')
                disposition = f'attachment; filename="{ascii_name}"; filename*=UTF-8\'\'{encoded}'
        return disposition

    def fill_headers(self):
        if self.headers is None:
            self.headers = {}
        
        # 不再全局放开跨域访问，前端与后端同源部署，无需 Access-Control-Allow-Origin
        self.headers['Access-Control-Allow-Methods'] = 'GET, POST, PUT, DELETE, OPTIONS'
        self.headers['Access-Control-Allow-Headers'] = 'Content-Type, Authorization, X-Requested-With'
        self.headers['Access-Control-Max-Age'] = '86400'
        self.headers['Access-Control-Expose-Headers'] = 'X-Auth-Required'
        
        if self.file:
            mime_type = self.mime_type
            if not mime_type:
                ext = self.file.split(".")[-1].lower()
                mime_map = {
                    "html": "text/html; charset=utf-8",
                    "css": "text/css; charset=utf-8",
                    "js": "application/javascript; charset=utf-8",
                    "json": "application/json; charset=utf-8",
                    "png": "image/png",
                    "jpg": "image/jpeg",
                    "jpeg": "image/jpeg",
                    "gif": "image/gif",
                    "svg": "image/svg+xml",
                    "woff": "font/woff",
                    "woff2": "font/woff2",
                }
                mime_type = mime_map.get(ext, "application/octet-stream")
            # 文件大小
            file_size = os.path.getsize(self.file)
            self.headers['Content-Length'] = file_size
            self.headers['Content-Type'] = mime_type
            disposition = self._get_file_disposition()
            if disposition:
                self.headers['Content-Disposition'] = disposition
        else:
            self.headers['Content-Type'] = 'application/json; charset=utf-8'
        return self.headers


    def output_cgi(self):
        sys.stdout.buffer.write(f"Status: {self.status_code}\r\n".encode())
        for h_key, h_value in self.headers.items():
            sys.stdout.buffer.write(f"{h_key}: {h_value}\r\n".encode())
        sys.stdout.buffer.write("\r\n".encode())
        if self.json:
            sys.stdout.buffer.write(json.dumps(self.json, ensure_ascii=False).encode())
        else:
            # 流式发送文件
            try:
                with open(self.file, "rb") as f:
                    while True:
                        chunk = f.read(65536)  # 64KB 块
                        if not chunk:
                            break
                        sys.stdout.buffer.write(chunk)
                        sys.stdout.buffer.flush()
            except BrokenPipeError:
                pass  # 客户端断开
            except Exception as e:
                logger.error(f"Send file error: {e}\n")
                sys.stderr.write(f"Send file error: {e}\n")


    def to_json(self):
        """返回一个可被 json.dumps 序列化的字典"""
        return json.dumps(self.json, ensure_ascii=False)


def get_request(base_uri="", body_data=None, cgi_module=True, accept_language=None, request_env=None) -> HttpRequest:
    # 线程模式从显式传入的 request_env 取值，CGI 模式回退到进程环境变量
    env = request_env if request_env is not None else os.environ
    method = env.get('REQUEST_METHOD', '')
    request_uri = env.get('REQUEST_URI', '')
    query_string = env.get('QUERY_STRING', '')

    # 解析 Accept-Language
    if not accept_language:
        accept_language = env.get('HTTP_ACCEPT_LANGUAGE', '')

    if not request_uri.startswith(base_uri):
        set_lang(parse_accept_language(accept_language) if accept_language else 'zh_CN')
        logger.info(f"重定向到基础请求路径：{base_uri}")
        raise HttpException(get_message('error.redirect_base', base_uri=base_uri), status_code=302, headers={'Location': base_uri})
    uri = request_uri
    if base_uri != '/':
        uri = request_uri.replace(base_uri, '')
    uri_path = uri.split("?", 1)[0].split('/')[1:]

    content_type = env.get('CONTENT_TYPE', '')
    content_length_str = env.get('CONTENT_LENGTH', '0')
    content_length = int(content_length_str) if content_length_str else 0

    request_body = None
    if not cgi_module and body_data:
        request_body = body_data.decode()

    if cgi_module and content_length > 0:
        request_body = sys.stdin.read(content_length)

    request_data = None
    if request_body:
        try:
            request_data = json.loads(request_body)
        except json.JSONDecodeError:
            request_data = None

    query_params = {}
    if query_string:
        for param in query_string.split('&'):
            if '=' in param:
                key, value = param.split('=', 1)
                query_params[unquote(key)] = unquote(value)
        if request_data is None:
            request_data = query_params
        else:
            request_data.update(query_params)

    module_name = None
    function_name = None
    if len(uri_path) == 3 and uri_path[0] == 'api':
        module_name = f"actions.{uri_path[1]}"
        function_name = uri_path[2]
    return HttpRequest(method=method, request_uri=request_uri, resource_uri = '/'.join(uri_path),
                       headers=None, query_string=query_string, request_body=request_body,
                       module_name=module_name, function_name=function_name, function_params=request_data,
                       accept_language=accept_language, client_ip=auth.get_client_ip(env))

# 允许通过 URL 一次性令牌鉴权的下载接口（外部下载器无法携带 HttpOnly Cookie）
DOWNLOAD_ENDPOINTS = {
    ('actions.settings', 'download_log'),
    ('actions.et_eui', 'download_result'),
    ('actions.windows', 'download_mgr_pro_result'),
    ('actions.configs', 'download_share_config'),
}


def _enforce_access(request: HttpRequest, request_env=None):
    """鉴权闸门：仅在启用访问密码且非本机访问时校验令牌，返回续期后的新令牌"""
    if not auth.is_enabled():
        return None
    # 登录与重置密码接口本身无需令牌
    if request.module_name == 'actions.auth' and request.function_name in ('login', 'reset_password'):
        return None
    if auth.is_local_client(request_env):
        # 本机回环豁免：仍需拦截浏览器跨站请求（CSRF），防止恶意网页向 localhost 发起状态变更
        if auth.is_cross_site_request(request.method, request_env):
            raise HttpException(status_code=403, message=get_message('error.access_csrf_blocked'))
        # 未开启「本地访问认证」时，本机回环访问免令牌；开启后则同样需要校验令牌
        if not auth.is_local_auth_enabled():
            return None
    token = auth.extract_token(request_env)
    valid, renewed_token = auth.verify_and_renew(token)
    if valid:
        return renewed_token
    # 下载接口：允许通过 URL 一次性令牌鉴权（外部下载器无法携带 HttpOnly Cookie）
    if (request.module_name, request.function_name) in DOWNLOAD_ENDPOINTS:
        params = request.function_params or {}
        download_token = params.get('token', '')
        if download_token and auth.verify_download_token(download_token):
            return None
    raise HttpException(
        status_code=401,
        message=get_message('error.access_token_required'),
        headers={
            'X-Auth-Required': '1',
            'Set-Cookie': auth.clear_token_cookie_header(),
        },
    )


def http_handle(base_uri="/", body_data=None, cgi_module=True, accept_language=None, request_env=None) -> HttpResponse:
    response = HttpResponse()
    module_name = None
    function_name = None
    renewed_token = None
    try:
        # 首先处理 OPTIONS 请求（CORS 预检）
        env = request_env if request_env is not None else os.environ
        method = env.get('REQUEST_METHOD', '')
        if cgi_module and method == 'OPTIONS':
            logger.info("处理 OPTIONS 预检请求")
            response = HttpResponse(data="ok", status_code=200)
            response.fill_headers()
            response.output_cgi()
            return response
        
        request = get_request(base_uri, body_data, cgi_module, accept_language, request_env)
        set_lang(request.lang)
        req_msg = f"{request.method} {request.request_uri}"
        req_msg += '' if not request.request_body else '\n' + request.request_body
        logger.debug(f"{req_msg}")
        # logger.debug(f"request: {request.__dict__}")
        module_name = request.module_name
        function_name = request.function_name
        if not module_name and not function_name:
            resource_uri = request.resource_uri
            if '..' in resource_uri:
                logger.warning(f"检测到路径遍历尝试: {request.request_uri}")
                raise HttpException(status_code=403, message=get_message('error.access_denied'))
            frontend_path = run_configs.FRONTEND_PATH
            if len(resource_uri) == 0:
                resource_uri = 'index.html'
            resource_path = Path(frontend_path).joinpath(resource_uri).absolute()
            if not resource_path.exists() or resource_path.is_dir():
                logger.warning(f"访问资源不存在: {resource_path}")
                raise HttpException(status_code=404, message=get_message('error.resource_not_found'))
            response = HttpResponse(file=str(resource_path))
            # 静态资源缓存策略：Vite 构建产物带 content hash，可长期缓存
            resource_ext = resource_uri.split('.')[-1].lower() if '.' in resource_uri else ''
            long_cache_exts = {'js', 'css', 'png', 'jpg', 'jpeg', 'gif', 'svg', 'ico', 'webp', 'woff', 'woff2'}
            if resource_ext in long_cache_exts:
                response.headers['Cache-Control'] = 'public, max-age=31536000, immutable'
            elif resource_ext == 'html':
                response.headers['Cache-Control'] = 'no-cache'
        else:
            # 鉴权闸门：启用访问密码且非本机访问时校验令牌，返回续期后的新令牌
            renewed_token = _enforce_access(request, request_env)
            function_params = request.function_params
            # logger.debug(f"request: {request.__dict__}")
            module = importlib.import_module(module_name)
            func = getattr(module, function_name)
            response = func(function_params, **request.__dict__)
            if not isinstance(response, HttpResponse):
                response = HttpResponse(data=response)
    except HttpException as e:
        if e.status_code in (301, 302):
            logger.warning(f"【{e.status_code}】 - {e.message}")
        else:
            logger.exception(f"HTTP 异常: {e.status_code} - {e.message}")
        response = HttpResponse(code=1, status_code=e.status_code, data=e.message, headers=e.headers)
    except ImportError as e:
        logger.exception(f"模块导入失败: {str(e)}", exc_info=True)
        response = HttpResponse(code=1, status_code=500, data=get_message('error.module_load_failed'))
    except AttributeError as e:
        if str(e).startswith("module 'actions.peers' has no attribute"):
            logger.exception(f"函数不存在: {str(e)}", exc_info=True)
            response = HttpResponse(code=1, status_code=404, data=get_message('error.api_not_found'))
        else:
            logger.exception(e)
            response = HttpResponse(code=1, status_code=500, data=str(e))
    except Exception as e:
        logger.exception(f"服务异常: {str(e)}")
        # 生产环境不暴露详细错误信息
        safe_error_msg = str(e) or "服务器内部错误，请稍后重试"
        response = HttpResponse(code=1, status_code=500, data=safe_error_msg)
    finally:
        # 令牌滑动续期通过 HttpOnly Cookie 下发；若 action 已显式设置
        # Set-Cookie（如登录、改密码），则以 action 为准，避免覆盖。
        if renewed_token and 'Set-Cookie' not in response.headers:
            response.headers['Set-Cookie'] = auth.token_cookie_header(renewed_token)
        response.fill_headers()
        resp_msg = ''
        # resp_msg = f"Status Code: {response.status_code}"
        # resp_msg += '' if not response.headers else '\nHeaders: ' + json.dumps(response.headers)
        if module_name == 'actions.monitor' and function_name == 'get_logs':
            resp_msg += f'Response {module_name}.{function_name}...'
        else:
            resp_msg += '' if not response.json else 'Response JSON: ' + json.dumps(response.json, ensure_ascii=False)
            resp_msg += '' if not response.file else 'Download File: ' + response.file
        logger.debug(f"{resp_msg}")
        if cgi_module:
            response.output_cgi()
        return response