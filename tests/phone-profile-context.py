#!/usr/bin/env python3
"""Git metadata normalization; no device, secrets or accepted transport replay."""
import copy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'scripts/installer'))
import recovery_kit as kit


class ProfileContext(unittest.TestCase):
    def setUp(self):
        self.original = {'revisions': {'blueprint': '1' * 40, 'credentials': '2' * 40, 'vault': '3' * 40},
                         'features': ['vault', 'projects'], 'required_owners': ['vault', 'projects']}
        self.policy = {**self.original, 'revisions': [
            {'repository': 'Asyraf2003/arch-blueprint', 'commit': '1' * 40},
            {'repository': 'Asyraf2003/arch-credentials', 'commit': '2' * 40},
            {'repository': 'Asyraf2003/vault', 'commit': '3' * 40}]}

    def test_git_records_match_exact_existing_envelope_without_mutating_policy(self):
        before = copy.deepcopy(self.policy)
        self.assertEqual(kit.profile_context(self.policy), kit.context(self.original))
        self.assertEqual(self.policy, before)

    def test_existing_local_profiles_remain_compatible(self):
        self.assertEqual(kit.profile_context(self.original), kit.context(self.original))

    def test_missing_and_duplicate_repository_refuse(self):
        for records in (self.policy['revisions'][:-1], self.policy['revisions'] + self.policy['revisions'][:1]):
            with self.subTest(count=len(records)), self.assertRaises(kit.KitError):
                kit.profile_context({**self.policy, 'revisions': records})

    def test_unknown_repository_or_non_commit_revision_refuse(self):
        for change in ({'repository': 'Other/unselected'}, {'commit': 'main'}, {'commit': ''}):
            value = copy.deepcopy(self.policy);value['revisions'][0].update(change)
            with self.subTest(change=change), self.assertRaises(kit.KitError):
                kit.profile_context(value)

    def test_unknown_fields_and_malformed_records_refuse(self):
        for record in (None, {'repository': []}, {**self.policy['revisions'][0], 'token': 'DUMMY'}):
            value = copy.deepcopy(self.policy);value['revisions'][0] = record
            with self.subTest(record=record), self.assertRaises(kit.KitError):
                kit.profile_context(value)


if __name__ == '__main__':
    unittest.main(verbosity=2)
