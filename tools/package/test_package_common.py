#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""FFI version detection tests for tools/package/package_common.py."""

import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from package_common import (  # noqa: E402
    apply_release_parity,
    compose_build_version,
    detect_ffi_version,
    et_versions_compatible,
)


class DetectFfiVersionTests(unittest.TestCase):
    def test_binary_embedded_version(self):
        with tempfile.TemporaryDirectory(prefix="eui-ffi-test-") as tmp:
            lib = Path(tmp) / "libeasytier_ffi.so"
            lib.write_bytes(b"\x00header\x00 2.7.1-0d9c52b1-20261115 \x00tail")
            self.assertEqual(
                detect_ffi_version([lib]),
                "2.7.1-0d9c52b1-20261115",
            )

    def test_build_info_metadata_fallback(self):
        with tempfile.TemporaryDirectory(prefix="eui-ffi-test-") as tmp:
            lib = Path(tmp) / "libeasytier_ffi.so"
            lib.write_bytes(b"no embedded version")
            (Path(tmp) / "BUILD_INFO.txt").write_text(
                "source_version=2.7.1\nsource_commit=0d9c52b1abcdef\n",
                encoding="utf-8",
            )
            self.assertEqual(detect_ffi_version([lib]), "2.7.1-0d9c52b1")

    def test_ffi_version_txt_fallback(self):
        with tempfile.TemporaryDirectory(prefix="eui-ffi-test-") as tmp:
            lib = Path(tmp) / "libeasytier_ffi.so"
            lib.write_bytes(b"no embedded version")
            (Path(tmp) / "ffi-version.txt").write_text(
                "ffi_version=v2.7.1-0d9c52b1\n",
                encoding="utf-8",
            )
            self.assertEqual(detect_ffi_version([lib]), "2.7.1-0d9c52b1")

    def test_missing_paths_returns_empty(self):
        with tempfile.TemporaryDirectory(prefix="eui-ffi-test-") as tmp:
            self.assertEqual(detect_ffi_version([Path(tmp) / "missing.so"]), "")

    def test_first_match_wins(self):
        with tempfile.TemporaryDirectory(prefix="eui-ffi-test-") as tmp:
            first = Path(tmp) / "first.so"
            second = Path(tmp) / "second.so"
            first.write_bytes(b"no version")
            second.write_bytes(b"3.0.0-12345678-20261230")
            self.assertEqual(
                detect_ffi_version([first, second]),
                "3.0.0-12345678-20261230",
            )

    def test_et_version_compatibility(self):
        self.assertTrue(et_versions_compatible("2.7.1", "2.7.1-0d9c52b1"))
        self.assertFalse(et_versions_compatible("2.7.1", "2.7.2-0d9c52b1"))


class ReleaseVersionParityTests(unittest.TestCase):
    def test_prerelease_keeps_odd_minor(self):
        self.assertEqual(apply_release_parity("3.1", True), "3.1")
        self.assertEqual(apply_release_parity("3.3", True), "3.3")

    def test_stable_increments_odd_minor_to_even(self):
        self.assertEqual(apply_release_parity("3.1", False), "3.2")
        self.assertEqual(apply_release_parity("3.3", False), "3.4")

    def test_prerelease_rejects_even_minor(self):
        with self.assertRaises(SystemExit):
            apply_release_parity("3.0", True)
        with self.assertRaises(SystemExit):
            apply_release_parity("3.2", True)

    def test_stable_rejects_even_minor(self):
        with self.assertRaises(SystemExit):
            apply_release_parity("3.0", False)
        with self.assertRaises(SystemExit):
            apply_release_parity("3.2", False)

    def test_composed_versions(self):
        self.assertEqual(
            compose_build_version("3.1", "2.7.2", True, suffix="12345"),
            "3.1.020702-12345",
        )
        self.assertEqual(
            compose_build_version("3.2", "2.7.2", False),
            "3.2.020702",
        )


if __name__ == "__main__":
    unittest.main()
