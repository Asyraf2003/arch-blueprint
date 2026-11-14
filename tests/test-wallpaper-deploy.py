#!/usr/bin/env python3
"""Exercise wallpaper materialization/receipts only inside a private fixture."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT=Path(__file__).resolve().parents[1]
HOST=ROOT/'desired/host/zenbook'


class WallpaperDeployment(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);host=self.root/'desired/host/zenbook'
        for name in ('bin/wp','bin/helpme','openbox/autostart','wallpaper/mountain.jpg','wallpaper/black.ppm','wallpaper/nakal.png'):
            target=host/name;target.parent.mkdir(parents=True,exist_ok=True);shutil.copy2(HOST/name,target)
        self.script=host/'wallpaper/reconcile.sh'
        # Redirect the copied fixture's references, without redefining HOME or
        # executing a setter against the operator's desktop/session.
        self.script.write_text((HOST/'wallpaper/reconcile.sh').read_text().replace('$HOME','$WALLPAPER_FIXTURE_HOME'))
        self.target=self.root/'target'
        self.env={**os.environ,'WALLPAPER_FIXTURE_HOME':str(self.target),'XDG_STATE_HOME':str(self.root/'state')}

    def invoke(self,*args):
        return subprocess.run(['bash',str(self.script),*args],env=self.env,capture_output=True,text=True,timeout=10)

    def apply(self):
        result=self.invoke('apply');self.assertEqual(result.returncode,0,result.stderr)
        return Path(next(line.split('=',1)[1] for line in result.stdout.splitlines() if line.startswith('BACKUP=')))

    def test_fresh_install_supplies_all_three_existing_wallpaper_modes(self):
        self.apply()
        for name in ('mountain.jpg','black.ppm','nakal.png'):
            target=self.target/'bin/.wp'/name
            self.assertEqual(target.read_bytes(),(HOST/'wallpaper'/name).read_bytes())
            self.assertEqual(target.stat().st_mode&0o777,0o644)
        self.assertEqual(self.invoke('verify').returncode,0)

    def test_fresh_rollback_removes_only_owned_materialized_assets(self):
        snapshot=self.apply();result=self.invoke('rollback',str(snapshot))
        self.assertEqual(result.returncode,0,result.stderr)
        for name in ('mountain.jpg','black.ppm','nakal.png'):self.assertFalse((self.target/'bin/.wp'/name).exists())

    def test_managed_cli_links_verify_and_rollback_never_change_canonical_source(self):
        snapshot=self.apply()
        sources=[]
        for name in ('bin/wp','bin/helpme','openbox/autostart'):
            source=self.root/'desired/host/zenbook'/name
            target=self.target/name if name.startswith('bin/') else self.target/'.config/openbox/autostart'
            sources.append((source,source.read_bytes()))
            target.unlink();target.symlink_to(source)
        result=self.invoke('verify');self.assertEqual(result.returncode,0,result.stderr)
        result=self.invoke('rollback',str(snapshot));self.assertEqual(result.returncode,0,result.stderr)
        for source,content in sources:self.assertEqual(source.read_bytes(),content)

    def test_legacy_five_asset_receipt_preserves_independent_extra_artwork(self):
        snapshot=self.apply()
        for name in ('before.tsv','after.tsv'):
            p=snapshot/name;p.write_text(''.join(line for line in p.read_text().splitlines(keepends=True) if not line.startswith('5\t')))
        artwork=self.target/'bin/.wp/nakal.png';before=artwork.read_bytes()
        result=self.invoke('rollback',str(snapshot));self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(artwork.read_bytes(),before)

    def test_artwork_drift_refuses_rollback_before_restoring_other_files(self):
        snapshot=self.apply();wallpaper=self.target/'bin/wp';before=wallpaper.read_bytes()
        (self.target/'bin/.wp/nakal.png').write_bytes(b'operator-changed-artwork')
        result=self.invoke('rollback',str(snapshot));self.assertNotEqual(result.returncode,0)
        self.assertEqual(wallpaper.read_bytes(),before)


if __name__=='__main__':unittest.main()
