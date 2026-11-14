#!/usr/bin/env python3
"""Credential-directory layout migration preserves content and native identity."""
import importlib.util
from pathlib import Path
import tempfile
import unittest
ROOT=Path(__file__).resolve().parents[1]
s=importlib.util.spec_from_file_location('layout',ROOT/'scripts/relocate-development-home.py')
m=importlib.util.module_from_spec(s);s.loader.exec_module(m)
class Layout(unittest.TestCase):
    def test_fresh_install_creates_private_native_directories(self):
        with tempfile.TemporaryDirectory() as temp:
            home=Path(temp);m.relocate(home)
            for name in m.NAMES:
                if name!='.claude.json':
                    self.assertTrue((home/name).is_symlink())
                    self.assertTrue((home/name).is_dir())
            self.assertEqual((home/'projects/.tools').stat().st_mode&0o777,0o700)
    def test_existing_open_file_and_inode_survive_atomic_move(self):
        with tempfile.TemporaryDirectory() as temp:
            home=Path(temp);old=home/'.codex';old.mkdir();file=old/'fixture';file.write_text('native state')
            inode=file.stat().st_ino
            with file.open() as stream:
                m.relocate(home)
                self.assertEqual(stream.read(),'native state')
            self.assertEqual(file.stat().st_ino,inode)
            self.assertEqual(file.read_text(),'native state')
    def test_foreign_alias_is_not_repointed(self):
        with tempfile.TemporaryDirectory() as temp:
            home=Path(temp);foreign=home/'foreign';foreign.mkdir();(home/'.codex').symlink_to(foreign)
            with self.assertRaises(RuntimeError):m.relocate(home)
            self.assertEqual((home/'.codex').resolve(),foreign)
    def test_moved_ai_project_repairs_the_known_old_skill_alias(self):
        with tempfile.TemporaryDirectory() as temp:
            home=Path(temp);target=home/'projects/ai/ai-thinking/skills/objective-evaluation'
            target.mkdir(parents=True);(target/'SKILL.md').write_text('fixture skill')
            link=home/'.agents/skills/objective-evaluation';link.parent.mkdir(parents=True)
            link.symlink_to(home/'projects/ai-thinking/skills/objective-evaluation')
            m.relocate(home)
            self.assertEqual(link.resolve(),target)
if __name__=='__main__':unittest.main(verbosity=2)
