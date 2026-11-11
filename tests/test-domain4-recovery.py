#!/usr/bin/env python3
"""Isolated, credential-free recovery safety regressions (no cloud or live vault)."""
import configparser
import hashlib
import importlib.util
import io
import json
from pathlib import Path
import sqlite3
import tarfile
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "scripts/domain4-recovery.py"
spec = importlib.util.spec_from_file_location("domain4_recovery", SCRIPT)
recovery = importlib.util.module_from_spec(spec)
spec.loader.exec_module(recovery)


class Domain4RecoveryTests(unittest.TestCase):
    def test_remote_root_is_independent_and_original_config_unchanged(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            src, dst = base / "original.conf", base / "temporary.conf"
            src.write_text(
                "[MYPC]\ntype = drive\nroot_folder_id = " +
                recovery.ROOT_ID + "\ntoken = {\"access_token\":\"synthetic\"}\n")
            src.chmod(0o600)
            original = src.read_bytes()
            recovery.google_temp_config(src, dst)
            parsed = configparser.ConfigParser(interpolation=None)
            parsed.read(dst)
            self.assertEqual(parsed.get("RECOVERY", "root_folder_id"), "")
            self.assertEqual(parsed.get("RECOVERY", "type"), "drive")
            self.assertTrue(parsed.get("RECOVERY", "token"))
            self.assertEqual(src.read_bytes(), original)
            self.assertEqual(dst.stat().st_mode & 0o777, 0o600)

    def test_manifest_detects_tampered_ciphertext(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            files = {}
            for name in set(recovery.CLOUD_NAMES) - {"manifest.json"}:
                path = folder / name
                path.write_bytes(b"synthetic:" + name.encode())
                files[name] = {
                    "size": path.stat().st_size,
                    "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                }
            (folder / "manifest.json").write_text(
                json.dumps({"schema": 1, "files": files}))
            recovery.manifest_verify(folder)
            (folder / "recovery-bootstrap.json.age").write_bytes(b"tampered")
            with self.assertRaises(recovery.Refused):
                recovery.manifest_verify(folder)

    def test_archive_extract_checks_sqlite_and_files(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            origin = base / "fixture.sqlite3"
            with sqlite3.connect(origin) as db:
                db.execute("CREATE TABLE users (id INTEGER)")
                db.execute("CREATE TABLE ciphers (id INTEGER)")
                db.execute("INSERT INTO users VALUES (1)")
                db.execute("INSERT INTO ciphers VALUES (1)")
            archive = base / "sample.tar.gz"
            with tarfile.open(archive, "w:gz") as file:
                file.add(origin, arcname="data/db.sqlite3")
                for name in ("data/attachments/test.txt", "data/sends/send.txt", "data/rsa_key.pem"):
                    blob = b"fixture"
                    info = tarfile.TarInfo(name)
                    info.size = len(blob)
                    file.addfile(info, io.BytesIO(blob))
            result = recovery.safe_archive_extract(archive, base / "stage")
            self.assertTrue((result / "db.sqlite3").is_file())
            self.assertTrue((result / "attachments/test.txt").is_file())

    def test_archive_refuses_traversal_and_symlink(self):
        with tempfile.TemporaryDirectory() as directory:
            base = Path(directory)
            for name, kind in (("data/../outside", "file"), ("data/link", "symlink")):
                archive = base / (kind + ".tar.gz")
                with tarfile.open(archive, "w:gz") as file:
                    info = tarfile.TarInfo(name)
                    if kind == "symlink":
                        info.type = tarfile.SYMTYPE
                        info.linkname = "../../outside"
                    else:
                        info.size = 1
                    file.addfile(info, io.BytesIO(b"x") if kind == "file" else None)
                with self.assertRaises(recovery.Refused):
                    recovery.safe_archive_extract(archive, base / (kind + "-stage"))
                self.assertFalse((base / "outside").exists())


if __name__ == "__main__":
    unittest.main(verbosity=2)
