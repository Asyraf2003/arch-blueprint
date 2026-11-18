#!/usr/bin/env python3
"""Fresh blueprint composition and guest regressions without host mutations."""
import contextlib
import importlib.util
import io
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
HOST=ROOT/'desired/host/zenbook'


class Composition(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        # Match the real placement so the shared ../../../pilot owner resolves.
        self.root=Path(self.temp.name)/'desired/host/zenbook';self.root.mkdir(parents=True)
        self.log=self.root/'calls';self.bin=self.root/'commands';self.bin.mkdir()
        shutil.copy2(HOST/'reconcile.sh',self.root/'reconcile.sh')
        for directory,label in [('input','input'),('ssh-agent','ssh'),('gesture','gesture')]:
            target=self.root/directory;target.mkdir()
            (target/'reconcile.sh').write_text('printf "'+label+' %s\\n" "$1" >> "$WIFI_COMPOSITION_LOG"\n')
        for directory in ('wifi-smart','fokus','audio','camera','ocr','captions','taskfirst'):
            (self.root/directory).mkdir();(self.root/directory/'reconcile.py').write_text('# fixture boundary\n')
        pilot=Path(self.temp.name)/'pilot';pilot.mkdir();(pilot/'oled-shift.py').write_text('# fixture boundary\n')
        scripts=Path(self.temp.name)/'scripts';scripts.mkdir()
        (scripts/'setup-mypc-sync.sh').write_text('printf "mypc %s\\n" "$1" >> "$WIFI_COMPOSITION_LOG"\n')
        for recipe in ('camera/eye-package','captions/vad-package','transfer/package','cast/package','npu/package'):
            (self.root/recipe).mkdir(parents=True)
        for name,body in {
            'sudo':'printf "sudo %s\\n" "$*" >> "$WIFI_COMPOSITION_LOG"\n[ "$1" != test ]\n',
            'makepkg':'printf "pkgname = fixture-source\\npkgver = 1\\npkgrel = 1\\n"\n',
            'pacman':'printf "fixture-source 1-1\\n"\n',
            'systemctl':'exit 0\n',
            'cmp':'exit 0\n',
            'python3':'component=${1%/reconcile.py}; component=${component##*/}\nprintf "%s %s\\n" "$component" "$2" >> "$WIFI_COMPOSITION_LOG"\n',
        }.items():
            path=self.bin/name;path.write_text('#!/bin/sh\n'+body);path.chmod(0o755)
        self.env={**os.environ,'PATH':str(self.bin)+os.pathsep+os.environ['PATH'],'WIFI_COMPOSITION_LOG':str(self.log)}

    def invoke(self,command):
        result=subprocess.run(['bash',str(self.root/'reconcile.sh'),command],env=self.env,capture_output=True,text=True,timeout=10)
        calls=self.log.read_text().splitlines() if self.log.exists() else []
        return result,[line for line in calls if not line.startswith('sudo ')]

    def test_host_apply_reconstructs_wifi_once_after_existing_components(self):
        result,calls=self.invoke('apply')
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(calls,['input apply','ssh reconstruct','mypc apply','gesture apply','fokus apply','audio apply',
                                'oled-shift.py reconstruct','wifi-smart reconstruct','camera apply',
                                'ocr apply','captions apply','taskfirst reconstruct'])

    def test_host_verify_never_reconstructs_or_enables_wifi(self):
        result,calls=self.invoke('verify')
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertEqual(calls,['input verify','ssh verify-intent','mypc verify','gesture verify','fokus verify','audio verify',
                                'oled-shift.py verify','wifi-smart verify','camera verify',
                                'ocr verify','captions verify','taskfirst verify-auto'])

    def test_missing_wifi_source_fails_before_component_activation(self):
        (self.root/'wifi-smart/reconcile.py').unlink()
        result,calls=self.invoke('apply')
        self.assertNotEqual(result.returncode,0)
        self.assertIn('missing canonical component',result.stderr);self.assertEqual(calls,[])


class PrivateProfiles(unittest.TestCase):
    def invoke(self,user,password):
        with tempfile.TemporaryDirectory() as temp:
            root=Path(temp);log=root/'args.json'
            for name,body in {
                'id':'#!/bin/sh\nprintf "%s\\n" "$WIFI_TEST_USER"\n',
                'nmcli':'#!/usr/bin/python3\nimport json,os,sys\nfrom pathlib import Path\nPath(os.environ["WIFI_TEST_ARGS"]).write_text(json.dumps(sys.argv[1:]))\n',
            }.items():
                path=root/name;path.write_text(body);path.chmod(0o755)
            env={**os.environ,'PATH':str(root)+os.pathsep+os.environ['PATH'],'WIFI_TEST_USER':user,'WIFI_TEST_ARGS':str(log)}
            args=['bash',str(HOST/'bin/wifi'),'connect','fixture-ssid']
            if password:args.append('fixture-password')
            result=subprocess.run(args,env=env,capture_output=True,text=True,timeout=10)
            self.assertEqual(result.returncode,0,result.stderr)
            return json.loads(log.read_text())

    def test_guest_password_profile_remains_private(self):
        self.assertEqual(self.invoke('guest',True),['device','wifi','connect','fixture-ssid','password','fixture-password','private','yes'])

    def test_guest_interactive_profile_remains_private(self):
        self.assertEqual(self.invoke('guest',False),['--ask','device','wifi','connect','fixture-ssid','private','yes'])

    def test_owner_connection_keeps_existing_nm_behavior(self):
        self.assertEqual(self.invoke('owner',True),['device','wifi','connect','fixture-ssid','password','fixture-password'])


class FreshBundle(unittest.TestCase):
    def setUp(self):
        self.temp=tempfile.TemporaryDirectory();self.addCleanup(self.temp.cleanup)
        self.root=Path(self.temp.name);self.calls=[];self.enabled=False
        spec=importlib.util.spec_from_file_location('fresh_wifi',HOST/'wifi-smart/reconcile.py')
        self.d=importlib.util.module_from_spec(spec);spec.loader.exec_module(self.d)
        d=self.d;dispatcher=self.root/'system/dispatcher'
        def unit(*args,**kwargs):
            self.calls.append(args)
            if args[0]=='enable':self.enabled=True
            return subprocess.CompletedProcess(args,int(not self.enabled) if args[0]=='is-enabled' else 0,'inactive\n','')
        def write(path,data,mode):
            self.assertTrue(path.is_relative_to(self.root));path.parent.mkdir(parents=True,exist_ok=True)
            path.write_bytes(data);path.chmod(mode)
        original=Path.stat
        def root_owned(path,*args,**kwargs):
            result=original(path,*args,**kwargs)
            if path==dispatcher:
                fields=list(result);fields[4]=0;return os.stat_result(fields)
            return result
        for guard in (patch.object(d,'BIN',self.root/'bin/.wifi-smart'),patch.object(d,'UNIT',self.root/'units'),
                      patch.object(d,'DISPATCH',dispatcher),patch.object(d,'STATE',self.root/'state/deploy'),
                      patch.object(d,'unit',side_effect=unit),patch.object(d,'write',side_effect=write),
                      patch.object(Path,'stat',root_owned)):
            guard.start();self.addCleanup(guard.stop)

    def test_empty_machine_materializes_real_v2_bundle_and_enables_login_gate(self):
        with contextlib.redirect_stdout(io.StringIO()):self.d.reconstruct()
        files=self.d.payloads();self.assertEqual(len(files),8)
        for path,data,mode in files:
            self.assertEqual(path.read_bytes(),data);self.assertEqual(path.stat().st_mode&0o777,mode)
        self.assertEqual(json.loads((self.d.BIN/'policy.json').read_text())['version'],2)
        self.assertFalse((self.d.BIN/'disabled').exists())
        self.assertIn(('enable','blueprint-wifi-smart-gate.service'),self.calls)
        self.assertIn(('start','blueprint-wifi-smart-gate.service'),self.calls)

    def test_reapply_preserves_explicit_hold_without_restarting_native_units(self):
        with contextlib.redirect_stdout(io.StringIO()):self.d.reconstruct()
        (self.d.BIN/'disabled').touch();self.calls.clear()
        with contextlib.redirect_stdout(io.StringIO()):self.d.reconstruct()
        self.assertTrue((self.d.BIN/'disabled').exists());self.assertEqual(self.calls,[])


if __name__=='__main__':unittest.main()
