#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Tests for tools/ci/release_notes.py."""

import os
import sys
import unittest
from pathlib import Path

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from release_notes import ReleaseNotesError, extract_release_notes  # noqa: E402

REPO_ROOT = Path(__file__).resolve().parents[2]

SAMPLE = """## 3.1

### 2026-01-08
- 修复：问题 B

### 2026-01-05
- 新增：功能 A
- 优化：体验 C

### 2026-01-10
- 修复：最终问题 D

## 3.0
- 历史内容
"""


class ReleaseNotesTests(unittest.TestCase):
    def test_prerelease_takes_latest_block(self):
        notes = extract_release_notes(SAMPLE, "3.1", True)
        self.assertEqual(
            notes,
            "### 2026-01-08\n- 修复：问题 B",
        )

    def test_stable_includes_all_blocks(self):
        notes = extract_release_notes(SAMPLE, "3.1", False)
        self.assertIn("### 2026-01-08", notes)
        self.assertIn("### 2026-01-05", notes)
        self.assertIn("### 2026-01-10", notes)
        self.assertIn("修复：最终问题 D", notes)
        self.assertNotIn("历史内容", notes)

    def test_version_heading_mismatch_fails(self):
        with self.assertRaises(ReleaseNotesError):
            extract_release_notes(SAMPLE, "3.3", True)

    def test_empty_prerelease_block_fails(self):
        with self.assertRaises(ReleaseNotesError):
            extract_release_notes("## 3.1\n\n### 2026-01-08\n\n## 3.0\n", "3.1", True)

    def test_missing_subheading_fails_for_prerelease(self):
        with self.assertRaises(ReleaseNotesError):
            extract_release_notes("## 3.1\n- 新增：A\n", "3.1", True)


class ReleaseWorkflowTests(unittest.TestCase):
    def test_release_body_header_uses_app_version_only(self):
        workflow = (REPO_ROOT / ".github" / "workflows" / "rust-build.yml").read_text(
            encoding="utf-8"
        )
        self.assertIn(
            "EasyTier-EUI ${{ needs.version-info.outputs.version }}",
            workflow,
        )
        self.assertNotIn(
            "EasyTier-EUI ${{ needs.version-info.outputs.version }} (EasyTier",
            workflow,
        )


if __name__ == "__main__":
    unittest.main()
