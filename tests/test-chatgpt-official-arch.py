#!/usr/bin/env python3
"""Read-only official ChatGPT Arch package/shortcut contract tests."""
from pathlib import Path
import subprocess
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
HOST = ROOT / "desired/host/zenbook"


class OfficialChatGPTContractTests(unittest.TestCase):
    def test_aur_removed_and_provider_intent_separate(self):
        foreign = (HOST / "packages/foreign.txt").read_text().splitlines()
        vendor = (HOST / "packages/openai.txt").read_text().splitlines()
        native = (HOST / "packages/native.txt").read_text().splitlines()
        self.assertEqual(len(foreign), 6)
        self.assertNotIn("chatgpt-desktop", foreign)
        self.assertEqual(vendor, ["chatgpt"])
        self.assertNotIn("chatgpt", native)

    def test_super_g_and_original_key_use_secure_launch(self):
        root = ET.parse(HOST / "openbox/rc.xml").getroot()
        ns = {"ob": "http://openbox.org/3.4/rc"}
        found = {}
        for node in root.findall(".//ob:keybind", ns):
            key = node.attrib["key"]
            if key in ("W-g", "W-S-0xC9"):
                actions = node.findall("./ob:action/ob:command", ns)
                found[key] = [action.text.strip() for action in actions]
        self.assertEqual(set(found), {"W-g", "W-S-0xC9"})
        for values in found.values():
            self.assertEqual(values, ["/home/asyraf/.local/bin/secure-launch chatgpt"])

    def test_existing_gate_resolves_official_launcher(self):
        secure = (HOST / "bin/secure-launch").read_text()
        self.assertIn("chatgpt)", secure)
        self.assertIn("cmd=(/usr/bin/chatgpt)", secure)
        self.assertIn("pamtester browser-auth", secure)
        self.assertIn("pamtester system-auth", secure)

    def test_helpme_documents_hotkey_and_provider(self):
        helpme = (HOST / "bin/helpme").read_text()
        self.assertIn("SUPER + G", helpme)
        self.assertIn("secure-launch", helpme)
        self.assertIn("repository OpenAI", helpme)

    def test_migration_is_bash_valid_and_ordered(self):
        script = ROOT / "scripts/migrate-chatgpt-official-arch.sh"
        subprocess.run(["bash", "-n", str(script)], check=True)
        value = script.read_text()
        self.assertIn("https://persistent.oaistatic.com/codex-app-prod/linux/install-arch.sh", value)
        self.assertLess(value.index('bash -n "$installer"'),
                        value.index("sudo pacman -R chatgpt-desktop"))
        self.assertIn("sudo bash \"$installer\"", value)
        self.assertNotIn("pacman -Rns", value)
        self.assertIn('pilot_apply openbox-rcxml', value)
        self.assertIn('pilot_apply helpme', value)
        self.assertIn("OFFICIAL_CHATGPT_MIGRATION=PASS", value)

    def test_official_source_and_fresh_install_gap_documented(self):
        docs = (ROOT / "docs/29-chatgpt-official-arch.md").read_text()
        self.assertIn("learn.chatgpt.com/docs/linux/linux-app", docs)
        self.assertIn("signed", docs)
        self.assertIn("installer", docs)
        self.assertIn("GAP", docs)


if __name__ == "__main__":
    unittest.main(verbosity=2)
