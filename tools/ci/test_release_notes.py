#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Tests for tools/ci/release_notes.py."""

import os
import sys
import unittest

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from release_notes import ReleaseNotesError, extract_release_notes  # noqa: E402

SAMPLE = """## 3.1

### 2026-01-08 预发布
- 修复：问题 B

### 2026-01-05 预发布
- 新增：功能 A
- 优化：体验 C

### 2026-01-10 稳定版
- 修复：最终问题 D

## 3.0
- 历史内容
"""


class ReleaseNotesTests(unittest.TestCase):
    def test_prerelease_takes_latest_block(self):
        notes = extract_release_notes(SAMPLE, "3.1", True)
        self.assertEqual(
            notes,
            "### 2026-01-08 预发布\n- 修复：问题 B",
        )

    def test_stable_includes_all_blocks(self):
        notes = extract_release_notes(SAMPLE, "3.1", False)
        self.assertIn("### 2026-01-08 预发布", notes)
        self.assertIn("### 2026-01-05 预发布", notes)
        self.assertIn("### 2026-01-10 稳定版", notes)
        self.assertIn("修复：最终问题 D", notes)
        self.assertNotIn("历史内容", notes)

    def test_version_heading_mismatch_fails(self):
        with self.assertRaises(ReleaseNotesError):
            extract_release_notes(SAMPLE, "3.3", True)

    def test_empty_prerelease_block_fails(self):
        with self.assertRaises(ReleaseNotesError):
            extract_release_notes("## 3.1\n\n### 2026-01-08 预发布\n\n## 3.0\n", "3.1", True)

    def test_missing_subheading_fails_for_prerelease(self):
        with self.assertRaises(ReleaseNotesError):
            extract_release_notes("## 3.1\n- 新增：A\n", "3.1", True)


if __name__ == "__main__":
    unittest.main()
