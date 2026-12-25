#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Generate PBKDF2 / token golden vectors matching backend/http_dispatcher/auth.py.

Run with Python 3.12+ (stdlib only):
    python gen_pbkdf2_golden.py > golden/pbkdf2_legacy.json
"""
import base64
import hashlib
import hmac
import json
import os
import sys

ITERATIONS = 120000
PASSWORD = "legacy-Passw0rd!"
SALT_HEX = "00112233445566778899aabbccddeeff"
TOKEN_PAYLOAD = "1893456000"  # 2030-01-01T00:00:00Z, monotonic far-future expiry


def main() -> None:
    salt = bytes.fromhex(SALT_HEX)
    pwd_hash = hashlib.pbkdf2_hmac("sha256", PASSWORD.encode("utf-8"), salt, ITERATIONS)
    hash_hex = pwd_hash.hex()
    signing_key = f"{SALT_HEX}:{hash_hex}".encode("utf-8")
    sig = hmac.new(signing_key, TOKEN_PAYLOAD.encode("utf-8"), hashlib.sha256).hexdigest()
    encoded = base64.urlsafe_b64encode(TOKEN_PAYLOAD.encode("utf-8")).decode("utf-8").rstrip("=")
    out = {
        "source": "backend/http_dispatcher/auth.py (CPython 3.12 hashlib)",
        "iterations": ITERATIONS,
        "password": PASSWORD,
        "salt_hex": SALT_HEX,
        "hash_hex": hash_hex,
        "token_payload": TOKEN_PAYLOAD,
        "token_sig_hex": sig,
        "token": f"{encoded}.{sig}",
    }
    text = json.dumps(out, indent=2, ensure_ascii=True) + "\n"
    if len(sys.argv) > 1:
        out_path = sys.argv[1]
        os.makedirs(os.path.dirname(os.path.abspath(out_path)), exist_ok=True)
        with open(out_path, "w", encoding="utf-8", newline="\n") as f:
            f.write(text)
    else:
        sys.stdout.write(text)


if __name__ == "__main__":
    main()
