"""Private project selection fixture; real repository names stay out of tests."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location('project_inputs', ROOT / 'scripts/installer/project_inputs.py')
project_inputs = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(project_inputs)


class ProjectInputFixture(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='installer-project-input-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.source = self.root / 'projects.json'
        self.destination = self.root / 'config'

    def write(self, data):
        self.source.write_text(json.dumps(data))

    def test_incomplete_selection_never_becomes_an_empty_success(self):
        self.write({'schema': 1, 'selection_complete': False, 'projects': []})
        with self.assertRaises(ValueError):
            project_inputs.apply(self.source, self.destination)
        self.assertFalse(self.destination.exists())

    def test_explicit_empty_selection_is_a_complete_fixture(self):
        self.write({'schema': 1, 'selection_complete': True, 'projects': []})
        project_inputs.apply(self.source, self.destination)
        self.assertEqual((self.destination / 'projects.list').read_text(), '# selection-complete: true\n')
        self.assertEqual((self.destination / 'private-recovery.tsv').read_text().splitlines()[0],
                         '# source-repository<TAB>source-path<TAB>projects/target/path')
        self.assertEqual((self.destination / 'projects.list').stat().st_mode & 0o777, 0o600)

    def test_maps_are_compiled_from_private_repo_and_bounded_to_selected_project(self):
        self.write({'schema': 1, 'selection_complete': True, 'projects': [{
            'repository': 'owner/app', 'private_files': [{
                'source_repository': 'Asyraf2003/arch-credentials', 'source_path': 'envs/app.env',
                'destination': 'projects/app/.env',
            }],
        }]})
        project_inputs.apply(self.source, self.destination)
        self.assertEqual((self.destination / 'projects.list').read_text(),
                         '# selection-complete: true\nowner/app\n')
        self.assertEqual((self.destination / 'private-recovery.tsv').read_text().splitlines()[1],
                         'Asyraf2003/arch-credentials\tenvs/app.env\tprojects/app/.env')

    def test_traversal_and_unselected_destinations_are_rejected(self):
        for path, destination in (('../secret', 'projects/app/.env'),
                                  ('secret.env', 'projects/other/.env'),
                                  ('secret.env', 'projects/app/../.env')):
            with self.subTest(path=path, destination=destination):
                self.write({'schema': 1, 'selection_complete': True, 'projects': [{
                    'repository': 'owner/app', 'private_files': [{
                        'source_repository': 'Asyraf2003/arch-credentials', 'source_path': path,
                        'destination': destination,
                    }],
                }]})
                with self.assertRaises(ValueError):
                    project_inputs.compile_inputs(self.source)

    def test_private_file_sources_are_confined_to_the_two_recovery_repositories(self):
        self.write({'schema': 1, 'selection_complete': True, 'projects': [{
            'repository': 'owner/app', 'private_files': [{
                'source_repository': 'owner/other-private-repo', 'source_path': 'app.env',
                'destination': 'projects/app/.env',
            }],
        }]})
        with self.assertRaises(ValueError):
            project_inputs.compile_inputs(self.source)


if __name__ == '__main__':
    unittest.main()
