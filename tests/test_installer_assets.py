"""Fresh isolated HOME deployment; no actual display or feature activation."""
import os
from pathlib import Path
import tempfile
import unittest

from test_installer_contract import ROOT, post, shell


class Wallpaper(unittest.TestCase):
    def test_canonical_cli_from_file_phase_accepts_media_then_reuses_without_a_renderer(self):
        with tempfile.TemporaryDirectory() as temporary:
            home = Path(temporary)
            (home / 'bin').mkdir()
            cli = home / 'bin/wp'
            cli.write_bytes((ROOT / 'desired/host/zenbook/bin/wp').read_bytes())
            cli.chmod(0o755)
            result = shell(post('STATE=$HOME/state; mkdir "$STATE"\nasset_wallpaper'),
                           env={'HOME': temporary, 'XDG_STATE_HOME': str(home / '.local/state')})
            self.assertEqual(result.returncode, 0, result.stderr)
            media = home / 'bin/.wp/mountain.jpg'
            before = media.stat().st_ino
            result = shell(post('STATE=$HOME/state\nasset_wallpaper'),
                           env={'HOME': temporary, 'XDG_STATE_HOME': str(home / '.local/state')})
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertEqual(media.stat().st_ino, before)
            self.assertIn('WALLPAPER_VISUAL=REQUIRES_OPERATOR', result.stdout)


if __name__ == '__main__':
    unittest.main()
