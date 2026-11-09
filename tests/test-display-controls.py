#!/usr/bin/env python3
"""RandR layout/failure contracts with disposable outputs; no host display writes."""
import contextlib
import copy
import fcntl
import importlib.machinery
import importlib.util
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.dont_write_bytecode = True
ROOT = Path(__file__).resolve().parents[1]
loader = importlib.machinery.SourceFileLoader('display_cli', str(ROOT/'desired/host/zenbook/bin/layar'))
spec = importlib.util.spec_from_loader(loader.name, loader)
display = importlib.util.module_from_spec(spec); loader.exec_module(display)
STANDARD = display.standard


def query(panel='1920x1200+0+0', external='', connected=True):
    return (f'Screen 0: minimum 320 x 200, current 3840 x 1200, maximum 16384 x 16384\n'
            f'eDP-1 connected primary {panel} (normal left inverted right x axis y axis)\n'
            '   1920x1200 60.00*+\n   1920x1080 60.00\n   1280x720 60.00\n'
            f'HDMI-1 {"connected" if connected else "disconnected"} {external} (normal left inverted right x axis y axis)\n'
            f'   1920x1080 60.00{"*" if external else ""}+\n   1280x720 60.00\n')


class Display(unittest.TestCase):
    def setUp(self):
        self.outputs = display.parse(query())
        self.calls = []
        self.fail_enable = self.fail_dryrun = self.fail_off = False
        self.fail_restore = False
        self.tmp = tempfile.TemporaryDirectory(prefix='display-controls-'); self.addCleanup(self.tmp.cleanup)
        self.env = patch.dict(os.environ, DISPLAY=':99', XDG_RUNTIME_DIR=self.tmp.name)
        self.env.start(); self.addCleanup(self.env.stop)
        for name, value in [('snapshot', self.snapshot), ('native', self.native),
                            ('standard', lambda _: None), ('notify', lambda _: None)]:
            p = patch.object(display, name, value); p.start(); self.addCleanup(p.stop)

    def snapshot(self): return copy.deepcopy(self.outputs)

    def native(self, *args):
        self.calls.append(args)
        self.assertEqual(args[0], 'xrandr')
        if '--dryrun' in args:
            if self.fail_dryrun: raise display.Unavailable('fixture dryrun refused')
            return ''
        if self.fail_restore:
            raise display.Unavailable('fixture server unavailable')
        current = None; i = 1
        while i < len(args):
            option = args[i]; i += 1
            if option == '--output': current = self.outputs[args[i]]; i += 1
            elif option == '--mode':
                current['current'] = args[i]; i += 1
                current['rate'] = current['rate'] or '60.00'
                w, h = current['modes'][current['current']]
                current['geometry'] = (w,h,0,0)
            elif option == '--auto':
                current['current'] = current['preferred']
                w, h = current['modes'][current['current']]; current['geometry'] = (w,h,0,0)
            elif option == '--pos':
                x,y = map(int,args[i].split('x')); i += 1
                current['geometry'] = (*current['geometry'][:2],x,y)
            elif option == '--primary':
                for out in self.outputs.values(): out['primary'] = out is current
            elif option == '--rate': current['rate'] = args[i]; i += 1
            elif option == '--off':
                if self.fail_off:
                    self.fail_off = False; raise display.Unavailable('fixture disable failed')
                current['geometry'] = None; current['current'] = None; current['rate'] = None
            else: self.fail('unexpected native option '+option)
        if self.fail_enable:
            self.fail_enable = False
            raise display.Unavailable('fixture partially applied enable')
        return ''

    def invoke(self):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            self.assertEqual(display.run(['next']), 0)
        return out.getvalue()

    def test_four_presses_derive_cycle_from_actual_outputs(self):
        for mode in ('DUPLIKAT', 'PERLUAS', 'EKSTERNAL', 'LAPTOP'):
            self.assertIn('LAYAR='+mode, self.invoke())
        p,e = display.pair(self.outputs)
        self.assertEqual(p['current'],'1920x1200')
        self.assertIsNone(e['geometry'])

    def test_duplicate_has_same_whole_desktop_resolution_without_scale(self):
        self.invoke(); p,e = display.pair(self.outputs)
        self.assertEqual(p['geometry'],e['geometry'])
        self.assertEqual(p['current'],'1920x1080')
        self.assertFalse(any(x in ('--scale','--transform','--dpi','--gamma','--brightness') for call in self.calls for x in call))

    def test_extend_is_nonoverlapping_and_restores_preferred_panel_size(self):
        self.invoke(); self.invoke(); p,e = display.pair(self.outputs)
        self.assertEqual(p['geometry'],(1920,1200,0,0))
        self.assertEqual(e['geometry'],(1920,1080,1920,0))

    def test_external_proven_on_before_laptop_is_disabled(self):
        self.invoke(); self.invoke(); self.calls.clear(); self.invoke()
        writes = [call for call in self.calls if '--dryrun' not in call]
        self.assertIn('HDMI-1',writes[0]); self.assertNotIn('--off',writes[0])
        self.assertEqual(writes[1],('xrandr','--output','eDP-1','--off'))

    def test_no_external_is_notice_only(self):
        self.outputs['HDMI-1']['connected'] = False
        before = self.snapshot(); self.invoke()
        self.assertEqual(self.outputs,before); self.assertEqual(self.calls,[])

    def test_multiple_external_outputs_do_not_guess_or_disconnect(self):
        self.outputs['DP-1'] = dict(self.outputs['HDMI-1'],name='DP-1')
        with self.assertRaisesRegex(display.Unavailable,'lebih dari satu'): self.invoke()
        self.assertEqual(self.calls,[])

    def test_missing_common_mode_rejects_before_write(self):
        self.outputs['HDMI-1']['modes'] = {'3840x2160':(3840,2160)}
        with self.assertRaisesRegex(display.Unavailable,'resolusi bersama'): self.invoke()
        self.assertEqual(self.calls,[])

    def test_dryrun_failure_never_writes_even_for_recovery(self):
        self.fail_dryrun = True; before = self.snapshot()
        with self.assertRaisesRegex(display.Unavailable,'dryrun'): self.invoke()
        self.assertEqual(self.outputs,before)
        self.assertTrue(all('--dryrun' in call for call in self.calls))

    def test_partial_enable_failure_restores_old_layout_without_success(self):
        before = self.snapshot(); self.fail_enable = True
        with self.assertRaisesRegex(display.Unavailable,'sebelumnya dipulihkan'): self.invoke()
        self.assertEqual(self.outputs,before)

    def test_disable_failure_restores_previous_extended_layout(self):
        self.invoke(); self.invoke(); before = self.snapshot(); self.fail_off = True
        with self.assertRaisesRegex(display.Unavailable,'sebelumnya dipulihkan'): self.invoke()
        self.assertEqual(self.outputs,before)

    def test_destination_disappears_before_ack_never_disables_panel(self):
        p,e = display.pair(self.outputs)
        desired = display.plan(p,e,'eksternal')
        old = self.native
        def unplug(*args):
            result = old(*args)
            if '--mode' in args: self.outputs['HDMI-1']['connected'] = False
            return result
        with patch.object(display,'native',side_effect=unplug), \
                self.assertRaisesRegex(display.Unavailable,'sumber belum dimatikan'):
            display.apply(desired)
        self.assertFalse(any('--off' in call for call in self.calls))

    def test_topology_change_before_mutation_is_rejected(self):
        outputs = self.snapshot(); self.outputs['HDMI-1']['connected'] = False
        p,e = display.pair(outputs)
        with self.assertRaisesRegex(display.Unavailable,'berubah'): display.change(outputs,p,e,'duplikat')
        self.assertEqual(self.calls,[])

    def test_busy_press_is_not_queued(self):
        root = Path(self.tmp.name)/'arch-blueprint/display'; root.mkdir(parents=True)
        with (root/'lock').open('a') as lock:
            fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
            self.assertIn('BUSY',self.invoke())
        self.assertEqual(self.calls,[])

    def test_unrestorable_failure_is_honest(self):
        self.fail_restore = True
        with self.assertRaisesRegex(display.Unavailable,'RECOVERY_FAILED'): self.invoke()

    def test_status_never_changes_layout(self):
        with contextlib.redirect_stdout(io.StringIO()) as out:
            display.run([])
        self.assertIn('LAYAR=LAPTOP',out.getvalue()); self.assertEqual(self.calls,[])

    def test_custom_scale_and_rotation_are_not_overwritten(self):
        normal = ('eDP-1 connected\n\tTransform: 1.000000 0.000000 0.000000\n'
                  '\t 0.000000 1.000000 0.000000\n\t 0.000000 0.000000 1.000000\n')
        for contents in (normal.replace('1.000000','1.250000',1), normal+'\tPanning: 3000x2000+0+0\n'):
            with patch.object(display,'native',return_value=contents), self.assertRaises(display.Unavailable):
                STANDARD({'eDP-1':self.outputs['eDP-1']})
        rotated = display.parse(query(panel='1920x1200+0+0 left'))['eDP-1']
        with patch.object(display,'native',return_value=normal), self.assertRaisesRegex(display.Unavailable,'rotasi'):
            STANDARD({'eDP-1':rotated})
        with patch.object(display,'native',return_value=normal):
            STANDARD({'eDP-1':self.outputs['eDP-1']})


if __name__ == '__main__': unittest.main(verbosity=2)
