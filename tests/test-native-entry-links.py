#!/usr/bin/env python3
"""Managed symlink entry points preserve private assets and exact worker ownership."""
import importlib.machinery
import importlib.util
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT=Path(__file__).resolve().parents[1]
HOST=ROOT/'desired/host/zenbook'
sys.dont_write_bytecode=True

def load(name,path):
    loader=importlib.machinery.SourceFileLoader('entry_contract_'+name.replace('-','_'),str(path))
    spec=importlib.util.spec_from_loader(loader.name,loader)
    module=importlib.util.module_from_spec(spec);loader.exec_module(module)
    return module

class NativeEntryLinks(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.addCleanup(self.tmp.cleanup)
        self.home=Path(self.tmp.name);(self.home/'bin').mkdir()
        context=patch.dict(os.environ,HOME=str(self.home));context.start();self.addCleanup(context.stop)

    def link(self,name):
        path=self.home/'bin'/name
        path.symlink_to(HOST/'bin'/name)
        return path

    def test_native_assets_are_readable_when_the_executable_is_linked(self):
        for name in ('fokus','audio'):
            with self.subTest(name=name):
                entry=self.link(name)
                assets=self.home/'bin'/('.'+name);assets.mkdir()
                (assets/'fixture').write_text('public runtime asset')
                module=load(name,entry)
                self.assertEqual((module.ASSETS/'fixture').read_text(),'public runtime asset')

    def test_only_the_exact_managed_entry_and_source_are_trusted(self):
        for name in ('ai','audio','zenbook-captions','zenbook-camera','kbd','hp','cast','hp-wireless'):
            with self.subTest(name=name):
                entry=self.link(name);module=load(name,entry)
                self.assertTrue(module._canonical_entry(str(entry)))
                self.assertTrue(module._canonical_entry(str(HOST/'bin'/name)))
                unknown=self.home/'unrelated';unknown.symlink_to(HOST/'bin'/name)
                self.assertFalse(module._canonical_entry(str(unknown)))
                unknown.unlink();entry.unlink();entry.symlink_to(self.home/'foreign')
                self.assertFalse(module._canonical_entry(str(entry)))

    def test_existing_workers_survive_entry_relocation_without_accepting_pid_reuse(self):
        for name,getter,role in (('zenbook-captions','identity','_worker'),
                                 ('zenbook-camera','identity','_watch'),('kbd','process','_watch')):
            with self.subTest(name=name):
                entry=self.link(name);module=load(name,entry);token='a'*32
                argv=[sys.executable,str(entry),role]
                argv+=['/public/runtime',token] if role!='_watch' else [token]
                record=dict(pid=123,start='456',argv=argv,token=token,script=str(entry))
                with patch.object(module,getter,return_value=('456',argv)):
                    self.assertTrue(module.alive(record))
                with patch.object(module,getter,return_value=('999',argv)):
                    self.assertFalse(module.alive(record))
                entry.unlink();entry.symlink_to(self.home/'foreign')
                with patch.object(module,getter,return_value=('456',argv)):
                    self.assertFalse(module.alive(record))

    def test_native_asset_owners_allow_only_their_canonical_cli_leaf(self):
        for name in ('fokus','audio'):
            with self.subTest(name=name):
                owner=load(name+'_owner',HOST/name/'reconcile.py')
                entry=self.link(name);owner.safe(entry)
                entry.unlink();entry.symlink_to(self.home/'foreign')
                with self.assertRaises(RuntimeError):owner.safe(entry)
                asset=owner.TARGETS[1];asset.parent.mkdir(exist_ok=True)
                asset.symlink_to(HOST/'bin'/name)
                with self.assertRaises(RuntimeError):owner.safe(asset)

if __name__=='__main__':unittest.main(verbosity=2)
