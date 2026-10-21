"""A failed asset owner preserves independent work and final Welcome."""
import json
from pathlib import Path
import tempfile
import unittest

from test_installer_contract import phase_stubs, post, shell


class Owners(unittest.TestCase):
    def test_ocr_failure_still_runs_private_projects_and_final_reporting(self):
        with tempfile.TemporaryDirectory() as temporary:
            state = Path(temporary)
            (state / 'pending').touch()
            result = shell(post(f'''STATE={temporary!r}
{phase_stubs()}
asset_ocr() {{ return 47; }}
finish_handoff() {{ echo FALSE_HANDOFF; }}
install_resume
'''))
            self.assertEqual(result.returncode, 47, result.stderr)
            self.assertIn('github_projects', (state / 'phases').read_text())
            self.assertNotIn('FALSE_HANDOFF', result.stdout)
            self.assertIn('Welcome to Arch Frankenstein', result.stdout)
            report = json.loads((state / 'installation-report.json').read_text())
            self.assertEqual(report['final'], 'FAILED')


if __name__ == '__main__':
    unittest.main()
