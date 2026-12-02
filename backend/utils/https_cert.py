#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""
HTTPS 自签证书生成（纯 Python 实现，基于 asn1crypto + rsa）
"""
import logging
import os
from datetime import datetime, timedelta, timezone

from utils import run_configs, ip_util

logger = logging.getLogger(__name__)

_CERT_DIR = 'https'
_CERT_NAME = 'server.crt'
_KEY_NAME = 'server.key'

# 飞牛（fnOS）远程访问域名，仅在飞牛系统下追加到证书 SAN
_FN_EXTRA_DOMAINS = (
    '*.fnos.net',
    '*.5ddd.com',
    'office.app.5ddd.com',
)


def cert_dir() -> str:
    return os.path.join(run_configs.data_dir(), _CERT_DIR)


def cert_file() -> str:
    return os.path.join(cert_dir(), _CERT_NAME)


def key_file() -> str:
    return os.path.join(cert_dir(), _KEY_NAME)


def ensure_cert(force: bool = False):
    """确保自签证书存在，返回 (cert_path, key_path)，生成失败时抛出异常。"""
    cp = cert_file()
    kp = key_file()
    if not force and os.path.exists(cp) and os.path.exists(kp):
        return cp, kp
    try:
        _generate(cp, kp)
        return cp, kp
    except Exception as e:
        logger.error("生成 HTTPS 自签证书失败: %s", e, exc_info=True)
        raise


def _collect_ips():
    ips = {'127.0.0.1'}
    try:
        for item in ip_util.get_lan_ips(
                exclude_virtual=True,
                only_private=True,
                exclude_down=True,
                only_default_gateway=False,
        ):
            ip = item.get('ip')
            if ip:
                ips.add(ip)
    except Exception as e:
        logger.warning("获取本机网卡 IP 失败: %s", e)
    # 仅保留 IPv4：asn1crypto 在 Windows 上对压缩形式 IPv6（如 ::1）解析存在缺陷
    return sorted(ip for ip in ips if ':' not in ip)


def _collect_domains():
    """收集证书 SAN 的域名：localhost 始终保留，飞牛系统额外追加远程访问域名。"""
    domains = ['localhost']
    if run_configs.is_fn_system() or run_configs.is_docker():
        domains.extend(_FN_EXTRA_DOMAINS)
    return domains


def _generate(cp, kp):
    import rsa as rsa_lib
    from asn1crypto import x509, keys, pem

    (pub_key, priv_key) = rsa_lib.newkeys(2048)

    # 用 rsa 库的整数参数直接构造 ASN.1 结构，绕开 PKCS#1/PKCS#8 格式转换的坑
    rsa_private_key = keys.RSAPrivateKey({
        'version': 0,
        'modulus': priv_key.n,
        'public_exponent': priv_key.e,
        'private_exponent': priv_key.d,
        'prime1': priv_key.p,
        'prime2': priv_key.q,
        'exponent1': priv_key.d % (priv_key.p - 1),
        'exponent2': priv_key.d % (priv_key.q - 1),
        'coefficient': pow(priv_key.q, -1, priv_key.p),
    })
    private_key_info = keys.PrivateKeyInfo.wrap(rsa_private_key, 'rsa')

    rsa_public_key = keys.RSAPublicKey({
        'modulus': pub_key.n,
        'public_exponent': pub_key.e,
    })
    public_key_info = keys.PublicKeyInfo.wrap(rsa_public_key, 'rsa')

    name = x509.Name.build({
        'common_name': 'EasyTier-EUI',
        'organization_name': 'EasyTier-EUI',
    })

    now = datetime.now(timezone.utc)

    general_names = [x509.GeneralName({'dns_name': d}) for d in _collect_domains()]
    for ip in _collect_ips():
        general_names.append(x509.GeneralName({'ip_address': ip}))
    san = x509.GeneralNames(general_names)

    extensions = [
        x509.Extension({
            'extn_id': 'basic_constraints',
            'critical': True,
            'extn_value': x509.BasicConstraints({'ca': False}),
        }),
        x509.Extension({
            'extn_id': 'key_usage',
            'critical': True,
            'extn_value': x509.KeyUsage(set(['digital_signature', 'key_encipherment'])),
        }),
        x509.Extension({
            'extn_id': 'extended_key_usage',
            'critical': False,
            'extn_value': x509.ExtKeyUsageSyntax(['server_auth']),
        }),
        x509.Extension({
            'extn_id': 'subject_alt_name',
            'critical': False,
            'extn_value': san,
        }),
    ]

    serial_number = int.from_bytes(os.urandom(16), 'big')

    tbs = x509.TbsCertificate({
        'version': 'v3',
        'serial_number': serial_number,
        'signature': {'algorithm': 'sha256_rsa'},
        'issuer': name,
        'validity': {
            'not_before': x509.Time({'utc_time': now - timedelta(days=1)}),
            'not_after': x509.Time({'utc_time': now + timedelta(days=3650)}),
        },
        'subject': name,
        'subject_public_key_info': public_key_info,
        'extensions': extensions,
    })

    signature = rsa_lib.sign(tbs.dump(), priv_key, 'SHA-256')

    cert = x509.Certificate({
        'tbs_certificate': tbs,
        'signature_algorithm': {'algorithm': 'sha256_rsa'},
        'signature_value': signature,
    })

    os.makedirs(os.path.dirname(cp), exist_ok=True)
    with open(cp, 'wb') as f:
        f.write(pem.armor('CERTIFICATE', cert.dump()))
    with open(kp, 'wb') as f:
        f.write(pem.armor('PRIVATE KEY', private_key_info.dump()))
    try:
        os.chmod(kp, 0o600)
    except Exception:
        pass
    logger.info("HTTPS 自签证书已生成: %s", cp)