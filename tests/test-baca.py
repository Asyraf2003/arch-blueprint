#!/usr/bin/env python3
"""Raw CTM lifecycle/recovery without altering any live output or gamma."""
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import random
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('baca',str(ROOT/'desired/host/zenbook/bin/baca'))
spec=importlib.util.spec_from_loader(loader.name,loader);baca=importlib.util.module_from_spec(spec);loader.exec_module(baca)

class Reading(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory(prefix='baca-test-');self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);self.current=baca.IDENTITY[:];self.writes=[]
        self.server='one';self.edid='panel1';self.failure=None
        self.state=self.root/'arch-blueprint/baca/owner.json'
        fixture=self
        class Backend:
            def __init__(self,output):pass
            def read(self):return fixture.current[:]
            def write(self,words):
                fixture.writes.append(words[:])
                mode=fixture.failure;fixture.failure=None
                if mode=='before':raise baca.Unavailable('write failed')
                fixture.current=words[:]
                if mode=='after':raise baca.Unavailable('reply failed')
                if mode=='foreign':fixture.current=[7]*18;raise baca.Unavailable('foreign update')
            def close(self):pass
        for p in [patch.object(baca,'CTM',Backend),patch.object(baca,'session',side_effect=lambda:self.server),
                  patch.object(baca,'panel',side_effect=lambda:(42,self.edid)),patch.dict(os.environ,XDG_RUNTIME_DIR=str(self.root))]:
            p.start();self.addCleanup(p.stop)

    def test_matrix_grays_any_rgb_and_preserves_white_black(self):
        rows=[[baca.GRAY[i*6+j*2]/2**32 for j in range(3)] for i in range(3)]
        self.assertEqual(rows[0],rows[1]);self.assertEqual(rows[1],rows[2]);self.assertEqual(sum(rows[0]),1)
        for _ in range(100):
            rgb=[random.random() for _ in range(3)]
            channels=[sum(a*b for a,b in zip(row,rgb)) for row in rows]
            self.assertEqual(channels[0],channels[1]);self.assertTrue(0<=channels[0]<=1)

    def test_on_idempotent_off_exact_raw_restore(self):
        self.assertEqual(baca.run(['on']),0);self.assertEqual(self.current,baca.GRAY)
        self.assertEqual(baca.run(['on']),0);self.assertEqual(len(self.writes),1)
        self.assertEqual(baca.run(['off']),0);self.assertEqual(self.current,baca.IDENTITY)
        self.assertFalse(self.state.exists());self.assertEqual(len(self.writes),2)
        baca.run(['off']);self.assertEqual(len(self.writes),2)

    def test_failed_write_before_or_after_recovers_exact_snapshot(self):
        for mode in ['before','after']:
            self.failure=mode
            with self.assertRaises(baca.Unavailable):baca.run(['on'])
            self.assertEqual(self.current,baca.IDENTITY);self.assertFalse(self.state.exists())

    def test_foreign_change_during_failed_apply_is_not_overwritten(self):
        self.failure='foreign'
        with self.assertRaisesRegex(baca.Unavailable,'RECOVERY_FAILED'):baca.run(['on'])
        self.assertEqual(self.current,[7]*18);self.assertTrue(self.state.exists())

    def test_foreign_color_owner_refused_on_and_off(self):
        self.current=[7]*18
        with self.assertRaisesRegex(baca.Unavailable,'custom'):baca.run(['on'])
        self.assertEqual(self.writes,[])
        self.current=baca.IDENTITY[:];baca.run(['on']);self.current=[7]*18
        before=len(self.writes)
        with self.assertRaisesRegex(baca.Unavailable,'pemilik lain'):baca.run(['off'])
        self.assertEqual(len(self.writes),before)

    def test_changed_panel_never_receives_original_panel_snapshot(self):
        baca.run(['on']);self.edid='panel2'
        with self.assertRaisesRegex(baca.Unavailable,'panel berubah'):baca.run(['off'])
        self.assertEqual(self.current,baca.GRAY)

    def test_new_x_session_does_not_apply_old_snapshot(self):
        baca.run(['on']);self.server='two';self.current=baca.IDENTITY[:]
        before=len(self.writes);baca.run(['off'])
        self.assertEqual(len(self.writes),before);self.assertFalse(self.state.exists())

    def test_status_does_not_create_state_or_write(self):
        baca.run([]);self.assertFalse(self.state.exists());self.assertEqual(self.writes,[])
        self.current=baca.GRAY[:]
        with self.assertRaisesRegex(baca.Unavailable,'tanpa receipt'):baca.run([])

    def test_external_reset_is_reported_until_explicit_recovery(self):
        baca.run(['on']);self.current=baca.IDENTITY[:]
        with self.assertRaisesRegex(baca.Unavailable,'di luar controller'):baca.run([])
        baca.run(['off']);self.assertFalse(self.state.exists())

    def test_symlink_runtime_refused_before_write(self):
        (self.root/'arch-blueprint').symlink_to('/tmp')
        with self.assertRaisesRegex(baca.Unavailable,'symlink'):baca.run(['on'])
        self.assertEqual(self.writes,[])

    def test_panel_parser_uses_actual_identifier_edid_not_fixed_id(self):
        text='Screen0\neDP-1 connected primary 1920x1200\n\tIdentifier: 0x77\n\tCRTC: 0\n\tEDID:\n'+''.join('\t\t'+('ab'*16)+'\n' for _ in range(8))+'\tCTM: x\nHDMI-1 disconnected\n'
        with patch.object(baca,'command',return_value=text):
            # The fixture patches panel itself; exercise the original parser.
            loader=importlib.machinery.SourceFileLoader('baca_parser',str(ROOT/'desired/host/zenbook/bin/baca'))
            spec=importlib.util.spec_from_loader(loader.name,loader);m=importlib.util.module_from_spec(spec);loader.exec_module(m)
            with patch.object(m,'command',return_value=text):
                ident,edid=m.panel();self.assertEqual(ident,0x77);self.assertEqual(len(edid),64)
            with patch.object(m,'command',return_value='eDP-1 disconnected\n'):
                with self.assertRaises(m.Unavailable):m.panel()
            with patch.object(m,'command',return_value=text.replace('HDMI-1 disconnected','HDMI-1 connected 1920x1200\n\tCRTC: 0')):
                with self.assertRaisesRegex(m.Unavailable,'clone'):m.panel()

if __name__=='__main__':unittest.main()
