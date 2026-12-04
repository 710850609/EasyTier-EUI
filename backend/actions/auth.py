#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
访问鉴权相关 API
"""
import logging
import secrets
import string
import threading
import time
from pathlib import Path

from http_dispatcher import auth
from http_dispatcher.dispatcher import HttpException, HttpResponse
from locales import get_message
from utils import run_configs

logger = logging.getLogger(__name__)

class _AttemptGuard:
    """通用失败退避控制器：指数退避 + 阈值锁定 + 超时清零。

    状态保存在进程内存（dict + 线程锁），仅适用于单进程多线程模式。
    未来若需支持飞牛 CGI（每个请求独立进程），只需替换内部存储为文件持久化，
    对外接口 acquire/record_failure/reset 保持不变，即可让所有使用方同时生效。
    """

    def __init__(self, max_failures=7, base_delay=1.0, max_delay=30.0,
                 lockout_seconds=60.0, reset_seconds=300.0, free_failures=0):
        self.max_failures = max_failures
        self.base_delay = base_delay
        self.max_delay = max_delay
        self.lockout_seconds = lockout_seconds
        self.reset_seconds = reset_seconds
        self.free_failures = free_failures
        self._records = {}
        self._lock = threading.Lock()

    def acquire(self, key):
        """返回本次尝试允许的等待延时（秒）；若已锁定则返回 None。"""
        now = time.monotonic()
        with self._lock:
            rec = self._records.get(key)
            if rec:
                if rec['locked_until'] > now:
                    return None
                if now - rec['last_failure'] > self.reset_seconds:
                    rec['failures'] = 0
            else:
                rec = {'failures': 0, 'locked_until': 0.0, 'last_failure': now}
                self._records[key] = rec
            # 前 free_failures 次失败免等待，之后开始指数退避
            if rec['failures'] < self.free_failures:
                return 0.0
            return min(self.base_delay * (2 ** rec['failures']), self.max_delay)

    def record_failure(self, key):
        now = time.monotonic()
        with self._lock:
            rec = self._records.setdefault(
                key, {'failures': 0, 'locked_until': 0.0, 'last_failure': now}
            )
            rec['failures'] += 1
            rec['last_failure'] = now
            if rec['failures'] >= self.max_failures:
                rec['locked_until'] = now + self.lockout_seconds

    def reset(self, key):
        with self._lock:
            self._records.pop(key, None)

    def is_locked(self, key):
        """当前是否处于锁定状态"""
        now = time.monotonic()
        with self._lock:
            rec = self._records.get(key)
            return bool(rec and rec['locked_until'] > now)

    def remaining_lockout(self, key):
        """返回距离解锁的剩余秒数（未锁定时为 0）"""
        now = time.monotonic()
        with self._lock:
            rec = self._records.get(key)
            if rec and rec['locked_until'] > now:
                return max(0.0, rec['locked_until'] - now)
        return 0.0


# 登录与改密共用的失败退避控制器，两个接口以不同 key 独立计数
_attempt_guard = _AttemptGuard(free_failures=2)


def _client_ip_from_kwargs(kwargs):
    """从 dispatcher 注入的请求上下文获取客户端 IP，无法获取时按未知处理"""
    ip = (kwargs or {}).get('client_ip')
    return ip or 'unknown'


def _locked_exception(guard_key, client_ip):
    """构造「已锁定」异常：429 + Retry-After 剩余锁定秒数，前端据此展示倒计时"""
    remaining = _attempt_guard.remaining_lockout(guard_key)
    logger.warning(f"尝试过于频繁，已锁定 IP: {client_ip}（剩余 {remaining:.0f} 秒）")
    return HttpException(
        status_code=429,
        message=get_message('error.access_login_locked'),
        headers={'Retry-After': str(int(remaining))},
    )


def status(params=None, *args, **kwargs):
    """返回鉴权状态，供前端决定是否展示登录界面"""
    client_ip = _client_ip_from_kwargs(kwargs)
    return {
        'enabled': auth.is_enabled(),
        'is_local': auth.is_local_ip(client_ip) if client_ip != 'unknown' else False,
    }


def get_download_token(params=None, *args, **kwargs):
    """签发一次性下载令牌，供前端拼接到下载 URL 上（外部下载器无法携带 Cookie）"""
    return {'token': auth.issue_download_token()}


def login(params=None, *args, **kwargs):
    """校验访问密码并签发令牌，通过 HttpOnly Cookie 返回"""
    if not auth.is_enabled():
        raise HttpException(get_message('error.access_password_not_enabled'))
    params = params or {}
    password = params.get('password', '') or ''
    client_ip = _client_ip_from_kwargs(kwargs)

    guard_key = f"login:{client_ip}"
    delay = _attempt_guard.acquire(guard_key)
    if delay is None:
        raise _locked_exception(guard_key, client_ip)

    salt_hex = auth.app_settings.get(auth.SETTINGS_KEY_SALT)
    pwd_hash_hex = auth.app_settings.get(auth.SETTINGS_KEY_HASH)
    if not auth.verify_password(password, salt_hex, pwd_hash_hex):
        logger.warning("访问密码校验失败")
        _attempt_guard.record_failure(guard_key)
        # 本次失败刚好触发锁定则直接返回锁定状态，否则告知客户端本次退避等待时长
        if _attempt_guard.is_locked(guard_key):
            raise _locked_exception(guard_key, client_ip)
        raise HttpException(
            status_code=401,
            message=get_message('error.access_password_incorrect'),
            headers={'Retry-After': str(int(delay))},
        )
    _attempt_guard.reset(guard_key)
    token = auth.issue_token(salt_hex, pwd_hash_hex)
    logger.info("访问密码校验成功，已签发访问令牌")
    return HttpResponse(
        data={
            'expires_in': auth.get_token_ttl(),
            'message': get_message('auth.login_success'),
        },
        headers={'Set-Cookie': auth.token_cookie_header(token)},
    )


def set_password(params=None, *args, **kwargs):
    """设置或清除访问密码（已启用时均需校验旧密码），通过 HttpOnly Cookie 返回新令牌"""
    params = params or {}
    password = params.get('password', '') or ''
    old_password = params.get('old_password', '') or ''
    client_ip = _client_ip_from_kwargs(kwargs)
    # 设置密码时（非空）要求至少 4 位，清除时允许为空
    if password and len(password) < 4:
        raise HttpException(
            status_code=400,
            message=get_message('error.access_password_too_short'),
        )
    # 已启用密码时，修改/清除均需校验旧密码，防止凭证泄露后被篡改或清除；
    # 本机回环访问视为可信（等同物理接触），豁免旧密码校验
    is_local = auth.is_local_ip(client_ip)
    if auth.is_enabled() and not is_local:
        guard_key = f"set_password:{client_ip}"
        delay = _attempt_guard.acquire(guard_key)
        if delay is None:
            raise _locked_exception(guard_key, client_ip)
        salt_hex = auth.app_settings.get(auth.SETTINGS_KEY_SALT)
        pwd_hash_hex = auth.app_settings.get(auth.SETTINGS_KEY_HASH)
        if not auth.verify_password(old_password, salt_hex, pwd_hash_hex):
            logger.warning("旧密码校验失败，拒绝修改/清除访问密码")
            _attempt_guard.record_failure(guard_key)
            if _attempt_guard.is_locked(guard_key):
                raise _locked_exception(guard_key, client_ip)
            raise HttpException(
                status_code=401,
                message=get_message('error.access_old_password_incorrect'),
                headers={'Retry-After': str(int(delay))},
            )
        _attempt_guard.reset(guard_key)
    token = auth.set_password(password)
    if password:
        logger.info("已更新访问密码")
        return HttpResponse(
            data={
                'enabled': True,
                'message': get_message('auth.password_set'),
            },
            headers={'Set-Cookie': auth.token_cookie_header(token)},
        )
    logger.info("已清除访问密码")
    return HttpResponse(
        data={
            'enabled': False,
            'message': get_message('auth.password_cleared'),
        },
        headers={'Set-Cookie': auth.clear_token_cookie_header()},
    )


def set_local_access_auth(params=None, *args, **kwargs):
    """设置「本地访问认证」开关：开启后本机回环访问同样需要校验令牌。

    仅当访问密码已启用时才允许开启，避免在无密码时开启导致无法回退的鉴权死锁。
    """
    params = params or {}
    enabled = bool(params.get('enabled', False))
    if enabled and not auth.is_enabled():
        raise HttpException(get_message('error.access_password_not_enabled'))
    auth.set_local_auth(enabled)
    return {'enabled': auth.is_local_auth_enabled()}


def set_token_ttl(params=None, *args, **kwargs):
    """设置访问令牌有效期（秒），越界时由后端夹取到合法范围"""
    params = params or {}
    seconds = params.get('seconds', auth.DEFAULT_TOKEN_TTL_SECONDS)
    ttl = auth.set_token_ttl(seconds)
    logger.info(f"已更新访问令牌有效期: {ttl} 秒")
    return {'token_ttl': ttl}


def reset_password(params=None, *args, **kwargs):
    """忘记密码：生成 12 位随机新密码并写入 access_password.txt，返回密码文件路径。

    新密码仅写入本机文件，接口本身不返回明文，避免密码在传输链路中泄露。
    文件落盘位置：
    - 飞牛系统：config_dir 的上一级（共享目录，可在文件管理器直接查看）
    - 其余平台（Windows/Linux/macOS/Android）：log_dir 的上一级
    """
    alphabet = string.ascii_letters + string.digits
    new_password = ''.join(secrets.choice(alphabet) for _ in range(12))
    auth.set_password(new_password)

    if run_configs.is_fn_system():
        target_dir = Path(run_configs.config_dir()).parent
    else:
        target_dir = Path(run_configs.log_dir()).parent
    target_dir.mkdir(parents=True, exist_ok=True)
    password_file = target_dir / 'access_password.txt'
    password_file.write_text(new_password, encoding='utf-8')

    logger.info(f"已重置访问密码，密码文件: {password_file}")
    return {'password_file': str(password_file)}