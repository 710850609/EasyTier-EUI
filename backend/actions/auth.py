#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
访问鉴权相关 API
"""
import logging
import threading
import time

from http_dispatcher import auth
from http_dispatcher.dispatcher import HttpException, HttpResponse
from locales import get_message

logger = logging.getLogger(__name__)

class _AttemptGuard:
    """通用失败退避控制器：指数退避 + 阈值锁定 + 超时清零。

    状态保存在进程内存（dict + 线程锁），仅适用于单进程多线程模式。
    未来若需支持飞牛 CGI（每个请求独立进程），只需替换内部存储为文件持久化，
    对外接口 acquire/record_failure/reset 保持不变，即可让所有使用方同时生效。
    """

    def __init__(self, max_failures=5, base_delay=1.0, max_delay=30.0,
                 lockout_seconds=60.0, reset_seconds=300.0):
        self.max_failures = max_failures
        self.base_delay = base_delay
        self.max_delay = max_delay
        self.lockout_seconds = lockout_seconds
        self.reset_seconds = reset_seconds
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
_attempt_guard = _AttemptGuard()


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
            'expires_in': auth.TOKEN_TTL_SECONDS,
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
    # 已启用密码时，修改/清除均需校验旧密码，防止凭证泄露后被篡改或清除
    if auth.is_enabled():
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