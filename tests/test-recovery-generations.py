#!/usr/bin/env python3
"""Recovery contracts plus native pacman downgrade in a disposable root.

Run: python3 tests/test-recovery-generations.py
No sudo, live package mutation, network, secrets or boot writes.
"""
import copy
import importlib.util
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from unittest.mock import patch


REPO = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "generations", REPO / "desired/host/zenbook/recovery/generations.py")
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)


def snapshot(version="1.0-1", commit="a" * 40):
    return {"blueprint": {"commit": commit, "desired_tree": "b" * 40, "dirty": False},
            "packages": {"blueprint-recovery-fixture": version},
            "sources": {"blueprint-recovery-fixture": "foreign-unclassified"},
            "explicit": ["blueprint-recovery-fixture"],
            "boot": {"running_kernel": "fixture", "root_fstype": "ext4", "files": {}}}


class Fixture(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.path = Path(self.tmp.name)
        self.state = g.load(self.path)
        self.proof = self.path / "proof.txt"
        self.proof.write_text("synthetic target behavior verified\n")

    def green(self, state):
        current = state["CURRENT"]
        return g.mark_green(state, current["id"], current["snapshot"], self.proof)


class RecoveryTests(Fixture):
    def test_inaccessible_boot_is_unreadable_and_cannot_be_green(self):
        root = self.path / "target"
        boot = root / "boot"
        boot.mkdir(parents=True)
        (boot / "initramfs-linux.img").write_bytes(b"fixture boot image")
        boot.chmod(0)
        self.addCleanup(boot.chmod, 0o700)
        files = g.boot_files(root)
        self.assertEqual(files["boot/initramfs-linux.img"], "unreadable")
        data = snapshot()
        data["boot"]["files"] = files
        with self.assertRaises(g.Refused):
            self.green(g.capture(self.state, data))

    def test_denied_boot_directory_enumeration_is_explicit_not_absent(self):
        from unittest.mock import patch
        root = self.path / "target"
        with patch.object(Path, "glob", side_effect=PermissionError("fixture denied")):
            files = g.boot_files(root)
        self.assertEqual(files["boot/loader/entries"], "unreadable")
        self.assertEqual(files["etc/mkinitcpio.d"], "unreadable")
        data = snapshot(); data["boot"]["files"] = files
        with self.assertRaises(g.Refused):
            self.green(g.capture(self.state, data))

    def test_boot_evidence_distinguishes_absent_regular_and_symlink(self):
        root = self.path / "target"
        boot = root / "boot"
        boot.mkdir(parents=True)
        image = boot / "initramfs-linux.img"
        image.write_bytes(b"fixture boot image")
        (boot / "vmlinuz-linux").symlink_to(image)
        files = g.boot_files(root)
        self.assertEqual(files["boot/initramfs-linux.img"], g.file_hash(image))
        self.assertEqual(files["boot/vmlinuz-linux"], "symlink")
        self.assertIsNone(files["boot/initramfs-linux-lts.img"])

    def test_failed_and_repeated_updates_keep_the_only_green(self):
        a = self.green(g.capture(self.state, snapshot()))
        b = g.capture(a, snapshot("2.0-1"))
        c = g.capture(b, snapshot("3.0-1"))
        self.assertEqual(c["PREVIOUS-GREEN"], a["CURRENT"])
        self.assertFalse(c["CURRENT"]["green"])
        self.assertEqual(set(c), {"schema", *g.SLOTS})
        self.assertEqual(g.capture(c, snapshot("3.0-1")), c)
        d = g.capture(self.green(c), snapshot("4.0-1"))
        self.assertEqual(d["PREVIOUS-GREEN"]["snapshot"]["packages"],
                         snapshot("3.0-1")["packages"])

    def test_no_green_is_invented_on_first_capture(self):
        state = g.capture(self.state, snapshot())
        self.assertIsNone(state["PREVIOUS-GREEN"])
        self.assertFalse(state["CURRENT"]["green"])

    def test_pre_update_protects_green_even_when_no_post_capture_runs(self):
        a = self.green(g.capture(self.state, snapshot()))
        before = g.capture(a, snapshot(), before_update=True)
        self.assertFalse(before["CURRENT"]["green"])
        self.assertEqual(before["PREVIOUS-GREEN"], a["CURRENT"])
        # A fatal interruption can leave only this durable pre-transaction state.
        g.atomic_json(self.path / "state.json", before)
        durable = g.load(self.path)
        self.assertFalse(durable["CURRENT"]["green"])
        after = g.capture(durable, snapshot("2.0-1"))
        self.assertEqual(after["PREVIOUS-GREEN"], a["CURRENT"])
        self.assertFalse(after["CURRENT"]["green"])

    def test_green_attestation_refuses_stale_dirty_or_unreadable_state(self):
        state = g.capture(self.state, snapshot())
        with self.assertRaises(ValueError):
            g.mark_green(state, state["CURRENT"]["id"], snapshot("2.0-1"), self.proof)
        for change in ("dirty", "unreadable", "filesystem"):
            data = snapshot()
            if change == "dirty":
                data["blueprint"]["dirty"] = True
            elif change == "unreadable":
                data["boot"]["files"]["boot/kernel"] = "unreadable"
            else:
                data["boot"]["root_fstype"] = "btrfs"
            with self.assertRaises(ValueError):
                self.green(g.capture(self.state, data))

    def test_interrupted_write_keeps_green_and_leaves_no_partial_manifest(self):
        a = self.green(g.capture(self.state, snapshot()))
        path = self.path / "state.json"
        g.atomic_json(path, a)
        b = g.capture(a, snapshot("2.0-1"))
        with patch.object(g.os, "replace", side_effect=OSError("fixture interruption")):
            with self.assertRaises(OSError):
                g.atomic_json(path, b)
        self.assertEqual(g.load(self.path), a)
        self.assertFalse(list(self.path.glob(".pending-*")))
        self.assertEqual(path.stat().st_mode & 0o777, 0o600)

    def test_corruption_and_symlink_state_refused_without_overwrite(self):
        state = self.green(g.capture(self.state, snapshot()))
        broken = copy.deepcopy(state)
        broken["CURRENT"]["snapshot"]["packages"]["other"] = "1"
        with self.assertRaises(ValueError):
            g.validate(broken)
        path = self.path / "state.json"
        path.symlink_to(self.proof)
        with self.assertRaises(ValueError):
            g.atomic_json(path, state)
        with self.assertRaises(ValueError):
            g.load(self.path)
        self.assertEqual(self.proof.read_text(), "synthetic target behavior verified\n")

    def test_lock_serializes_processes(self):
        repo = self.path / "repo"
        directory = self.path / "state"
        repo.mkdir()
        with g.locked(directory, repo):
            code = "import fcntl,sys; f=open(sys.argv[1], 'w'); fcntl.flock(f, fcntl.LOCK_EX|fcntl.LOCK_NB)"
            result = subprocess.run(["python3", "-c", code, str(directory / "lock")],
                                    capture_output=True)
            self.assertNotEqual(result.returncode, 0)
        self.assertEqual(directory.stat().st_mode & 0o777, 0o700)


@unittest.skipUnless(all(shutil.which(tool) for tool in ("pacman", "fakeroot", "git")),
                     "native pacman/fakeroot/git required")
class NativeRestoreTests(Fixture):
    def command(self, *argv):
        return subprocess.run(argv, check=True, capture_output=True, text=True).stdout

    def archive(self, version):
        path = self.path / "cache" / f"blueprint-recovery-fixture-{version}-any.pkg.tar.gz"
        path.parent.mkdir(exist_ok=True)
        info = (f"pkgname = blueprint-recovery-fixture\npkgver = {version}\n"
                "pkgdesc = disposable recovery test\narch = any\nsize = 10\n")
        with tarfile.open(path, "w:gz") as archive:
            for name, content in ((".PKGINFO", info), ("usr/share/blueprint-fixture", version)):
                entry = tarfile.TarInfo(name)
                data = content.encode()
                entry.size, entry.mode = len(data), 0o644
                archive.addfile(entry, io.BytesIO(data))
        return path

    def fixture(self):
        repo = self.path / "repo"
        repo.mkdir()
        self.command("git", "init", "-q", "-b", "main", str(repo))
        self.command("git", "-C", str(repo), "config", "user.name", "Recovery fixture")
        self.command("git", "-C", str(repo), "config", "user.email", "fixture@example.invalid")
        managed = repo / "desired/managed.conf"
        managed.parent.mkdir()
        managed.write_text("previous GREEN configuration\n")
        self.command("git", "-C", str(repo), "add", "desired")
        self.command("git", "-C", str(repo), "commit", "-qm", "fixture previous")
        commit = self.command("git", "-C", str(repo), "rev-parse", "HEAD").strip()
        managed.write_text("new unverified configuration\n")
        self.command("git", "-C", str(repo), "commit", "-am", "fixture current", "-q")
        return repo, commit

    def native_install(self, archives):
        root, db = self.path / "root", self.path / "db"
        for directory in (root, db, self.path / "hooks", self.path / "gpg"):
            directory.mkdir(exist_ok=True)
        config = self.path / "pacman.conf"
        # Unsigned synthetic packages only. Production keeps normal signature policy.
        config.write_text("[options]\nArchitecture = auto\nSigLevel = Never\n")
        self.command("fakeroot", "--", "pacman", "--config", str(config),
                     "--root", str(root), "--dbpath", str(db),
                     "--cachedir", str(self.path / "cache"), "--logfile", str(self.path / "pacman.log"),
                     "--hookdir", str(self.path / "hooks"), "--gpgdir", str(self.path / "gpg"),
                     "-U", "--noconfirm", "--noscriptlet", *map(str, archives))

    def test_offline_native_downgrade_and_git_configuration_restore(self):
        repo, commit = self.fixture()
        old, new = self.archive("1.0-1"), self.archive("2.0-1")
        self.native_install([old])
        a = self.green(g.capture(self.state, snapshot(commit=commit)))
        self.native_install([new])
        b = g.capture(a, snapshot("2.0-1", "c" * 40))
        result = g.plan(b["PREVIOUS-GREEN"], snapshot("2.0-1")["packages"],
                        [old.parent], repo)
        self.assertTrue(result["package_archives_complete"])
        self.assertTrue(result["blueprint_available"])
        self.assertEqual(result["archives"][0]["sha256"], g.file_hash(old))
        # Execute the plan's exact archive through native libalpm, in the fixture only.
        self.native_install([entry["path"] for entry in result["archives"]])
        self.assertEqual((self.path / "root/usr/share/blueprint-fixture").read_text(), "1.0-1")
        installed = self.command("pacman", "--dbpath", str(self.path / "db"), "-Q").strip()
        self.assertEqual(installed, "blueprint-recovery-fixture 1.0-1")
        restored = self.path / "restored-blueprint"
        self.command("git", "-C", str(repo), "worktree", "add", "--detach", str(restored),
                     result["blueprint_commit"])
        self.assertEqual((restored / "desired/managed.conf").read_text(), "previous GREEN configuration\n")
        # The newer worktree is retained and no removal transaction exists.
        self.assertEqual((repo / "desired/managed.conf").read_text(), "new unverified configuration\n")

    def test_missing_or_corrupt_archives_cannot_claim_offline_recovery(self):
        repo, commit = self.fixture()
        cache = self.path / "cache"
        cache.mkdir()
        (cache / "broken.pkg.tar.gz").write_bytes(b"corrupt fixture")
        state = g.capture(self.state, snapshot(commit=commit))
        result = g.plan(state["CURRENT"], {}, [cache], repo, fresh=True)
        self.assertFalse(result["package_archives_complete"])
        self.assertEqual(result["missing"], snapshot()["packages"])
        self.assertEqual(result["invalid_archives"], 1)

    def test_fresh_plan_requires_even_current_packages_and_reports_extras(self):
        repo, commit = self.fixture()
        old = self.archive("1.0-1")
        installed = dict(snapshot()["packages"], unrelated="9-1")
        state = g.capture(self.state, snapshot(commit=commit))
        result = g.plan(state["CURRENT"], installed, [old.parent], repo, fresh=True)
        self.assertEqual(len(result["archives"]), 1)
        self.assertEqual(result["extra_packages_report_only"], ["unrelated"])
        self.assertTrue(old.exists())


if __name__ == "__main__":
    unittest.main(verbosity=2)
