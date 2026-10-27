"""Native Python child under the actual Vault-stage environment, in a temp home."""
from pathlib import Path
import subprocess
import tempfile
import unittest

from test_installer_contract import ROOT, shell


class VaultBytecode(unittest.TestCase):
    def test_runtime_imports_leave_reviewed_tree_clean_and_keep_native_exit(self):
        for status in (0, 47):
            with self.subTest(status=status), tempfile.TemporaryDirectory(prefix='vault-bytecode-') as temporary:
                home = Path(temporary)
                repo = home / 'projects/vault'
                scripts = repo / 'scripts'
                scripts.mkdir(parents=True)
                (scripts / 'helper.py').write_text('VALUE = "public fixture"\n')
                (scripts / 'bootstrap.sh').write_text(f'''#!/bin/bash
set -e
cd -- "$(dirname -- "$0")"
python3 -c 'import helper'
[[ $VAULT_CREDENTIALS_DIR == "$HOME/private-input" ]]
exit {status}
''')
                for args in [('init', '-q'), ('add', '.'),
                             ('-c', 'user.name=Fixture', '-c', 'user.email=fixture@example.test',
                              '-c', 'commit.gpgsign=false', 'commit', '-qm', 'Public fixture')]:
                    subprocess.run(['git', '-C', str(repo), *args], check=True, capture_output=True)
                result = shell(f'''source {str(ROOT / 'scripts/installer/vault.sh')!r}
HOME={temporary!r}
ARCH_BLUEPRINT_CREDENTIALS_DIR="$HOME/private-input"
vault_stage tailnet
''', env={'PYTHONDONTWRITEBYTECODE': ''})
                self.assertEqual(result.returncode, status, result.stderr)
                self.assertFalse((scripts / '__pycache__').exists())
                self.assertEqual(subprocess.check_output(['git', '-C', str(repo), 'status', '--porcelain']), b'')


if __name__ == '__main__':
    unittest.main()
