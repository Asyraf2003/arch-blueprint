#!/usr/bin/env python3
"""Exercise real native batch apply in an isolated repo/HOME with mixed scripts."""
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

PILOT=Path(__file__).resolve().parents[1]/'pilot/local-workflow-scripts.sh'


class Replay(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory();self.root=Path(self.tmp.name)
        (self.root/'repo/pilot').mkdir(parents=True)
        self.canonical=self.root/'repo/desired/host/zenbook/bin';self.canonical.mkdir(parents=True)
        self.live=self.root/'home/bin';self.live.mkdir(parents=True)
        self.pilot=self.root/'repo/pilot/local-workflow-scripts.sh';shutil.copy2(PILOT,self.pilot)
        self.env=dict(os.environ,HOME=str(self.root/'home'),XDG_STATE_HOME=str(self.root/'state'))

    def tearDown(self):self.tmp.cleanup()

    def add(self,name,text):
        (self.canonical/name).write_text(text);(self.canonical/name).chmod(0o755)
        (self.live/name).write_text('#!/bin/sh\nprintf old\\n\n');(self.live/name).chmod(0o755)

    def run_pilot(self,*args):
        return subprocess.run(['bash',str(self.pilot),*args],env=self.env,text=True,capture_output=True,timeout=15)

    def test_mixed_python_and_bash_materialize_without_execution(self):
        self.add('clean','#!/usr/bin/env python3\nraise RuntimeError("MUST NOT EXECUTE")\n')
        self.add('control','#!/usr/bin/env bash\nexit 55\n')
        pre=self.run_pilot('preflight');self.assertEqual(pre.returncode,0,pre.stderr)
        values=dict(x.split('=',1) for x in pre.stdout.splitlines() if '=' in x and not x.startswith('---'))
        rollback=self.run_pilot('prepare-rollback','--expect-live-batch',values['apply_precondition_live_batch'])
        self.assertEqual(rollback.returncode,0,rollback.stderr)
        fields=dict(x.split('=',1) for x in rollback.stdout.splitlines() if '=' in x)
        result=self.run_pilot('apply','--expect-canonical-batch',values['canonical_batch'],'--expect-live-batch',values['apply_precondition_live_batch'],'--rollback',fields['rollback_artifact'])
        self.assertEqual(result.returncode,0,result.stderr)
        for p in self.canonical.iterdir():self.assertEqual(p.read_bytes(),(self.live/p.name).read_bytes())
        self.assertIn('receipt_vs_live=MATCH',self.run_pilot('observe').stdout)

    def test_invalid_python_refused_before_mutation(self):
        self.add('clean','#!/usr/bin/env python3\nif True\n')
        before=(self.live/'clean').read_bytes();r=self.run_pilot('validate')
        self.assertNotEqual(r.returncode,0);self.assertEqual(before,(self.live/'clean').read_bytes())

    def test_invalid_bash_still_refused(self):
        self.add('control','#!/usr/bin/env bash\nif ; then\n')
        self.assertNotEqual(self.run_pilot('validate').returncode,0)


if __name__=='__main__':unittest.main(verbosity=2)
