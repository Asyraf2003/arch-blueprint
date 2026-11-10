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
        self.primary = self.home / "arch-blueprint"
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

    def full_update(self, *, capture_fail_at="0", yay_exit="0"):
        # Isolate every native mutation. Exercise actual shell control flow,
        # including the EXIT trap; the recovery engine has its own native fixture.
        for feature in ("input", "gesture"):
            path = self.main / f"desired/host/zenbook/{feature}/reconcile.sh"
            path.parent.mkdir(parents=True)
            path.write_text("exit 0\n")
        self.run_git("add", "desired", cwd=self.main)
        self.run_git("commit", "-qm", "fixture owners", cwd=self.main)
        commands = self.home / "commands"
        commands.mkdir()
        stubs = {
            "python3": '''#!/bin/bash
n=$(cat "$HOME/capture-count" 2>/dev/null || echo 0)
n=$((n+1)); echo "$n" > "$HOME/capture-count"
if [[ "$*" == *--before-update* ]]; then
  echo capture-before >> "$HOME/order"
else
  echo capture >> "$HOME/order"
fi
[[ "$n" != "$CAPTURE_FAIL_AT" ]]
''',
            "yay": '#!/bin/bash\necho yay >> "$HOME/order"\nexit "$YAY_EXIT"\n',
            "pacman": '#!/bin/bash\nexit 0\n',
            "sudo": '#!/bin/bash\necho "sudo $*" >> "$HOME/order"\n',
            "paccache": '#!/bin/bash\necho CACHE_DELETION >> "$HOME/order"\nexit 99\n',
        }
        for name, content in stubs.items():
            path = commands / name
            path.write_text(content)
            path.chmod(0o755)
        env = dict(self.env, PATH=str(commands) + ":" + self.env["PATH"],
                   CAPTURE_FAIL_AT=capture_fail_at, YAY_EXIT=yay_exit)
        return subprocess.run(["bash", str(SCRIPT)], cwd=self.primary, env=env,
                              capture_output=True, text=True)

    def test_capture_failure_prevents_package_mutation(self):
        result = self.full_update(capture_fail_at="1")
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual((self.home / "order").read_text().splitlines(), ["capture-before"])

    def test_failed_package_update_still_captures_current(self):
        result = self.full_update(yay_exit="23")
        self.assertEqual(result.returncode, 23, result.stderr)
        self.assertEqual((self.home / "order").read_text().splitlines(),
                         ["capture-before", "yay", "capture"])

    def test_success_preserves_archives_and_does_not_mark_green(self):
        result = self.full_update()
        self.assertEqual(result.returncode, 0, result.stderr)
        order = (self.home / "order").read_text().splitlines()
        self.assertEqual(order[:2], ["capture-before", "yay"])
        self.assertEqual(order[-1], "capture")
        self.assertNotIn("CACHE_DELETION", order)
        self.assertIn("PACMAN_CACHE_POLICY=PRESERVE_RECOVERY_ARTIFACTS", result.stdout)

    def test_post_capture_failure_cannot_report_update_success(self):
        result = self.full_update(capture_fail_at="2")
        self.assertEqual(result.returncode, 32, result.stderr)
        self.assertIn("RECOVERY_CAPTURE=FAILED", result.stderr)
        self.assertIn("UPDATE_PC=FAIL", result.stdout)


if __name__ == "__main__":
    unittest.main(verbosity=2)
