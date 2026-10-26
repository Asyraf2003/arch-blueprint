#!/usr/bin/env python3
"""Offline evidence-collector tests; no native network or deployment writes."""
import copy
import hashlib
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
from types import SimpleNamespace as Obj
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('native_proof',ROOT/'pilot/wifi-smart-proof.py')
p=importlib.util.module_from_spec(spec);spec.loader.exec_module(p)


def frame(at,uuid,path,phase=None):
    journal=dict(phase=phase,started=11,old_uuid='old',old_active_path='/old/1',target_uuid='new',target_active_path='/new/2',recovery_active_path='/old/3') if phase else {}
    return dict(at=at,current=dict(uuid=uuid,active_path=path),connectivity='full',handover=journal)


class Proof(unittest.TestCase):
    def test_native_switch_requires_in_window_owned_activations(self):
        frames=[frame(10,'old','/old/1'),frame(12,'new','/new/2','VERIFIED')]
        result=p.transitions(frames)
        self.assertEqual(len(result),1)
        self.assertEqual(result[0]['internet_after'],'full')
        self.assertEqual(p.transitions([frames[0],frame(12,'new','/manual','VERIFIED')]),[])

    def test_old_or_incomplete_journal_never_becomes_new_physical_proof(self):
        frames=[frame(15,'old','/old/1'),frame(16,'new','/new/2','VERIFIED')]
        self.assertEqual(p.transitions(frames),[])
        frames=[frame(10,'old','/old/1'),frame(12,'new','/new/2','VERIFIED')]
        frames[1]['handover'].pop('target_active_path')
        self.assertEqual(p.transitions(frames),[])

    def test_restoration_requires_observed_target_not_only_success_marker(self):
        frames=[frame(10,'old','/old/1'),frame(12,'new','/new/2'),frame(14,'old','/old/3','RESTORED')]
        self.assertEqual(p.transitions(frames)[0]['phase'],'RESTORED')
        self.assertEqual(p.transitions([frames[0],frames[-1]]),[])

    def test_repeated_success_marker_is_counted_once(self):
        frames=[frame(10,'old','/old/1'),frame(12,'new','/new/2','VERIFIED'),frame(15,'new','/new/2','VERIFIED')]
        self.assertEqual(len(p.transitions(frames)),1)

    def test_inventory_reports_source_and_receipt_drift_without_writing_payloads(self):
        with tempfile.TemporaryDirectory(prefix='wifi-proof-fixture-') as name:
            root=Path(name);asset=root/'helper';asset.write_bytes(b'previous');asset.chmod(0o755)
            (root/'latest.json').write_text(json.dumps(dict(after={str(asset):hashlib.sha256(b'previous').hexdigest()})))
            reconciler=Obj(STATE=root,payloads=lambda:[(asset,b'candidate',0o755)],safe=lambda path:None)
            rows=p.deployment(reconciler)
            self.assertFalse(rows[0]['source_matches']);self.assertTrue(rows[0]['receipt_matches'])
            self.assertEqual(asset.read_bytes(),b'previous')
            asset.write_bytes(b'candidate')
            rows=p.deployment(reconciler)
            self.assertTrue(rows[0]['source_matches']);self.assertFalse(rows[0]['receipt_matches'])

    def test_observer_records_native_changes_without_requesting_activation_or_scan(self):
        now=[10.0]
        native=Obj(current=lambda:copy.deepcopy(frame(10,'old','/old/1')['current'] if now[0]<13 else frame(13,'new','/new/2')['current']),connectivity=lambda:'full')
        with patch.object(p.time,'sleep',side_effect=lambda seconds:now.__setitem__(0,now[0]+seconds)), \
             patch.object(p,'worker_journal',side_effect=lambda _:frame(13,'new','/new/2','VERIFIED')['handover'] if now[0]>=13 else {}):
            frames=p.observe(native,Obj(clock=lambda:now[0]),Path('/unused'),6)
        self.assertEqual(len(frames),3)
        self.assertEqual(len(p.transitions(frames)),1)


if __name__=='__main__':unittest.main()
