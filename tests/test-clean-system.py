#!/usr/bin/env python3
"""Deletion and confirmation proof uses only disposable caches and package stubs."""
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import subprocess
import tempfile
import time
import unittest

SOURCE=Path(__file__).resolve().parents[1]/'desired/host/zenbook/bin/clean'
STUB='''#!/usr/bin/env python3
import json,os,pathlib,subprocess,sys
name=pathlib.Path(sys.argv[0]).name;args=sys.argv[1:]
with open(os.environ['CLEAN_LOG'],'a') as f:f.write(json.dumps([name,args])+'\\n')
if name=='sudo':
    assert args[0]=='-n';raise SystemExit(subprocess.run(args[1:]).returncode)
assert args in (['-d','-k0','--nocolor'],['-r','-k0','--nocolor'])
if '-r' in args:
    if os.environ.get('PACKAGE_FAIL')=='1':raise SystemExit(1)
    pathlib.Path(os.environ['FAKE_PACKAGE']).unlink(missing_ok=True)
print('finished dry run: 1 candidate, 10 B' if '-d' in args else 'cache removed')
'''


class Cleanup(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.root=Path(self.tmp.name)
        for path in ['.cache/thumbnails','.cache/mesa_shader_cache','Documents','Downloads','.config/browser','run','tools']:
            (self.root/path).mkdir(parents=True,exist_ok=True)
        for path in ['.cache/thumbnails/cache','.cache/mesa_shader_cache/cache','Documents/keep','Downloads/keep','.config/browser/keep','package-cache']:
            (self.root/path).write_text('disposable fixture')
        for name in ['paccache','sudo']:
            p=self.root/'tools'/name;p.write_text(STUB);p.chmod(0o755)
        src=SOURCE.read_text().replace("'/usr/bin/paccache'",repr(str(self.root/'tools/paccache'))).replace("'/usr/bin/sudo'",repr(str(self.root/'tools/sudo'))).replace("Path('/var/lib/pacman/db.lck')",'Path('+repr(str(self.root/'db.lck'))+')')
        self.script=self.root/'clean';self.script.write_text(src)
        self.env=dict(os.environ,HOME=str(self.root),XDG_CACHE_HOME=str(self.root/'.cache'),XDG_RUNTIME_DIR=str(self.root/'run'),CLEAN_LOG=str(self.root/'calls'),FAKE_PACKAGE=str(self.root/'package-cache'))

    def tearDown(self):self.tmp.cleanup()

    def calls(self):
        p=self.root/'calls';return [json.loads(x) for x in p.read_text().splitlines()] if p.exists() else []

    def unchanged(self):
        for path in ['.cache/thumbnails/cache','.cache/mesa_shader_cache/cache','Documents/keep','Downloads/keep','.config/browser/keep','package-cache']:
            self.assertTrue((self.root/path).exists(),path)
        self.assertFalse(any('-r' in args for _,args in self.calls()))

    def interactive(self, answer='y', before_confirm=None):
        master,slave=pty.openpty()
        p=subprocess.Popen(['python3',str(self.script),'system'],env=self.env,stdin=slave,stdout=slave,stderr=slave)
        os.close(slave);output=b''
        try:
            end=time.monotonic()+8
            while b'[y/N]' not in output and time.monotonic()<end:
                if select.select([master],[],[],.1)[0]:output+=os.read(master,65536)
                if p.poll() is not None:break
            self.assertIn(b'[y/N]',output,output.decode())
            if before_confirm:before_confirm()
            os.write(master,answer.encode()+b'\n')
            while p.poll() is None and time.monotonic()<end:
                if select.select([master],[],[],.1)[0]:
                    try:output+=os.read(master,65536)
                    except OSError:break
            p.wait(timeout=3)
            return p.returncode,output.decode()
        finally:
            if p.poll() is None:p.kill();p.wait()
            os.close(master)

    def test_noargs_is_preview_only(self):
        r=subprocess.run(['python3',str(self.script)],env=self.env,capture_output=True,text=True)
        self.assertEqual(r.returncode,0,r.stderr);self.unchanged()

    def test_noninteractive_cannot_delete(self):
        r=subprocess.run(['python3',str(self.script),'system'],env=self.env,input='y\n',capture_output=True,text=True)
        self.assertNotEqual(r.returncode,0);self.unchanged()

    def test_cancel_preserves_all_data(self):
        rc,out=self.interactive('n');self.assertEqual(rc,0,out);self.unchanged()

    def test_confirm_deletes_only_approved_cache(self):
        outside=self.root/'Documents/keep'
        (self.root/'.cache/thumbnails/link').symlink_to(outside)
        rc,out=self.interactive();self.assertEqual(rc,0,out)
        self.assertFalse((self.root/'.cache/thumbnails').exists())
        self.assertFalse((self.root/'.cache/mesa_shader_cache').exists())
        for path in ['Documents/keep','Downloads/keep','.config/browser/keep']:
            self.assertTrue((self.root/path).exists())
        self.assertFalse((self.root/'package-cache').exists())

    def test_symlink_target_refused(self):
        path=self.root/'.cache/thumbnails';path.rename(self.root/'saved-thumbnails');path.symlink_to(self.root/'Documents',target_is_directory=True)
        r=subprocess.run(['python3',str(self.script)],env=self.env,capture_output=True,text=True)
        self.assertNotEqual(r.returncode,0);self.assertTrue((self.root/'Documents/keep').exists());self.assertEqual(self.calls(),[])

    def test_replaced_target_after_preview_refused(self):
        def replace():
            p=self.root/'.cache/thumbnails';p.rename(self.root/'saved-thumbnails');p.mkdir();(p/'keep-new').touch()
        rc,out=self.interactive(before_confirm=replace)
        self.assertNotEqual(rc,0);self.assertTrue((self.root/'.cache/thumbnails/keep-new').exists())
        self.assertFalse(any('-r' in args for _,args in self.calls()))

    def test_package_failure_does_not_delete_user_cache(self):
        self.env['PACKAGE_FAIL']='1';rc,out=self.interactive()
        self.assertNotEqual(rc,0);self.assertTrue((self.root/'.cache/thumbnails/cache').exists())

    def test_active_pacman_refused(self):
        (self.root/'db.lck').touch();rc,out=self.interactive()
        self.assertNotEqual(rc,0);self.unchanged()

    def test_concurrent_maintenance_refused(self):
        p=self.root/'run'/f'personal-arch-v2-update-pc-{os.getuid()}.lock'
        with p.open('w') as f:
            fcntl.flock(f,fcntl.LOCK_EX|fcntl.LOCK_NB)
            rc,out=self.interactive()
        self.assertNotEqual(rc,0);self.unchanged()


if __name__=='__main__':unittest.main(verbosity=2)
