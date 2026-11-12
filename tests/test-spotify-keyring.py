#!/usr/bin/env python3
"""Focused regression tests for Spotify face-first launcher and scoped cleanup."""
import importlib.util
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/finish-spotify-keyring.py"
spec = importlib.util.spec_from_file_location("spotify_keyring", SCRIPT)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


class SpotifyGate(unittest.TestCase):
    def test_launcher_only_adds_spotify_and_preserves_pam(self):
        base = (ROOT / "desired/host/zenbook/bin/secure-launch").read_text()
        self.assertIn(module.SPOTIFY_CASE, base)
        self.assertEqual(module.patch_launcher(base), base)
        before = base.replace(module.SPOTIFY_CASE, "")
        self.assertEqual(module.patch_launcher(before), base)
        self.assertIn('pamtester system-auth "$USER" authenticate', base)
        self.assertIn('pamtester browser-auth "$USER" authenticate', base)
        self.assertEqual(base.count("--password-store=basic"), 3)
        self.assertNotIn("gnome-libsecret", base)

    def test_only_spotify_super_s_changes(self):
        rc = (ROOT / "desired/host/zenbook/openbox/rc.xml").read_text()
        self.assertEqual(module.spotify_shortcut(rc), rc)
        before = rc.replace(
            "<command>~/.local/bin/secure-launch spotify</command>",
            "<command>spotify-launcher</command>", 1)
        self.assertEqual(module.spotify_shortcut(before), rc)
        self.assertEqual(rc.count("secure-launch spotify"), 1)

    def test_spotify_config_preserves_other_flags(self):
        sample = '[spotify]\nextra_arguments = ["--audio-api=pulseaudio"]\n[launcher]\nlog_level = "info"\n'
        after = module.spotify_config(sample)
        self.assertIn("--audio-api=pulseaudio", after)
        self.assertIn("--password-store=basic", after)
        self.assertEqual(module.spotify_config(after), after)
        self.assertIn('[launcher]\nlog_level = "info"', after)

    def test_spotify_config_missing_section(self):
        original = '[launcher]\nlog_level = "debug"\n'
        modified = module.spotify_config(original)
        self.assertIn('[spotify]\nextra_arguments = ["--password-store=basic"]', modified)
        self.assertEqual(module.spotify_config(modified), modified)

    def test_multiline_config_is_preserved_not_rewritten(self):
        original = '[spotify]\nextra_arguments = [\n  "--audio-api=pulseaudio",\n]\n'
        with self.assertRaisesRegex(RuntimeError, 'complex Spotify'):
            module.spotify_config(original)

    def test_cleanup_only_accepts_exact_retirement_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            state = Path(tmp)
            work = state / 'keyring-retire.lsUs3f'
            work.mkdir(mode=0o700)
            (work / "secure-launch.before").write_text("original")
            (work / "removed-package-versions").write_text(
                "\n".join(p + " 1.0" for p in sorted(module.KNOWN_REMOVED)) + "\n")
            self.assertEqual(module.verified_backups(state), [work])
            other = state / 'secure-ui.keep'
            other.mkdir()
            self.assertEqual(module.verified_backups(state), [work])
            (work / 'surprise').write_text("not ours")
            with self.assertRaisesRegex(RuntimeError, 'unknown data'):
                module.verified_backups(state)

    def test_bash_launcher_syntax(self):
        source = ROOT / "desired/host/zenbook/bin/secure-launch"
        subprocess.run(["bash", "-n", str(source)], check=True)


if __name__ == "__main__":
    unittest.main(verbosity=2)
