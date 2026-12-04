# -*- coding: utf-8 -*-
"""
国际化支持 - 后端语言包
"""
import re
import sys
from contextvars import ContextVar
from typing import Dict, Any

from . import zh_CN
from . import zh_TW
from . import en_US
from . import de_DE
from . import fr_FR

# 支持的语言
SUPPORTED_LANGS = {
    'zh_CN': zh_CN.MESSAGES,
    'zh_TW': zh_TW.MESSAGES,
    'en_US': en_US.MESSAGES,
    'de_DE': de_DE.MESSAGES,
    'fr_FR': fr_FR.MESSAGES,
}

# 默认语言
DEFAULT_LANG = 'zh_CN'

# 上下文变量：存储当前请求的语言，线程/协程安全
lang_ctx: ContextVar[str] = ContextVar('current_lang', default=DEFAULT_LANG)

# 记录最后一次请求的语言（用于后台线程如通知更新等场景）
_last_lang: str = DEFAULT_LANG


def parse_accept_language(accept_lang: str) -> str:
    """
    解析 Accept-Language header，返回最匹配的支持语言
    
    Args:
        accept_lang: Accept-Language header 值
        
    Returns:
        支持的语言代码，如 'zh_CN', 'zh_TW', 'en_US', 'de_DE', 'fr_FR', 'ja_JP'
    """
    if not accept_lang:
        return DEFAULT_LANG
    
    # 分割语言标签，按权重排序
    languages = []
    for part in accept_lang.split(','):
        part = part.strip()
        if not part:
            continue
        if ';' in part:
            lang, q = part.split(';', 1)
            lang = lang.strip()
            if 'q=' in q:
                try:
                    q = float(q.split('q=')[1])
                except (ValueError, IndexError):
                    q = 1.0
            else:
                q = 1.0
        else:
            lang = part
            q = 1.0
        languages.append((-q, lang))
    
    # 按权重降序排序
    languages.sort()
    
    # 匹配支持的语言
    for _, lang in languages:
        lang_lower = lang.lower()
        # 精确匹配 zh-TW / zh-HK / zh-Hant 等
        if lang_lower in ('zh-tw', 'zh-hk', 'zh-hant', 'zhtw'):
            return 'zh_TW'
        if lang_lower.startswith('zh'):
            return 'zh_CN'
        if lang_lower.startswith('en'):
            return 'en_US'
        if lang_lower.startswith('de'):
            return 'de_DE'
        if lang_lower.startswith('fr'):
            return 'fr_FR'
        if lang_lower.startswith('ja'):
            return 'ja_JP'
    
    return DEFAULT_LANG


def set_lang(lang: str) -> None:
    """
    设置当前请求的语言，同时记录为最后一次请求语言

    Args:
        lang: 语言代码，如 'zh_CN', 'zh_TW', 'en_US', 'de_DE', 'fr_FR', 'ja_JP'
    """
    global _last_lang
    lang_ctx.set(lang)
    _last_lang = lang


def get_lang() -> str:
    """
    获取当前请求的语言

    Returns:
        语言代码
    """
    return lang_ctx.get()


def get_last_lang() -> str:
    """
    获取最后一次请求的语言（适用于后台线程等无请求上下文的场景）

    Returns:
        语言代码
    """
    return _last_lang


def get_message(key: str, lang: str = None, **kwargs: Any) -> str:
    """
    获取翻译消息
    
    Args:
        key: 消息键，格式如 "error.module_load_failed"
        lang: 可选，指定语言代码，不传则从 ContextVar 读取
        **kwargs: 插值参数
        
    Returns:
        翻译后的字符串，如果key不存在返回key本身
    """
    if lang is None:
        lang = lang_ctx.get()
    lang_messages = SUPPORTED_LANGS.get(lang, SUPPORTED_LANGS[DEFAULT_LANG])
    
    # 逐级查找
    current = lang_messages
    for part in key.split('.'):
        if isinstance(current, dict) and part in current:
            current = current[part]
        else:
            # key不存在，返回原key
            return key
    
    if not isinstance(current, str):
        return key
    
    # 处理插值 {name} {count} 等
    def replace_param(match):
        param_name = match.group(1)
        if param_name in kwargs:
            return str(kwargs[param_name])
        return match.group(0)
    
    return re.sub(r'\{(\w+)\}', replace_param, current)


def get_system_lang() -> str:
    """探测操作系统 UI 语言，映射到项目支持的语言代码。

    用于 splash 等早于 HTTP 请求语言上下文建立的场景：此时用户语言尚未通过
    Accept-Language 写入 _last_lang，只能依赖操作系统语言兜底。
    探测失败时静默回退到默认语言。
    """
    try:
        if sys.platform == 'win32':
            import ctypes
            langid = ctypes.windll.kernel32.GetUserDefaultUILanguage()
            primary = langid & 0x3FF
            if primary == 0x04:  # 中文
                # 子语言区分简繁：0x0804 简体、0x0404 繁体、0x0C04 香港、0x1004 新加坡
                return 'zh_TW' if langid in (0x0404, 0x0C04, 0x7C04) else 'zh_CN'
            if primary == 0x09:  # 英语
                return 'en_US'
            if primary == 0x07:  # 德语
                return 'de_DE'
            if primary == 0x0C:  # 法语
                return 'fr_FR'
        elif sys.platform == 'darwin':
            import subprocess
            result = subprocess.run(
                ['defaults', 'read', '-g', 'AppleLanguages'],
                capture_output=True, text=True, timeout=2)
            out = (result.stdout or '').lower()
            if 'zh-hant' in out or 'zh-tw' in out or 'zh-hk' in out:
                return 'zh_TW'
            if 'zh' in out:
                return 'zh_CN'
            if 'en' in out:
                return 'en_US'
            if 'de' in out:
                return 'de_DE'
            if 'fr' in out:
                return 'fr_FR'
    except Exception:
        pass
    return DEFAULT_LANG