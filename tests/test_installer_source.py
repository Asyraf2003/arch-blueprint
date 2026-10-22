"""Only the new source-description/assembly boundary; no target mutation."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]


class SourceContract(unittest.TestCase):
    def invoke(self, args):
        with tempfile.TemporaryDirectory(prefix='installer-description-') as folder:
            folder = Path(folder)
            marker = folder / 'provider-called'
            for name in ('sudo', 'pacman', 'systemctl', 'sgdisk', 'cryptsetup', 'mkfs.ext4', 'mkfs.fat', 'mount', 'lsblk'):
                p = folder / name
                p.write_text('#!/bin/sh\nprintf CALLED >> "' + str(marker) + '"\nexit 93\n')
                p.chmod(0o755)
            env = {**os.environ, 'PATH': str(folder) + ':' + os.environ['PATH']}
            result = subprocess.run(['bash', str(ROOT / 'install'), *args], env=env,
                                    capture_output=True, text=True)
            self.assertFalse(marker.exists(), 'source interface invoked a target provider')
            return result

    def test_description_is_machine_readable_without_target_probes(self):
        result = self.invoke(['describe'])
        self.assertEqual(result.returncode, 0, result.stderr)
        data = json.loads(result.stdout)
        self.assertEqual(data['kind'], 'arch-blueprint-installer')
        self.assertEqual(data['implementation'], 'one-command-clean-installer')
        self.assertEqual(data['failure_policy'], 'continue-independent-and-summarize')
        self.assertFalse(data['workstation_proven'])
        self.assertTrue(data['foundation_connected'])
        self.assertTrue(data['packages_connected'])
        self.assertTrue(data['files_connected'])
        self.assertNotIn('fresh-file-materialization', data['assembly_pending'])
        self.assertTrue(data['services_connected'])
        self.assertTrue(data['providers_connected'])
        self.assertTrue(data['projects_connected'])
        self.assertTrue(data['vault_connected'])
        self.assertNotIn('two-repository-vault-recovery', data['assembly_pending'])
        self.assertNotIn('native-services', data['assembly_pending'])
        self.assertNotIn('native-aur-local-packages', data['assembly_pending'])
        self.assertNotIn('iso-boot-resume', data['assembly_pending'])
        self.assertNotIn('independent-phase-report', data['assembly_pending'])
        self.assertNotIn('target-identity-inputs', data['assembly_pending'])
        self.assertTrue(data['assembly_pending'])
        self.assertRegex(data['revision'], '^[a-f0-9]{40}$')

    def test_unfinished_assembly_never_dispatches_old_mutating_modes(self):
        for args in ([], ['install'], ['apply'], ['resume'], ['verify'], ['verify', '--accept']):
            with self.subTest(args=args):
                result = self.invoke(args)
                self.assertEqual(result.returncode, 2)
                self.assertIn('assembly pending', result.stderr)

    def test_description_rejects_extra_arguments(self):
        self.assertEqual(self.invoke(['describe', 'anything']).returncode, 64)


if __name__ == '__main__':
    unittest.main()
