#!/usr/bin/env python3
"""Human reports use measured values and stay separate from technical detail."""
import contextlib
import importlib.util
import io
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest

ROOT=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('maintenance_view',ROOT/'desired/host/zenbook/maintenance/manage.py')
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)

class Presentation(unittest.TestCase):
    def test_battery_at_charge_limit_is_explained_without_invented_duration(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);bat=root/'BAT0';bat.mkdir();ac=root/'AC0';ac.mkdir()
            values={'type':'Battery','status':'Not charging','capacity':'80','energy_now':'53600000',
                    'energy_full':'67000000','energy_full_design':'75000000','power_now':'0',
                    'charge_control_end_threshold':'80','cycle_count':'12'}
            for name,value in values.items():(bat/name).write_text(value)
            (ac/'type').write_text('Mains');(ac/'online').write_text('1')
            battery=m.battery_snapshot(root)
        self.assertAlmostEqual(battery['health_percent'],89.333333,places=5)
        self.assertIsNone(battery['hours_remaining'])
        report=dict(uptime_seconds='3600',kernel='test',installed_packages='linux 7.3.4\n',
                    system_failed_units='0 loaded units listed.',user_failed_units='0 loaded units listed.',copilot_service='active')
        summary=m.human_pc_summary(report,battery,dict(total=16*1024**3,used=4*1024**3,available=12*1024**3),
                                   SimpleNamespace(total=100*1024**3,used=60*1024**3,free=40*1024**3),'Test CPU')
        self.assertIn('80%',summary['Baterai']);self.assertIn('batas 80%',summary['Baterai'])
        self.assertIn('89,3%',summary['Kapasitas baterai'])
        self.assertIn('4,0 GiB terpakai dari 16,0 GiB',summary['RAM'])
        self.assertNotIn('Perkiraan durasi',summary)

    def test_missing_battery_is_reported_as_unavailable(self):
        with tempfile.TemporaryDirectory() as tmp:self.assertIsNone(m.battery_snapshot(Path(tmp)))

    def test_cleanup_footer_shows_before_after_and_actual_difference(self):
        out=io.StringIO()
        with contextlib.redirect_stdout(out):
            m.print_cleanup_summary({'bytes':1024**3,'complete':True},
                                    {'bytes':512*1024**2,'complete':True},10*1024**3,10*1024**3+512*1024**2)
        text=out.getvalue()
        self.assertIn('Cache sebelum: 1,00 GiB',text)
        self.assertIn('Cache sesudah: 512,00 MiB',text)
        self.assertIn('Cache berkurang: 512,0 MiB',text)
        self.assertIn('recovery',text)
        self.assertIn('Efek:',text)
        self.assertIn('cookie, token',text)

if __name__=='__main__':unittest.main(verbosity=2)
