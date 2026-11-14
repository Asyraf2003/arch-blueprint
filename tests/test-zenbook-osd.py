#!/usr/bin/env python3
"""Read-only tests for zenbook-osd with mock wpctl, brightnessctl and notify-send.

Run: python3 tests/test-zenbook-osd.py
"""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[1] / "desired/host/zenbook/bin/zenbook-osd"

MOCK = r'''#!/usr/bin/env python3
import json, os, sys
from pathlib import Path
name=Path(sys.argv[0]).name
args=sys.argv[1:]
sp=Path(os.environ['STATE']); s=json.loads(sp.read_text())
s['log'].append([name,args])
if name=='wpctl':
 node='sink' if '@DEFAULT_AUDIO_SINK@' in args else 'source'
 if args[0]=='set-volume':
  assert args[:3]==['set-volume','-l','1.0']
  delta=args[-1]
  assert delta in ('5%+','5%-')
  s[node]['v']=max(0,min(100,s[node]['v']+(5 if delta=='5%+' else -5)))
 elif args[0]=='set-mute': s[node]['mute']=(not s[node]['mute']) if args[-1]=='toggle' else args[-1]=='1'
 elif args[0]=='get-volume':
  print('Volume: %.2f'%(s[node]['v']/100)+(' [MUTED]' if s[node]['mute'] else ''))
elif name=='brightnessctl':
 assert args[:2]==['-d','amdgpu_bl1'] or args[:4]==['-c','leds','-d','asus::kbd_backlight']
 typ='keyboard' if '-c' in args else 'screen'
 if 'set' in args:
  value=args[-1]
  if typ=='screen':
   assert value in ('+5%','5%-')
   s[typ]['v']=max(0,min(400000,s[typ]['v']+(20000 if value=='+5%' else -20000)))
  else: s[typ]['v']=int(value)
 if args[-1]=='get': print(s[typ]['v'])
 elif args[-1]=='max': print(s[typ]['max'])
sp.write_text(json.dumps(s))
'''

class OSDTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        root = Path(self.temp.name)
        mock_bin = root / "bin"
        mock_bin.mkdir()
        self.state = root / "state.json"
        for name in ("wpctl", "brightnessctl", "notify-send"):
            script = mock_bin / name
            script.write_text(MOCK)
            script.chmod(0o755)
        self.state.write_text(json.dumps({
            "sink": {"v": 95, "mute": False},
            "source": {"v": 50, "mute": True},
            "screen": {"v": 160000, "max": 400000},
            "keyboard": {"v": 0, "max": 3},
            "log": [],
        }))
        self.env = os.environ.copy()
        self.env.update(PATH=str(mock_bin) + ":" + os.environ["PATH"],
                        STATE=str(self.state), HOME=str(root))

    def osd(self, *args):
        return subprocess.run(["bash", str(SCRIPT), *args], env=self.env,
                              capture_output=True, text=True)

    def test_volume_clamped_to_100_and_steps_five(self):
        self.assertEqual(self.osd("volume", "up").stdout.strip(), "100")
        self.assertEqual(self.osd("volume", "up").stdout.strip(), "100")
        self.assertEqual(self.osd("volume", "down").stdout.strip(), "95")

    def test_mute_unmute_symbols(self):
        self.assertEqual(self.osd("volume", "toggle").stdout.strip(), "×")
        self.assertEqual(self.osd("volume", "toggle").stdout.strip(), "○")
        self.assertEqual(self.osd("mic", "toggle").stdout.strip(), "○")

    def test_repeated_mute_and_unmute_are_deterministic(self):
        for action,symbol in [('mute','×'),('mute','×'),('unmute','○'),('unmute','○')]:
            result=self.osd('mic',action)
            self.assertEqual(result.returncode,0,result.stderr)
            self.assertEqual(result.stdout.strip(),symbol)
        writes=[args[-1] for name,args in json.loads(self.state.read_text())['log']
                if name=='wpctl' and args[0]=='set-mute']
        self.assertEqual(writes,['1','1','0','0'])

    def test_f9_and_f10_bind_explicit_mute_and_unmute(self):
        import xml.etree.ElementTree as ET
        root=ET.parse(SCRIPT.parents[1]/'openbox/rc.xml').getroot()
        ns={'o':'http://openbox.org/3.4/rc'}
        commands={x.attrib['key']: x.find('.//o:command',ns).text
                  for x in root.findall('.//o:keybind',ns) if x.find('.//o:command',ns) is not None}
        self.assertEqual(commands['F9'],'~/bin/zenbook-osd mic mute')
        self.assertEqual(commands['F10'],'~/bin/zenbook-f10')
        self.assertIn('mic unmute',SCRIPT.with_name('zenbook-f10').read_text())

    def test_screen_steps(self):
        self.assertEqual(self.osd("screen", "status").stdout.strip(), "40")
        self.assertEqual(self.osd("screen", "up").stdout.strip(), "45")
        self.assertEqual(self.osd("screen", "down").stdout.strip(), "40")

    def test_keyboard_levels(self):
        self.assertEqual(self.osd("keyboard", "status").stdout.strip(), "×")
        for level in ("1", "2", "3", "3"):
            self.assertEqual(self.osd("keyboard", "up").stdout.strip(), level)
        self.assertEqual(self.osd("keyboard", "down").stdout.strip(), "2")

    def test_invalid_action_never_changes_device(self):
        before = json.loads(self.state.read_text())
        self.assertNotEqual(self.osd("volume", "delete").returncode, 0)
        self.assertNotEqual(self.osd("mic", "up").returncode, 0)
        self.assertNotEqual(self.osd("screen", "toggle").returncode, 0)
        self.assertEqual(before, json.loads(self.state.read_text()))

    def test_stack_tag_replaces_previous_notification(self):
        self.osd("volume", "up")
        entries = json.loads(self.state.read_text())["log"]
        args = [args for name, args in entries if name == "notify-send"][-1]
        self.assertIn("string:x-dunst-stack-tag:zenbook-hardware", args)
        self.assertEqual(args[-1], "100")

if __name__ == "__main__":
    unittest.main(verbosity=2)
