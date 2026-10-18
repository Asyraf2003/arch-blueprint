#!/usr/bin/env python3
"""Ownership refusals/query-only contracts; no real media/network/provider access."""
import copy
import json
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest
from unittest.mock import patch

SOURCE=Path(__file__).resolve().parents[1]/'desired/host/zenbook/bin/cast'
ns=runpy.run_path(str(SOURCE));g=ns['run'].__globals__

class Contracts(unittest.TestCase):
    def test_off_help_and_query_do_not_create_state_or_call_providers(self):
        with tempfile.TemporaryDirectory() as temp, patch.dict(os.environ,XDG_RUNTIME_DIR=temp), patch.dict(g,command=lambda *_:self.fail('provider accessed')):
            for args in ([],['off'],['--help']):self.assertEqual(ns['run'](args),0)
            self.assertEqual(list(Path(temp).iterdir()),[])

    def test_invalid_cli_does_not_access_runtime(self):
        with patch.dict(g,command=lambda *_:self.fail('provider accessed')):
            self.assertEqual(ns['run'](['status']),2)

    def test_symlink_runtime_is_refused(self):
        with tempfile.TemporaryDirectory() as temp, patch.dict(os.environ,XDG_RUNTIME_DIR=temp):
            root=Path(temp)/'arch-blueprint';root.symlink_to('/tmp')
            with self.assertRaisesRegex(ns['Unavailable'],'runtime'):ns['run'](['on'])

    def test_live_foreign_worker_receipt_is_not_signalled(self):
        with tempfile.TemporaryDirectory() as temp, patch.dict(os.environ,XDG_RUNTIME_DIR=temp):
            root=Path(temp)/'arch-blueprint/cast';root.mkdir(parents=True,mode=0o700)
            (root/'owner.json').write_text(json.dumps(ns['identity'](os.getpid())))
            with patch.dict(g,terminate=lambda *_:self.fail('foreign process signalled')):
                with self.assertRaisesRegex(ns['Unavailable'],'bukan proses Cast'):ns['run'](['off'])

    def test_crashed_provider_cleanup_requires_exact_server_node_and_module(self):
        saved=dict(cookie=17,sink=dict(node=41,serial=123,module=536870917),pids=[19])
        current=dict(saved,pids=[]);calls=[]
        def audio():return copy.deepcopy(current) if not calls else dict(cookie=17,sink=None,pids=[])
        with patch.dict(g,audio=audio,modules=lambda:{536870917:ns['MODULE_ARGS']},command=lambda *a:calls.append(a)):
            ns['cleanup_audio'](dict(audio=saved))
        self.assertEqual(calls,[('pactl','unload-module','536870917')])

    def test_audio_drift_new_server_reused_id_or_other_client_is_never_unloaded(self):
        saved=dict(cookie=17,sink=dict(node=41,serial=123,module=536870917),pids=[19])
        for field,value in [('cookie',18),('sink',dict(node=41,serial=124,module=536870917)),('pids',[55])]:
            current=copy.deepcopy(saved);current['pids']=[];current[field]=value
            with self.subTest(field=field),patch.dict(g,audio=lambda:current,command=lambda *_:self.fail('foreign audio changed')):
                with self.assertRaisesRegex(ns['Unavailable'],'RECOVERY_FAILED'):ns['cleanup_audio'](dict(audio=saved))

    def test_unowned_or_missing_audio_proof_is_not_guessed(self):
        current=dict(cookie=17,sink=dict(node=41,serial=123,module=536870917),pids=[])
        with patch.dict(g,audio=lambda:current,command=lambda *_:self.fail('unowned audio changed')):
            with self.assertRaisesRegex(ns['Unavailable'],'tanpa proof'):ns['cleanup_audio']({})
        current['sink']=None
        with patch.dict(g,audio=lambda:current,modules=lambda:{536870917:'native args'}):
            with self.assertRaisesRegex(ns['Unavailable'],'identitas node'):ns['cleanup_audio'](dict(audio=dict(cookie=17,sink=dict(module=536870917))))

    def test_firewalld_guard_prevents_native_implicit_reload(self):
        calls=[]
        def cmd(*args):
            calls.append(args)
            if args[0]=='pacman':return 'gnome-network-displays-blueprint 0.99.0-2'
            if args[0]=='nmcli':return 'enabled'
            if args[0]=='busctl':return 'as 1 "org.fedoraproject.FirewallD1"'
            self.fail(str(args))
        with patch.dict(g,command=cmd,app_pid=lambda:None,audio=lambda:dict(sink=None),modules=lambda:{},shutil=type('Available',(),{'which':staticmethod(lambda _:True)})):
            with self.assertRaisesRegex(ns['Unavailable'],'firewalld'):ns['preflight']()
        self.assertFalse(any('reload' in c or 'addZone' in c for c in calls))

    def test_native_error_is_not_reported_as_success(self):
        with tempfile.TemporaryDirectory() as temp,patch.dict(os.environ,XDG_RUNTIME_DIR=temp):
            root=Path(temp)/'arch-blueprint/cast';root.mkdir(parents=True,mode=0o700)
            import time
            (root/'owner.json').write_text(json.dumps(dict(phase='READY',session='fixture',state='ERROR',updated=time.monotonic())))
            with patch.dict(g,owned=lambda _:True,alive=lambda _:True,session=lambda:'fixture'):
                with self.assertRaisesRegex(ns['Unavailable'],'ERROR'):ns['run']([])

if __name__=='__main__':unittest.main(verbosity=2)
