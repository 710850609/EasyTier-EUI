#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
无状态访问鉴权

设计要点：
- 访问密码使用 PBKDF2 加盐哈希持久化存储，不保存明文。
- 令牌为自包含过期时间的 HMAC 签名令牌，密钥复用密码哈希，
  因此无需服务端内存存储，可同时兼容线程模式与飞牛 CGI 模式。
- 令牌校验通过后按阈值滑动续期（剩余有效期不足一半时才重新签发），
  活跃用户不会被踢下线，闲置超过有效期后自动失效。
"""
import base64
import hashlib
import hmac
import json
import logging
import os
import secrets
import time
from urllib.parse import urlparse

from utils import app_settings, run_configs

logger = logging.getLogger(__name__)

# 令牌有效期（秒）：默认 30 分钟，可在设置页「安全访问」中调整
DEFAULT_TOKEN_TTL_SECONDS = 30 * 60

# 用户可配置的有效期上下界（秒），避免误设为 0 或过长
MIN_TOKEN_TTL_SECONDS = 60
MAX_TOKEN_TTL_SECONDS = 7 * 24 * 60 * 60

# 令牌 Cookie 名称（HttpOnly，前端 JS 无法读取，阻断 XSS 窃取）
TOKEN_COOKIE_NAME = 'eui_token'

# 密码 PBKDF2 迭代次数
PBKDF2_ITERATIONS = 120000

# setting.json 中的存储键
SETTINGS_KEY_SALT = 'access_password_salt'
SETTINGS_KEY_HASH = 'access_password_hash'
SETTINGS_KEY_LOCAL_AUTH = 'local_access_auth'
SETTINGS_KEY_TOKEN_TTL = 'access_token_ttl_seconds'


def is_enabled() -> bool:
    """是否启用了访问密码"""
    salt = app_settings.get(SETTINGS_KEY_SALT)
    pwd_hash = app_settings.get(SETTINGS_KEY_HASH)
    return bool(salt and pwd_hash)


def hash_password(password: str) -> tuple:
    """生成密码的加盐哈希，返回 (salt_hex, hash_hex)"""
    salt = secrets.token_bytes(16)
    dk = hashlib.pbkdf2_hmac('sha256', password.encode('utf-8'), salt, PBKDF2_ITERATIONS)
    return salt.hex(), dk.hex()


def verify_password(password: str, salt_hex: str, pwd_hash_hex: str) -> bool:
    """校验密码是否正确，使用常量时间比较防止时序攻击"""
    if not password or not salt_hex or not pwd_hash_hex:
        return False
    try:
        salt = bytes.fromhex(salt_hex)
        expected = bytes.fromhex(pwd_hash_hex)
    except (ValueError, TypeError):
        return False
    dk = hashlib.pbkdf2_hmac('sha256', password.encode('utf-8'), salt, PBKDF2_ITERATIONS)
    return hmac.compare_digest(dk, expected)


def is_local_auth_enabled() -> bool:
    """是否开启了「本地访问认证」：开启后本机回环访问同样需要令牌"""
    return bool(app_settings.get(SETTINGS_KEY_LOCAL_AUTH, False))


def set_local_auth(enabled: bool) -> bool:
    """设置「本地访问认证」开关"""
    app_settings.save(SETTINGS_KEY_LOCAL_AUTH, bool(enabled))
    return bool(enabled)


def get_token_ttl() -> int:
    """读取访问令牌有效期（秒），缺失或非法时回退默认值，并夹取到合法范围"""
    try:
        ttl = int(app_settings.get(SETTINGS_KEY_TOKEN_TTL, DEFAULT_TOKEN_TTL_SECONDS))
    except (TypeError, ValueError):
        ttl = DEFAULT_TOKEN_TTL_SECONDS
    return max(MIN_TOKEN_TTL_SECONDS, min(MAX_TOKEN_TTL_SECONDS, ttl))


def set_token_ttl(seconds: int) -> int:
    """设置访问令牌有效期（秒），越界时夹取到合法范围后持久化"""
    try:
        ttl = int(seconds)
    except (TypeError, ValueError):
        ttl = DEFAULT_TOKEN_TTL_SECONDS
    ttl = max(MIN_TOKEN_TTL_SECONDS, min(MAX_TOKEN_TTL_SECONDS, ttl))
    app_settings.save(SETTINGS_KEY_TOKEN_TTL, ttl)
    return ttl


def set_password(password: str):
    """设置或清除访问密码。设置成功返回新令牌，清除返回 None"""
    if not password:
        app_settings.save(SETTINGS_KEY_HASH, None)
        app_settings.save(SETTINGS_KEY_SALT, None)
        # 清除访问密码时同步关闭「本地访问认证」，避免留下无意义的开关状态
        app_settings.save(SETTINGS_KEY_LOCAL_AUTH, False)
        return None
    salt_hex, pwd_hash_hex = hash_password(password)
    app_settings.save(SETTINGS_KEY_SALT, salt_hex)
    app_settings.save(SETTINGS_KEY_HASH, pwd_hash_hex)
    return issue_token(salt_hex, pwd_hash_hex)


def _signing_key(salt_hex: str, pwd_hash_hex: str) -> bytes:
    return f"{salt_hex}:{pwd_hash_hex}".encode('utf-8')


def _sign(payload: str, key: bytes) -> str:
    return hmac.new(key, payload.encode('utf-8'), hashlib.sha256).hexdigest()


def issue_token(salt_hex: str, pwd_hash_hex: str, ttl: int = None) -> str:
    """签发令牌，令牌内容为过期时间戳，附加 HMAC 签名"""
    ttl = get_token_ttl() if ttl is None else ttl
    exp = int(time.time()) + ttl
    payload = str(exp)
    sig = _sign(payload, _signing_key(salt_hex, pwd_hash_hex))
    encoded = base64.urlsafe_b64encode(payload.encode('utf-8')).decode('utf-8').rstrip('=')
    return f"{encoded}.{sig}"


def verify_token(token: str, salt_hex: str, pwd_hash_hex: str):
    """校验令牌，合法且未过期返回 {'exp': ...}，否则返回 None"""
    if not token or '.' not in token or not salt_hex or not pwd_hash_hex:
        return None
    encoded, sig = token.rsplit('.', 1)
    try:
        payload = base64.urlsafe_b64decode(encoded + '=' * (-len(encoded) % 4)).decode('utf-8')
        exp = int(payload)
    except (ValueError, TypeError, UnicodeDecodeError):
        return None
    expected_sig = _sign(payload, _signing_key(salt_hex, pwd_hash_hex))
    if not hmac.compare_digest(sig, expected_sig):
        return None
    if time.time() > exp:
        return None
    return {'exp': exp}


def verify_and_renew(token: str):
    """校验令牌，返回 (valid, renewed_token)。

    - valid=False：令牌缺失 / 伪造 / 过期。
    - valid=True：renewed_token 为续期后的新令牌；
      剩余有效期充足时为 None，表示本次无需续期。
    """
    salt_hex = app_settings.get(SETTINGS_KEY_SALT)
    pwd_hash_hex = app_settings.get(SETTINGS_KEY_HASH)
    result = verify_token(token, salt_hex, pwd_hash_hex)
    if not result:
        return False, None
    remaining = result['exp'] - time.time()
    if remaining <= get_token_ttl() // 2:
        return True, issue_token(salt_hex, pwd_hash_hex)
    return True, None


def _env_get(env, key, default=''):
    """优先从显式传入的请求上下文取值，未传则回退到进程环境变量（CGI 模式）。"""
    if env is not None:
        return env.get(key, default)
    return os.environ.get(key, default)


def extract_token(env=None) -> str:
    """从 HttpOnly Cookie 提取访问令牌。

    访问令牌存储在 HttpOnly Cookie 中，前端 JS 无法读取，
    从根本上阻断 XSS 窃取令牌；同时不再占用 Authorization 头
    （该头在飞牛系统上被反向代理注入 trim <fnid> 占用），彻底解耦。
    """
    cookie_header = _env_get(env, 'HTTP_COOKIE', '')
    for item in cookie_header.split(';'):
        name, _, value = item.strip().partition('=')
        if name == TOKEN_COOKIE_NAME and value:
            return value
    return ''


def _cookie_secure_flag() -> str:
    """HTTPS 生效时 Cookie 追加 Secure，防止令牌经明文 HTTP 泄露。"""
    if run_configs.is_fn_system():
        https = False
    elif run_configs.is_openwrt():
        # OpenWrt 由 uhttpd 托管 HTTPS：以网关传入的 HTTPS/转发抬头为准。
        proto = os.environ.get('HTTP_X_FORWARDED_PROTO', '').split(',')[0].strip().lower()
        https = (
            os.environ.get('HTTPS', '').lower() in ('on', '1', 'true')
            or proto == 'https'
            or os.environ.get('REQUEST_SCHEME', '').lower() == 'https'
        )
    else:
        https = bool(app_settings.get('https_enabled', False))
    return '; Secure' if https else ''


def token_cookie_header(token: str) -> str:
    """构造签发令牌的 Set-Cookie 头。

    HttpOnly 阻断 JS 读取，SameSite=Strict 防 CSRF，Max-Age 与令牌有效期一致，
    Secure 在 HTTPS 启用时防止明文传输泄露。
    """
    return (
        f"{TOKEN_COOKIE_NAME}={token}; "
        f"Path=/; HttpOnly; SameSite=Strict; Max-Age={get_token_ttl()}{_cookie_secure_flag()}"
    )


def clear_token_cookie_header() -> str:
    """构造清除令牌的 Set-Cookie 头"""
    return f"{TOKEN_COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0{_cookie_secure_flag()}"


def _is_loopback(ip: str) -> bool:
    """判断 IP 是否为回环地址"""
    return ip in ('127.0.0.1', '::1', 'localhost', '0:0:0:0:0:0:0:1')


def is_local_ip(ip: str) -> bool:
    """判断 IP 是否属于本机回环地址。"""
    return bool(ip) and _is_loopback(ip)


def _is_proxy_marker(ip: str) -> bool:
    """识别反向代理占位地址：飞牛 CGI 给 '@'，nginx 等给回环地址。"""
    return ip in ('', '@') or _is_loopback(ip)


def get_client_ip(env=None) -> str:
    """获取客户端真实 IP。

    - 直连场景：REMOTE_ADDR 为内核给出的可信 TCP 对端，直接返回，不信任可伪造的 IP 头。
    - 反向代理场景：REMOTE_ADDR 为占位符（'@'）或回环地址，此时才解析代理注入的
      X-Real-IP / X-Forwarded-For；无法解析时返回占位值（'@'），保证 fail-closed。
    """
    remote_addr = _env_get(env, 'REMOTE_ADDR', '').strip()
    if remote_addr and not _is_proxy_marker(remote_addr):
        return remote_addr

    real_ip = _env_get(env, 'HTTP_X_REAL_IP', '').strip()
    if real_ip:
        return real_ip.split(',')[0].strip()

    forwarded_for = _env_get(env, 'HTTP_X_FORWARDED_FOR', '').strip()
    if forwarded_for:
        # 可信代理（如 nginx $proxy_add_x_forwarded_for）会把真实客户端 IP
        # 追加到列表末尾，因此取最后一个元素，避免信任客户端伪造的前缀。
        parts = [p.strip() for p in forwarded_for.split(',') if p.strip()]
        if parts:
            return parts[-1]

    return remote_addr


def is_local_client(env=None) -> bool:
    """判断请求是否来自本机（回环地址）。无法确认来源时按非本地处理，安全优先。"""
    client_ip = get_client_ip(env)
    logger.debug(f"请求客户端 IP: {client_ip}")
    if not client_ip or client_ip == '@':
        return False
    return _is_loopback(client_ip)


def _origin_to_host(origin: str) -> str:
    """从 Origin 头提取 netloc（host[:port]），如 'http://127.0.0.1:5666' -> '127.0.0.1:5666'"""
    if not origin:
        return ''
    try:
        return urlparse(origin).netloc
    except ValueError:
        return ''


def is_cross_site_request(method: str, env=None) -> bool:
    """判断是否为浏览器跨站请求（CSRF）。

    仅针对状态变更请求（POST/PUT/DELETE 等）生效，GET/HEAD/OPTIONS 只读请求无需拦截。
    依赖浏览器附加、JS 无法伪造的请求来源标记（Sec-Fetch-Site、Origin）进行识别。
    """
    if not method:
        return False
    if method.upper() in ('GET', 'HEAD', 'OPTIONS'):
        return False
    # Sec-Fetch-Site: same-origin / same-site / cross-site / none
    sec_fetch_site = _env_get(env, 'HTTP_SEC_FETCH_SITE', '').strip().lower()
    if sec_fetch_site == 'cross-site':
        return True
    origin = _env_get(env, 'HTTP_ORIGIN', '').strip()
    if origin:
        host = _env_get(env, 'HTTP_HOST', '').strip()
        origin_host = _origin_to_host(origin)
        if origin_host and host and origin_host != host:
            return True
    return False


# 下载一次性令牌有效期（秒）
DOWNLOAD_TOKEN_TTL_SECONDS = 60


def _download_token_dir() -> str:
    """一次性下载令牌的落盘目录（文件持久化，兼容线程模式与飞牛 CGI 模式）"""
    return os.path.join(run_configs.data_dir(), 'download_tokens')


def _download_token_file(nonce: str) -> str:
    return os.path.join(_download_token_dir(), f'{nonce}.json')


def issue_download_token() -> str:
    """签发一次性下载令牌，供前端拼接到下载 URL 上。

    外部下载器（系统浏览器、Android DownloadManager）无法携带 HttpOnly Cookie，
    因此将一次性令牌放入 URL 查询参数完成鉴权。未启用访问密码时返回空串。
    """
    salt_hex = app_settings.get(SETTINGS_KEY_SALT)
    pwd_hash_hex = app_settings.get(SETTINGS_KEY_HASH)
    if not salt_hex or not pwd_hash_hex:
        return ''
    nonce = secrets.token_urlsafe(16)
    sig = _sign(nonce, _signing_key(salt_hex, pwd_hash_hex))
    token = f'{nonce}.{sig}'
    token_file = _download_token_file(nonce)
    os.makedirs(os.path.dirname(token_file), exist_ok=True)
    with open(token_file, 'w', encoding='utf-8') as f:
        json.dump({'exp': time.time() + DOWNLOAD_TOKEN_TTL_SECONDS}, f)
    _sweep_download_tokens()
    return token


def _sweep_download_tokens():
    """清理过期的下载令牌文件，避免目录无限增长"""
    token_dir = _download_token_dir()
    try:
        entries = os.listdir(token_dir)
    except OSError:
        return
    now = time.time()
    for name in entries:
        path = os.path.join(token_dir, name)
        try:
            if now - os.path.getmtime(path) > DOWNLOAD_TOKEN_TTL_SECONDS:
                os.remove(path)
        except OSError:
            continue


def verify_download_token(token: str) -> bool:
    """校验一次性下载令牌：签名合法、未过期且仅能使用一次。"""
    if not token or '.' not in token:
        return False
    nonce, sig = token.split('.', 1)
    salt_hex = app_settings.get(SETTINGS_KEY_SALT)
    pwd_hash_hex = app_settings.get(SETTINGS_KEY_HASH)
    if not salt_hex or not pwd_hash_hex:
        return False
    if not hmac.compare_digest(sig, _sign(nonce, _signing_key(salt_hex, pwd_hash_hex))):
        return False
    token_file = _download_token_file(nonce)
    try:
        with open(token_file, 'r', encoding='utf-8') as f:
            exp = float(json.load(f).get('exp', 0))
    except (OSError, ValueError):
        return False
    if time.time() > exp:
        try:
            os.remove(token_file)
        except OSError:
            pass
        return False
    # 校验通过后立即移除，保证一次性
    try:
        os.remove(token_file)
    except OSError:
        return False
    return True