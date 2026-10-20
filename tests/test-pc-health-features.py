#!/usr/bin/env python3
"""Read-only status queries must not become feature activations or bat init."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SOURCE = Path(__file__).resolve().parents[1]/'desired/host/zenbook/bin/pc-health'
STUB = '''#!/usr/bin/env python3
import json,os,pathlib,sys
name=pathlib.Path(sys.argv[0]).name
args=sys.argv[1:]
with open(os.environ['QUERY_LOG'],'a') as f:f.write(json.dumps([name,args])+'\\n')
if name=='systemctl':
    assert not any(x in args for x in ['start','stop','enable','disable','restart','reset-failed','daemon-reload'])
    print('loaded' if 'show' in args else 'enabled' if 'is-enabled' in args else 'inactive')
elif name=='nmcli':
    assert args==['-g','WIFI','general'];print('enabled')
elif name=='bluetoothctl':
    assert args==['show'];print('Powered: no')
elif name=='busctl':
    assert args[:2]==['--user','--auto-start=no']
    assert not any(x in args for x in ['Unlock','Lock','GetSecret','GetSecrets','CreateCollection'])
    print('o "/org/freedesktop/secrets/collection/login"' if 'ReadAlias' in args else
          'b true' if os.environ.get('KEYRING_LOCKED')=='1' else 'b false')
elif name in ('sudo','bat'):
    raise SystemExit('FORBIDDEN: mutating/privileged initializer called')
elif name=='ai':
    assert args in (['mic'],['kamera'],['speaker'],['bingkai'],['mata'],['teks'])
    print('AI_MIC=OFF' if args==['mic'] else 'AI_SPEAKER=OFF' if args==['speaker'] else 'AI_EYE=OFF' if args==['mata'] else 'AI_FRAMING=OFF' if args==['bingkai'] else 'AI_CAPTIONS=OFF' if args==['teks'] else 'AI_CAMERA=ON (CPU; IDLE)')
else:
    assert args==[],(name,args)
    if os.environ.get('BROKEN')==name:
        print('UNAVAILABLE: fixture owner stale',file=sys.stderr);raise SystemExit(1)
    if os.environ.get('MALFORMED')==name:
        print('not a status');raise SystemExit(0)
    values={'kbd':'KBD=AUTO level=0 cahaya=50 lux','malam':'MALAM=AUTO',
            'baca':'BACA=OFF','fokus':'FOKUS=ON','audio':'AUDIO=ON / BYPASS',
            'hotspot':'HOTSPOT=OFF','hp':'HP=OFF','cast':'CAST=OFF','ocr':'OCR=READY (MANUAL; CPU; eng+ind)','vram':'VRAM_SETTING=2 (1024 MiB)\\nVRAM_ACTIVE=1024 MiB'}
    print(values[name])
'''


class FeatureStatus(unittest.TestCase):
    def run_health(self, broken='', malformed='', keyring_locked=False):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp);bin_dir=root/'bin';bin_dir.mkdir()
            for name in ['systemctl','nmcli','bluetoothctl','busctl','sudo','bat','ai','kbd','malam','baca','fokus','audio','hotspot','vram','hp','ocr','cast']:
                p=bin_dir/name;p.write_text(STUB);p.chmod(0o755)
            cfg=root/'.config/arch-blueprint';cfg.mkdir(parents=True)
            (cfg/'power-idle.conf').write_text('OFF_MINUTES=3\nSUSPEND_MINUTES=30\n')
            dropin=root/'.config/systemd/user/gnome-keyring-daemon.service.d'
            dropin.mkdir(parents=True)
            (dropin/'10-blueprint-tpm.conf').write_text('ExecStart=%h/bin/.keyring/helper daemon\n')
            env=dict(os.environ,HOME=str(root),XDG_CONFIG_HOME=str(root/'.config'),
                     XDG_RUNTIME_DIR=str(root/'run'),DISPLAY=':99999',
                     PATH=str(bin_dir)+':/usr/bin',QUERY_LOG=str(root/'queries'),BROKEN=broken,MALFORMED=malformed,
                     KEYRING_LOCKED='1' if keyring_locked else '0')
            r=subprocess.run(['bash',str(SOURCE),'--features'],text=True,capture_output=True,env=env,timeout=20)
            calls=[json.loads(x) for x in (root/'queries').read_text().splitlines()]
            return r,calls

    def test_actual_modes_and_effect_states_are_visible(self):
        r,calls=self.run_health()
        for text in ['Lampu keyboard : AUTO level=0','Warna hangat : AUTO',
                     'Fokus : MANUAL | ON','Speaker OEM : BAWAAN KEDUA MODE | ON / BYPASS',
                     'Mic AI : MANUAL | OFF','Audio diterima AI : MANUAL | OFF','Kamera AI : saat dipakai | ON (CPU; IDLE)',
                     'Kontak mata kamera : MANUAL | OFF','Bingkai kamera : MANUAL | OFF','Teks audio : MANUAL | OFF','Layar HP : MANUAL | OFF','Layar nirkabel : MANUAL | OFF',
                     'OCR : saat dipanggil | READY (MANUAL; CPU; eng+ind)',
                     'Wi-Fi : MANUAL | ON','Bluetooth : MANUAL | OFF']:
            self.assertIn(text,r.stdout)

    def test_no_bat_or_privileged_operation_and_no_feature_actions(self):
        r,calls=self.run_health()
        self.assertNotIn('bat',[x[0] for x in calls])
        self.assertNotIn('sudo',[x[0] for x in calls])
        self.assertNotIn('FORBIDDEN',r.stdout+r.stderr)
        for name,args in calls:
            if name not in ('systemctl','nmcli','bluetoothctl','busctl'):
                self.assertIn(args,([],['mic'],['kamera'],['speaker'],['bingkai'],['mata'],['teks']))

    def test_keyring_reports_actual_lock_without_unlock_or_secret_access(self):
        r,calls=self.run_health()
        self.assertIn('Keyring : AUTO | vault=UNLOCKED',r.stdout)
        r,calls=self.run_health(keyring_locked=True)
        self.assertIn('Keyring : AUTO | vault=LOCKED',r.stdout)
        for name,args in calls:
            if name=='busctl':
                self.assertIn('--auto-start=no',args)
                self.assertTrue('ReadAlias' in args or 'Locked' in args)

    def test_stale_provider_reports_reason_and_continues(self):
        r,calls=self.run_health(broken='kbd')
        self.assertIn('Lampu keyboard : UNAVAILABLE — UNAVAILABLE: fixture owner stale',r.stdout)
        self.assertIn('Hotspot : MANUAL | OFF',r.stdout)
        self.assertNotEqual(r.returncode,0)

    def test_success_exit_without_status_is_not_accepted(self):
        r,calls=self.run_health(malformed='fokus')
        self.assertIn('Fokus : UNAVAILABLE — jawaban provider',r.stdout)

    def test_wallpaper_mode_is_not_invented(self):
        r,calls=self.run_health()
        self.assertIn('Wallpaper saat ini : UNAVAILABLE',r.stdout)
        self.assertNotIn('Wallpaper : AUTO saat startx | ON',r.stdout)
        self.assertNotEqual(r.returncode,0)


if __name__=='__main__':unittest.main(verbosity=2)
