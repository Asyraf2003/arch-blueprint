#!/usr/bin/env python3
"""Non-destructive installer contract tests. Never needs root or a real block device."""
import pathlib
import subprocess
import unittest
import xml.etree.ElementTree as ET

ROOT = pathlib.Path(__file__).resolve().parents[1]


class InstallerContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.iso = (ROOT / 'install').read_text()
        cls.target = (ROOT / 'scripts/installer/target.sh').read_text()
        cls.post = (ROOT / 'scripts/installer/postboot.sh').read_text()

    def test_shell_files_parse(self):
        for file in ('install', 'scripts/installer/target.sh', 'scripts/installer/postboot.sh'):
            with self.subTest(file=file):
                subprocess.run(['bash', '-n', str(ROOT / file)], check=True)

    def test_non_arch_check_and_plan_fail_closed(self):
        if pathlib.Path('/run/archiso').exists():
            self.skipTest('This test is intended for the non-Arch CI environment')
        for mode in ('check', 'plan'):
            with self.subTest(mode=mode):
                p = subprocess.run(['bash', str(ROOT / 'install'), mode],
                                   text=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
                self.assertNotEqual(p.returncode, 0)
                self.assertIn('ARCH_INSTALL=FAIL:', p.stderr)

    def test_disk_erase_guard_order(self):
        first = self.iso.index('install_live() {') if 'install_live() {' in self.iso else self.iso.index('install_live() {')
        flow = self.iso[first:self.iso.index('mode=${1:-apply}')]
        for key in ('check', 'resolve_packages', 'select_disk', 'sgdisk --zap-all',
                    'cryptsetup luksFormat', 'pacstrap -K'):
            self.assertIn(key, flow)
        self.assertLess(flow.index('select_disk'), flow.index('sgdisk --zap-all'))
        self.assertLess(flow.index('resolve_packages'), flow.index('select_disk'))
        self.assertIn('[[ $answer == "ERASE $DISK" ]]', self.iso)
        self.assertIn('[[ $(lsblk -dnro TRAN "$DISK") != usb ]]', self.iso)
        self.assertIn('Selected disk contains mounted partitions', self.iso)
        self.assertIn('Selected disk contains active swap', self.iso)
        self.assertIn('Active storage mapping', self.iso)

    def test_target_trust_and_luks_proofs(self):
        self.assertIn('rd.luks.name=', self.target)
        self.assertIn('default_uki=', self.target)
        self.assertIn('sbctl enroll-keys -m -f', self.target)
        self.assertIn('efibootmgr -c', self.target)
        self.assertIn('passwd root', self.target)
        self.assertIn('passwd asyraf', self.target)
        self.assertIn('passwd guest', self.target)
        self.assertIn('FIRST_BOOT=REQUIRED', self.target)

    def test_guest_openbox_syntax_and_only_two_launchers(self):
        # Validate the exact XML heredoc that postboot will deploy.
        start = "sudo tee /home/guest/.config/openbox/rc.xml >/dev/null <<'XML'\n"
        xml = self.post.split(start, 1)[1].split('\nXML\n', 1)[0]
        root = ET.fromstring(xml)
        ns = '{http://openbox.org/3.4/rc}'
        self.assertEqual(root.tag, ns + 'openbox_config')
        commands = [x.text for x in root.iter(ns + 'command')]
        self.assertEqual(commands, ['brave', 'thunar'])
        self.assertIn('Guest cannot be an administrator', self.target)
        self.assertIn('GUEST_NOSUDO', self.post)

    def test_proof_needs_post_enrollment_reboot(self):
        self.assertIn('tpm-enrollment-boot-id', self.post)
        self.assertIn('TPM_REBOOTED', self.post)
        self.assertIn('bin_payloads_match', self.post)
        self.assertIn('REPORT_FAIL=', self.post)
        self.assertIn('REPORT_PENDING=', self.post)
        self.assertIn('ARCH_BLUEPRINT=NOT_YET_100_PERCENT_VERIFIED', self.post)
        self.assertIn('REPORT_FILE=', self.post)


if __name__ == '__main__':
    unittest.main()
