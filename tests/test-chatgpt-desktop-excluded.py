#!/usr/bin/env python3
"""Zenbook desktop ChatGPT retirement contract (no runtime mutations)."""
import subprocess
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
HOST = ROOT / "desired/host/zenbook"


class ChatGPTDesktopExcludedTests(unittest.TestCase):
    def test_package_intent_excludes_both_desktop_providers(self):
        native = (HOST / "packages/native.txt").read_text().splitlines()
        foreign = (HOST / "packages/foreign.txt").read_text().splitlines()
        # This exclusion contract must allow unrelated approved capabilities.
        for names in (native, foreign):
            self.assertNotIn("chatgpt-bin", names)
            self.assertNotIn("chatgpt-desktop", names)
        self.assertFalse((HOST / "packages/openai.txt").exists())

    def test_no_chatgpt_openbox_binding(self):
        root = ET.parse(HOST / "openbox/rc.xml").getroot()
        ns = {"ob": "http://openbox.org/3.4/rc"}
        keys = {}
        for node in root.findall(".//ob:keybind", ns):
            actions = node.findall("./ob:action/ob:command", ns)
            keys[node.attrib["key"]] = [a.text.strip() for a in actions if a.text]
        self.assertNotIn("W-g", keys)
        self.assertNotIn("W-S-0xC9", keys)
        self.assertFalse(any("chatgpt" in command.lower()
                             for commands in keys.values() for command in commands))
        self.assertIn("W-b", keys)
        self.assertIn("W-c", keys)

    def test_helpme_reflects_retirement(self):
        helpme = (HOST / "bin/helpme").read_text()
        self.assertNotIn("SUPER + G", helpme)
        self.assertIn("ChatGPT Web + Codex CLI", helpme)

    def test_no_reinstall_script(self):
        self.assertFalse((ROOT / "scripts/migrate-chatgpt-official-arch.sh").exists())

    def test_retirement_is_bash_valid_and_nonrecursive(self):
        script = ROOT / "scripts/retire-chatgpt-desktop.sh"
        subprocess.run(["bash", "-n", str(script)], check=True)
        data = script.read_text()
        self.assertIn("sudo pacman -R --", data)
        self.assertIn("chatgpt-bin chatgpt-desktop", data)
        self.assertIn("pilot_apply openbox-rcxml", data)
        self.assertIn("pilot_apply helpme", data)
        self.assertIn("CHATGPT_DESKTOP_RETIRE=PASS", data)
        self.assertNotIn("pacman -Rns", data)
        self.assertNotIn("curl ", data)
        self.assertNotIn("rm -rf", data)
        self.assertNotIn("sudo pacman -Sy", data)

    def test_incident_preserved_but_marked_historical(self):
        report = (ROOT / "docs/29-chatgpt-official-arch.md").read_text()
        self.assertIn("RETIRED / HISTORICAL RECORD", report)
        self.assertIn("Do not execute", report)
        self.assertIn("ChatGPT Web and Codex CLI", report)


if __name__ == "__main__":
    unittest.main(verbosity=2)
