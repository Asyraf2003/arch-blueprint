"""Typed package ownership, native protocol and independent failure contracts."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from test_installer_contract import ROOT, module, post, shell

packages = module('packages')


class TypedPackages(unittest.TestCase):
    def test_declared_owners_and_howdy_dependency_order(self):
        data = packages.plan()
        self.assertEqual(len(data['native']), 146)
        self.assertEqual(len(data['aur']), 5)
        self.assertEqual(set(data['local']), set(packages.LOCAL))
        self.assertEqual(data['aur'][0], 'python-dlib')
        self.assertEqual(data['aur'][-1], 'howdy-git')
        self.assertFalse(set(data['aur']) & set(data['local']))

    def test_invalid_duplicate_and_ambiguous_owners_fail_before_providers(self):
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            base = root / 'desired/host/zenbook/packages'
            base.mkdir(parents=True)
            (base / 'native.txt').write_text('base\n')
            for foreign in ['yay\nyay\n', 'yay\nbase\n', 'yay\nunknown-blueprint\n',
                            'yay\nhowdy-git\n', 'yay\n--overwrite\n', 'yay\na-b\na_b\n']:
                (base / 'foreign.txt').write_text(foreign)
                with self.subTest(foreign=foreign), self.assertRaises(ValueError):
                    packages.plan(root)

    def failure(self, phase):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            result = shell(post(f'''STATE={str(state)!r}
package_native() {{ echo native >> "$STATE/calls"; }}
package_yay() {{ echo yay >> "$STATE/calls"; }}
package_aur() {{ echo "$1" >> "$STATE/calls"; }}
package_local() {{ echo "$1" >> "$STATE/calls"; }}
package_kernel() {{ echo kernel >> "$STATE/calls"; }}
{phase}
packages_resume
'''))
            data = json.loads((state / 'installation-report.json').read_text())
            return result, {p['name']: p for p in data['phases']}, (state / 'calls').read_text(), data

    def test_failed_yay_blocks_aur_but_all_local_recipes_and_kernel_continue(self):
        result, phases, called, data = self.failure('package_yay() { echo yay >> "$STATE/calls"; return 47; }')
        self.assertEqual(result.returncode, 47, result.stderr)
        for name in packages.LOCAL:
            self.assertIn(name, called)
        self.assertIn('kernel', called)
        self.assertNotIn('brave-bin', called)
        self.assertEqual(phases['PROVISIONING_package_aur_python_dlib']['status'], 'BLOCKED')
        self.assertEqual(data['final'], 'FAILED')
        self.assertIn('Welcome to Arch Frankenstein', result.stdout)

    def test_dlib_failure_blocks_howdy_but_other_aur_and_local_jobs_continue(self):
        result, phases, called, _ = self.failure('package_aur() { echo "$1" >> "$STATE/calls"; [[ $1 != python-dlib ]]; }')
        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertEqual(phases['PROVISIONING_package_aur_howdy_git']['status'], 'BLOCKED')
        self.assertNotIn('howdy-git', called)
        for name in ['brave-bin', 'debtap', 'pamtester', *packages.LOCAL]:
            self.assertIn(name, called)

    def test_native_failure_blocks_package_dependents_and_retains_partial_report(self):
        result, phases, called, _ = self.failure('package_native() { echo native >> "$STATE/calls"; return 48; }')
        self.assertEqual(result.returncode, 48, result.stderr)
        self.assertEqual(called.strip(), 'native')
        self.assertEqual(phases['PROVISIONING_package_kernel']['status'], 'BLOCKED')
        self.assertEqual(phases['PROVISIONING_workstation']['status'], 'BLOCKED')

    def test_success_remains_partial_without_downstream_workstation_assembly(self):
        result, phases, _, data = self.failure('')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn('PACKAGES=PASS; WORKSTATION=NOT_PROVEN', result.stdout)
        self.assertEqual(phases['PROVISIONING_packages']['status'], 'PASS')
        self.assertEqual(data['final'], 'PARTIAL')

    def test_interrupt_does_not_run_later_package_jobs(self):
        result, _, called, _ = self.failure('package_yay() { return 130; }')
        self.assertEqual(result.returncode, 130, result.stderr)
        self.assertNotIn('qrcp', called)

    def test_local_makepkg_refuses_root_before_native_commands(self):
        with patch.object(packages.os, 'geteuid', return_value=0), patch.object(packages, 'run') as native:
            with self.assertRaises(ValueError):
                packages.local_package('qrcp-blueprint', Path('/unused'))
            native.assert_not_called()

    def test_local_artifact_install_receipt_reuse_and_changed_recipe(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            recipe = state / 'repo/desired/host/zenbook/transfer/package'
            recipe.mkdir(parents=True)
            (recipe / 'PKGBUILD').write_text('pkgname=qrcp-blueprint\n')
            (recipe / 'fix.patch').write_text('accepted patch\n')
            manifest = state / 'repo/desired/host/zenbook/packages'
            manifest.mkdir()
            (manifest / 'native.txt').write_text('base\n')
            (manifest / 'foreign.txt').write_text('yay\nqrcp-blueprint\n')
            calls = []

            def run(args, **kwargs):
                calls.append(args)
                if args[0] == 'makepkg':
                    build = Path(kwargs['cwd'])
                    (build / 'qrcp.pkg.tar.zst').write_bytes(b'valid native artifact')
                return subprocess.CompletedProcess(args, 0)

            def output(args, **kwargs):
                if args == ['makepkg', '--packagelist']:
                    return str(Path(kwargs['cwd']) / 'qrcp.pkg.tar.zst')
                if args[:2] == ['pacman', '-Qp']:
                    return 'qrcp-blueprint 0.11.7-2'
                if args[0] == 'git':
                    return 'a' * 40
                raise AssertionError(args)

            with patch.object(packages.os, 'geteuid', return_value=2401), \
                    patch.object(packages, 'run', side_effect=run), \
                    patch.object(packages, 'output', side_effect=output), \
                    patch.object(packages, 'installed', return_value='0.11.7-2'), \
                    patch.object(packages, 'smoke'):
                packages.local_package('qrcp-blueprint', state, state / 'repo')
                receipt = json.loads((state / 'packages/qrcp-blueprint/installed.json').read_text())
                self.assertEqual(receipt['source_revision'], 'a' * 40)
                self.assertTrue(Path(receipt['artifact']).is_file())
                install = next(args for args in calls if args[:3] == ['sudo', 'pacman', '-U'])
                self.assertNotIn('--needed', install, 'same-version ABI rebuild must reinstall')
                calls.clear()
                packages.local_package('qrcp-blueprint', state, state / 'repo')
                self.assertEqual(calls, [], 'verified receipt must not rebuild or reinstall')
                (recipe / 'fix.patch').write_text('new accepted patch\n')
                packages.local_package('qrcp-blueprint', state, state / 'repo')
                new = json.loads((state / 'packages/qrcp-blueprint/installed.json').read_text())
                self.assertNotEqual(receipt['recipe_sha256'], new['recipe_sha256'])
                self.assertTrue(Path(receipt['artifact']).is_file(), 'previous artifact must remain')
                previous = (state / 'packages/qrcp-blueprint/installed.json').read_bytes()
                (recipe / 'fix.patch').write_text('another reviewed patch\n')
                def install_failure(args, **kwargs):
                    if args[:3] == ['sudo', 'pacman', '-U']:
                        raise subprocess.CalledProcessError(39, args)
                    return run(args, **kwargs)
                with patch.object(packages, 'run', side_effect=install_failure):
                    with self.assertRaises(subprocess.CalledProcessError):
                        packages.local_package('qrcp-blueprint', state, state / 'repo')
                self.assertEqual((state / 'packages/qrcp-blueprint/installed.json').read_bytes(), previous)
                self.assertEqual(len(list((state / 'packages/qrcp-blueprint').glob('*/build-*/*.pkg.tar.zst'))), 3)

    def test_aur_receipt_retains_native_artifact_and_upstream_recipe_identity(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            checkout = state / 'packages/yay/source'
            (checkout / '.git').mkdir(parents=True)
            (checkout / 'PKGBUILD').write_text('reviewed AUR recipe')
            artifact = checkout / 'yay.pkg.tar.zst'
            artifact.write_bytes(b'native package archive')
            def output(args, **kwargs):
                return 'yay 12.5-1' if args[0] == 'pacman' else 'b' * 40
            with patch.object(packages, 'aur_evidence', return_value={'name': 'yay', 'kind': 'aur', 'version': '12.5-1'}), \
                    patch.object(packages, 'output', side_effect=output):
                packages.record_aur('yay', state)
            data = json.loads((state / 'packages/yay/installed.json').read_text())
            self.assertEqual(data['aur_revision'], 'b' * 40)
            self.assertEqual(data['pkgbuild_sha256'], packages.digest(checkout / 'PKGBUILD'))
            self.assertEqual(Path(data['artifact']).read_bytes(), artifact.read_bytes())
            self.assertNotEqual(Path(data['artifact']), artifact)

    def test_aur_abi_change_and_import_failure_invalidate_resume_receipt(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            receipt = state / 'packages/python-dlib/installed.json'
            packages.save(receipt, {'name': 'python-dlib', 'kind': 'aur', 'version': '20-1', 'python_abi': 'old'})
            with patch.object(packages, 'aur_evidence', return_value={'name': 'python-dlib', 'kind': 'aur', 'version': '20-1', 'python_abi': 'new'}):
                self.assertFalse(packages.aur_ready('python-dlib', state))
            with patch.object(packages, 'aur_evidence', side_effect=subprocess.CalledProcessError(1, ['import'])):
                self.assertFalse(packages.aur_ready('python-dlib', state))

    def test_dlib_cpu_option_uses_reviewed_aur_recipe_without_dependency_bypass(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            source = state / 'packages/python-dlib/source'
            source.mkdir(parents=True)
            (source / 'PKGBUILD').write_text('\n_build_cpu=1\n_build_cuda=1\nsha256sums=(expected)\n')
            def output(args, **kwargs):
                if args[-3:] == ['get-url', 'origin'] or args[-3:] == ['remote', 'get-url', 'origin']:
                    return 'https://aur.archlinux.org/python-dlib.git'
                if args[-2:] == ['rev-parse', 'HEAD']:
                    return packages.DLIB_AUR_REVISION
                return ''
            with patch.object(packages.os, 'geteuid', return_value=2401), \
                    patch.object(packages, 'output', side_effect=output), \
                    patch.object(packages, 'run') as native, patch.object(packages, 'record_aur'):
                packages.cpu_dlib(state)
                build = Path(native.call_args.kwargs['cwd'])
                self.assertIn('_build_cuda=0', (build / 'PKGBUILD').read_text())
                self.assertIn('sha256sums=(expected)', (build / 'PKGBUILD').read_text())
                self.assertIn('_build_cuda=1', (source / 'PKGBUILD').read_text())
                self.assertEqual(native.call_args.args[0], ['makepkg', '--syncdeps', '--install', '--noconfirm'])


if __name__ == '__main__':
    unittest.main()
