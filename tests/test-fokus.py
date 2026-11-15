#!/usr/bin/env python3
"""Geometry invariants and process ownership; never connects to the live X server."""
import ctypes as c
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import random
import subprocess
import sys
import tempfile
import time
import unittest
from contextlib import contextmanager
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
def load(name, path):
    loader=importlib.machinery.SourceFileLoader(name,str(path))
    spec=importlib.util.spec_from_loader(name,loader)
    module=importlib.util.module_from_spec(spec); loader.exec_module(module)
    return module
fokus=load('fokus',ROOT/'desired/host/zenbook/bin/fokus')

class Rect(c.Structure):
    _fields_=[('x',c.c_int),('y',c.c_int),('w',c.c_int),('h',c.c_int)]

class Geometry(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp=tempfile.TemporaryDirectory(prefix='fokus-geometry-')
        so=Path(cls.tmp.name)/'geometry.so'
        subprocess.run(['cc','-shared','-fPIC','-O2',str(ROOT/'desired/host/zenbook/fokus/overlay.c'),
                        '-lX11','-lXext','-lXrandr','-o',str(so)],check=True)
        cls.lib=c.CDLL(str(so)); cls.lib.outside.argtypes=[Rect,Rect,c.POINTER(Rect)];cls.lib.outside.restype=c.c_int
    @classmethod
    def tearDownClass(cls): cls.tmp.cleanup()

    def test_partition_samples_no_gap_overlap_or_active_dim(self):
        rng=random.Random(72)
        screen=Rect(20,10,100,80)
        holes=[Rect(20,10,100,80),Rect(-30,-40,300,400),Rect(500,0,1,1)]
        holes += [Rect(rng.randrange(-100,200),rng.randrange(-100,200),rng.randrange(1,200),rng.randrange(1,200)) for _ in range(250)]
        for hole in holes:
            result=(Rect*4)(); count=self.lib.outside(screen,hole,result)
            self.assertLessEqual(count,4)
            for x in range(20,120,3):
                for y in range(10,90,3):
                    covers=sum(r.x<=x<r.x+r.w and r.y<=y<r.y+r.h for r in result[:count])
                    active=hole.x<=x<hole.x+hole.w and hole.y<=y<hole.y+hole.h
                    self.assertEqual(covers,int(not active),(tuple((r.x,r.y,r.w,r.h) for r in result[:count]),x,y))

class Ownership(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix='fokus-state-');self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name)
        self.record=dict(pid=123,start='456',argv=[str(fokus.ASSETS/'overlay'),':71','a'*32,'/fixture/status','/fixture/config'])

    def test_pid_reuse_and_foreign_argv_never_signalled(self):
        for info in [None,('457',self.record['argv']),('456',['some-other-program'])]:
            with patch.object(fokus,'process',return_value=info),patch.object(fokus.os,'kill') as kill:
                self.assertFalse(fokus.stop(self.record));kill.assert_not_called()

    def test_record_cannot_own_a_foreign_program(self):
        self.record['argv'][0]='/usr/bin/sleep'
        with patch.object(fokus,'process',return_value=('456',self.record['argv'])),patch.object(fokus.os,'kill') as kill:
            self.assertFalse(fokus.stop(self.record));kill.assert_not_called()

    def test_status_requires_live_same_pid_and_recent_worker_proof(self):
        p=self.root/'status.json'
        for state in [dict(pid=999,phase='READY',updated=time.monotonic()),
                      dict(pid=123,phase='FAILED',reason='compositor lost',updated=time.monotonic()),
                      dict(pid=123,phase='READY',updated=time.monotonic()-9)]:
            p.write_text(json.dumps(state))
            with patch.object(fokus,'alive',return_value=True):
                with self.assertRaises(fokus.Unavailable): fokus.ready(self.record,p)

    def test_stop_never_force_kills_when_worker_does_not_acknowledge(self):
        with patch.object(fokus,'alive',return_value=True),patch.object(fokus.os,'kill') as kill,patch.object(fokus.time,'sleep'):
            with self.assertRaises(fokus.Unavailable): fokus.stop(self.record)
            kill.assert_called_once_with(123,fokus.signal.SIGTERM)

    def test_missing_provider_or_changed_helper_is_unavailable(self):
        assets=self.root/'.fokus';assets.mkdir()
        helper=assets/'overlay';helper.write_bytes(b'fixture')
        (assets/'build.json').write_text(json.dumps(dict(helper_sha256='wrong')))
        with patch.object(fokus,'ASSETS',assets):
            with self.assertRaisesRegex(fokus.Unavailable,'helper berubah'): fokus.preflight()

    def test_status_off_has_no_runtime_file_mutations(self):
        with patch.object(fokus,'session',return_value='one'),patch.dict(os.environ,DISPLAY=':71',XDG_RUNTIME_DIR=str(self.root)):
            before=list(self.root.iterdir());self.assertEqual(fokus.run([]),0)
            self.assertEqual(list(self.root.iterdir()),before)

    def test_old_session_receipt_does_not_signal_live_worker(self):
        key=fokus.hashlib.sha256(b':71').hexdigest()[:12]
        root=self.root/'arch-blueprint'/f'fokus-{key}';root.mkdir(parents=True,mode=0o700)
        (root/'owner.json').write_text(json.dumps(dict(self.record,session='old')))
        with patch.object(fokus,'session',return_value='new'),patch.object(fokus,'alive',return_value=True),patch.object(fokus.os,'kill') as kill,patch.dict(os.environ,DISPLAY=':71',XDG_RUNTIME_DIR=str(self.root)):
            with self.assertRaisesRegex(fokus.Unavailable,'sesi X11 lama'): fokus.run(['off'])
            kill.assert_not_called()

    def test_runtime_symlink_is_rejected(self):
        (self.root/'arch-blueprint').symlink_to('/tmp')
        with patch.object(fokus,'session',return_value='one'),patch.dict(os.environ,DISPLAY=':71',XDG_RUNTIME_DIR=str(self.root)):
            with self.assertRaisesRegex(fokus.Unavailable,'symlink'): fokus.run(['on'])

class Reconstruction(unittest.TestCase):
    @contextmanager
    def deployment(self):
        with tempfile.TemporaryDirectory(prefix='fokus-reconstruction-') as directory:
            home=Path(directory)
            with patch.object(Path,'home',return_value=home),patch.dict(os.environ,{
                    'XDG_STATE_HOME':str(home/'.local/state'),'XDG_RUNTIME_DIR':str(home/'runtime')}):
                module=load('fokus_deployment',ROOT/'desired/host/zenbook/fokus/reconcile.py')
                module.STATE.mkdir(parents=True)
                with patch.object(module.shutil,'which',return_value='/usr/bin/picom'):
                    yield module

    def test_fresh_apply_and_rollback_preserve_prelinked_cli(self):
        with self.deployment() as m:
            cli=m.TARGETS[0];cli.parent.mkdir(parents=True);cli.symlink_to(m.CLI)
            m.apply();m.verify()
            self.assertTrue(cli.is_symlink())
            backup=json.loads((m.STATE/'latest.json').read_text())['backup']
            m.rollback(backup)
            self.assertTrue(cli.is_symlink())
            self.assertFalse(m.TARGETS[1].exists())
            self.assertFalse(m.TARGETS[2].exists())

    def test_fresh_apply_refuses_unreceipted_generated_helper(self):
        with self.deployment() as m:
            cli=m.TARGETS[0];cli.parent.mkdir(parents=True);cli.symlink_to(m.CLI)
            helper=m.TARGETS[1];helper.parent.mkdir(parents=True);helper.write_bytes(b'unknown helper')
            with self.assertRaisesRegex(RuntimeError,'existing/drift'):m.apply()
            self.assertEqual(helper.read_bytes(),b'unknown helper')
            self.assertTrue(cli.is_symlink())
            self.assertFalse((m.STATE/'latest.json').exists())

if __name__=='__main__': unittest.main()
