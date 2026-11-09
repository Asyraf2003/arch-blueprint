#!/usr/bin/env python3
"""Static Openbox regression: no Copilot keychain trapping ESC or other keys."""
from pathlib import Path
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
RC = ROOT / "desired/host/zenbook/openbox/rc.xml"
NS = "{http://openbox.org/3.4/rc}"
EXPECTED = {
    "c": "kamera", "a": "audio", "t": "teks", "w": "wallpaper",
    "b": "bluetooth", "r": "baca", "g": "sync", "h": "hp",
    "j": "hotspot", "m": "malam", "s": "server",
    "k": "kbd", "f": "fokus", "v": "vpn",
}


class CopilotOpenboxTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.doc = ET.parse(RC).getroot()
        cls.keyboard = cls.doc.find(f".//{NS}keyboard")
        assert cls.keyboard is not None
        cls.keys = list(cls.keyboard.findall(f"./{NS}keybind"))

    def test_keychain_not_present(self):
        keys = {node.attrib.get("key") for node in self.keys}
        self.assertNotIn("W-S-0xc9", keys)
        self.assertNotIn("W-0xc9", keys)
        for node in self.keys:
            self.assertEqual(node.findall(f"./{NS}keybind"), [])
        self.assertNotIn('BreakChroot', RC.read_text())

    def test_copilot_letters_are_direct_and_unique(self):
        keys = {}
        for node in self.keys:
            key = node.attrib.get("key")
            if key and key.startswith("W-S-Mod3-"):
                keys.setdefault(key, []).append(node)
        self.assertEqual(set(keys), {"W-S-Mod3-" + letter for letter in EXPECTED})
        for letter, command in EXPECTED.items():
            with self.subTest(letter=letter):
                nodes = keys["W-S-Mod3-" + letter]
                self.assertEqual(len(nodes), 1)
                actions = nodes[0].findall(f"./{NS}action/{NS}command")
                self.assertEqual([action.text for action in actions],
                                 ["~/bin/zenbook-shortcut " + command])

    def test_super_observer_preserved(self):
        nodes = [node for node in self.keys if node.attrib.get("key") ==
                 "Super_L W-Super_L Super_R W-Super_R"]
        self.assertEqual(len(nodes), 1)
        actions = nodes[0].findall(f"./{NS}action/{NS}command")
        self.assertEqual([a.text for a in actions],
                         ["~/bin/zenbook-shortcut _super"])


if __name__ == "__main__":
    unittest.main()
