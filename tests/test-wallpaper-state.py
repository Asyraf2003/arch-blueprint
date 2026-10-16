#!/usr/bin/env python3
"""Private fake-X/feh fixture; never changes the actual X11 wallpaper."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
WP = ROOT / 'desired/host/zenbook/bin/wp'
HEALTH = ROOT / 'desired/host/zenbook/bin/pc-health'
STUB = '''#!/usr/bin/env python3
import json,os,pathlib,sys,time
name=pathlib.Path(sys.argv[0]).name
with open(os.environ['WP_QUERY_LOG'],'a') as out:out.write(json.dumps([name,sys.argv[1:]])+'\\n')
p=pathlib.Path(os.environ['WP_PIXMAP'])
if name=='feh':
 if os.environ.get('FAIL_FEH')=='1':raise SystemExit(1)
 p.write_text(hex(int(p.read_text(),16)+1))
else:
 assert sys.argv[1:]==['-root','_XROOTPMAP_ID','ESETROOT_PMAP_ID']
 if os.environ.get('SLOW_QUERY')=='1':time.sleep(.25)
 print('_XROOTPMAP_ID(PIXMAP): pixmap id # '+p.read_text())
 print('ESETROOT_PMAP_ID(PIXMAP): pixmap id # '+('0x999' if os.environ.get('XPROP_MISMATCH')=='1' else p.read_text()))
'''


class WallpaperState(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory(prefix='wallpaper-state-test.')
        self.addCleanup(self.tmp.cleanup)
        self.home = Path(self.tmp.name)
        self.runtime = self.home / 'run'; self.runtime.mkdir(mode=0o700)
        self.receipt = self.runtime / 'arch-blueprint/wp/last.tsv'
        self.bin = self.home / 'bin'; self.bin.mkdir()
        media = self.bin / '.wp'; media.mkdir()
        for name in ['mountain.jpg', 'black.ppm']:
            (media / name).write_bytes(b'private dummy; renderer is a stub')
        for name in ['feh', 'xprop']:
            path = self.bin / name; path.write_text(STUB); path.chmod(0o755)
        self.pixmap = self.home / 'pixmap'; self.pixmap.write_text('0x100')
        self.log = self.home / 'queries'
        # Exclusively reserve a fake display lock; all pixmap calls are stubbed.
        for number in range(100000 + os.getpid(), 100100 + os.getpid()):
            self.lock = Path('/tmp') / ('.X' + str(number) + '-lock')
            try:
                with self.lock.open('x') as output: output.write(str(os.getpid()) + '\n')
                break
            except FileExistsError:
                continue
        else:
            self.fail('could not reserve private display lock')
        self.addCleanup(lambda: self.lock.unlink(missing_ok=True))
        self.env = dict(os.environ, HOME=str(self.home), XDG_RUNTIME_DIR=str(self.runtime),
                        DISPLAY=':' + str(number), PATH=str(self.bin) + ':/usr/bin:/bin',
                        WP_QUERY_LOG=str(self.log), WP_PIXMAP=str(self.pixmap))

    def wp(self, *args, **changes):
        return subprocess.run(['bash', str(WP), *args], env=dict(self.env, **changes),
                              capture_output=True, text=True, timeout=5)

    def query(self, **changes):
        # Run only the real read-only wallpaper reader, no other feature/provider.
        functions = HEALTH.read_text().split('case "${1:-}" in', 1)[0]
        return subprocess.run(['bash', '-c', functions + '\nfeature_wallpaper\n((feature_gaps==0))'],
                              env=dict(self.env, **changes), capture_output=True, text=True, timeout=5)

    def calls(self):
        return [json.loads(x) for x in self.log.read_text().splitlines()] if self.log.exists() else []

    def test_on_off_and_original_full_image_black_semantics(self):
        for mode, flag, media in [('on', '--bg-max', 'mountain.jpg'), ('off', '--bg-fill', 'black.ppm')]:
            result = self.wp(mode)
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn('WALLPAPER=' + mode.upper(), result.stdout)
            self.assertIn(['feh', ['--no-fehbg', '--image-bg', 'black', flag,
                                  str(self.bin / '.wp' / media)]], self.calls())
            self.assertEqual(self.receipt.stat().st_mode & 0o777, 0o600)
            result = self.query()
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn('Wallpaper saat ini : ' + mode.upper(), result.stdout)

    def test_no_public_status_command_and_help_never_sets_wallpaper(self):
        self.assertEqual(self.wp().returncode, 0)
        self.assertEqual(self.wp('status').returncode, 2)
        self.assertEqual(self.calls(), [])
        self.assertFalse(self.receipt.exists())

    def test_health_missing_state_never_calls_renderer_or_claims_mode(self):
        result = self.query()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('UNAVAILABLE', result.stdout)
        self.assertEqual(self.calls(), [])
        self.assertFalse(self.receipt.parent.exists())

    def test_health_is_query_only_and_foreign_pixmap_is_rejected(self):
        self.assertEqual(self.wp('on').returncode, 0)
        before = self.receipt.read_bytes(); self.log.write_text('')
        self.pixmap.write_text('0x444')
        result = self.query()
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('pixmap berubah', result.stdout)
        self.assertTrue(all(name == 'xprop' for name, _ in self.calls()))
        self.assertEqual(self.receipt.read_bytes(), before)

    def test_old_session_and_malformed_state_never_become_success(self):
        self.assertEqual(self.wp('on').returncode, 0)
        before = self.receipt.read_text()
        variants = [before.replace('\tON\t', '\tMAYBE\t'),
                    '\t'.join(before.split('\t')[:3] + ['old-boot:1:1', '0x101\n']),
                    'garbage\n']
        for value in variants:
            self.receipt.write_text(value)
            self.assertNotEqual(self.query().returncode, 0)

    def test_failed_render_keeps_previous_receipt_and_mode(self):
        self.assertEqual(self.wp('on').returncode, 0)
        before = self.receipt.read_bytes()
        result = self.wp('off', FAIL_FEH='1')
        self.assertNotEqual(result.returncode, 0)
        self.assertEqual(self.receipt.read_bytes(), before)
        self.assertIn('Wallpaper saat ini : ON', self.query().stdout)

    def test_symlink_state_refused_and_target_untouched(self):
        self.receipt.parent.mkdir(parents=True)
        target = self.home / 'protected'; target.write_bytes(b'preserve')
        self.receipt.symlink_to(target)
        self.assertNotEqual(self.wp('on').returncode, 0)
        self.assertNotEqual(self.query().returncode, 0)
        self.assertEqual(target.read_bytes(), b'preserve')
        self.assertEqual(self.calls(), [])

    def test_mismatched_native_properties_are_not_recorded_as_success(self):
        result = self.wp('on', XPROP_MISMATCH='1')
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(self.receipt.exists())

    def test_concurrent_setters_cannot_label_another_commands_pixmap(self):
        first = subprocess.Popen(['bash', str(WP), 'on'], env=dict(self.env, SLOW_QUERY='1'),
                                 stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        def cleanup():
            if first.poll() is None: first.terminate()
            first.communicate(timeout=3)
        self.addCleanup(cleanup)
        deadline = time.monotonic() + 3
        while time.monotonic() < deadline:
            if self.log.exists() and '"xprop"' in self.log.read_text(): break
            time.sleep(.01)
        else: self.fail('first setter never reached query barrier')
        second = self.wp('off')
        out, err = first.communicate(timeout=3)
        self.assertEqual(first.returncode, 0, err)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertIn('Wallpaper saat ini : OFF', self.query().stdout)


if __name__ == '__main__':
    unittest.main()
