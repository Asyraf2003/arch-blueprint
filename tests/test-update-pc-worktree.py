#!/usr/bin/env python3
"""Git-worktree preflight regression checks. No pacman/yay, network, or host edits.

Run: python3 tests/test-update-pc-worktree.py
"""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "desired/host/zenbook/bin/update-pc"


class UpdatePcWorktreeTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name)
        self.primary = self.home / "projects/arch/arch-blueprint"
        self.primary.mkdir(parents=True)
        self.main = self.home / "projects/arch-blueprint-main"
        self.run_git("init", "-b", "main", str(self.primary), cwd=self.home)
        self.run_git("config", "user.email", "test@example.invalid")
        self.run_git("config", "user.name", "Test")
        (self.primary / "README.md").write_text("fixture\n")
        self.run_git("add", "README.md")
        self.run_git("commit", "-qm", "fixture")
        self.run_git("switch", "-c", "feat/installer")
        self.run_git("worktree", "add", str(self.main), "main")
        self.env = os.environ.copy()
        self.env.update(HOME=str(self.home), XDG_RUNTIME_DIR=str(self.home))
        for key in ("ARCH_BLUEPRINT_REPO", "ARCH_BLUEPRINT_MAIN_WORKTREE"):
            self.env.pop(key, None)

    def run_git(self, *args, cwd=None):
        return subprocess.run(["git", *args], cwd=cwd or self.primary,
                              check=True, capture_output=True, text=True)

    def run_preflight(self, **environ):
        env = dict(self.env, **environ)
        return subprocess.run(["bash", str(SCRIPT), "--repo-preflight"],
                              cwd=self.primary, env=env, capture_output=True, text=True)

    def test_feature_branch_routes_to_clean_main_worktree(self):
        result = self.run_preflight()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("MAINTENANCE_REPO=" + str(self.main), result.stdout)
        self.assertIn("MAINTENANCE_BRANCH=main", result.stdout)
        self.assertIn("MAINTENANCE_STATUS=CLEAN", result.stdout)
        self.assertIn("UPDATE_PC=PASS", result.stdout)
        self.assertEqual(self.run_git("branch", "--show-current").stdout.strip(),
                         "feat/installer")

    def test_explicit_feature_override_must_fail_closed(self):
        result = self.run_preflight(ARCH_BLUEPRINT_REPO=str(self.primary))
        self.assertEqual(result.returncode, 11)
        self.assertIn("expected branch main", result.stderr)

    def test_missing_main_worktree_fails_without_switch(self):
        self.run_git("worktree", "remove", str(self.main))
        result = self.run_preflight()
        self.assertEqual(result.returncode, 11)
        self.assertIn("HINT: create a separate main worktree", result.stderr)
        self.assertEqual(self.run_git("branch", "--show-current").stdout.strip(),
                         "feat/installer")

    def test_dirty_main_worktree_fails_without_repair(self):
        (self.main / "README.md").write_text("changed\n")
        result = self.run_preflight()
        self.assertEqual(result.returncode, 12)
        self.assertIn("working tree is not clean", result.stderr)
        self.assertEqual((self.main / "README.md").read_text(), "changed\n")

    def test_primary_main_remains_supported(self):
        self.run_git("worktree", "remove", str(self.main))
        self.run_git("switch", "main")
        result = self.run_preflight()
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("MAINTENANCE_REPO=" + str(self.primary), result.stdout)


if __name__ == "__main__":
    unittest.main(verbosity=2)
