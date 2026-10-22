#!/usr/bin/env python3
"""Translate the private repository's explicit project map into local inputs."""
import json
import os
from pathlib import Path, PurePosixPath
import re
import sys
import tempfile

REPOSITORY = re.compile(r'[A-Za-z0-9][A-Za-z0-9_.-]*/[A-Za-z0-9][A-Za-z0-9_.-]*')
PRIVATE_SOURCES = {'Asyraf2003/arch-credentials', 'Asyraf2003/vault'}


def relative(value):
    return (isinstance(value, str) and bool(value) and not value.startswith('/')
            and all(part not in ('', '.', '..') for part in value.split('/')))


def compile_inputs(source):
    data = json.loads(Path(source).read_text())
    if (not isinstance(data, dict) or set(data) != {'schema', 'selection_complete', 'projects'}
            or data['schema'] != 1 or data['selection_complete'] is not True
            or not isinstance(data['projects'], list)):
        raise ValueError('project selection is incomplete or malformed')
    names, maps = [], []
    for project in data['projects']:
        if not isinstance(project, dict) or set(project) != {'repository', 'private_files'}:
            raise ValueError('invalid project entry')
        name = project['repository']
        if not isinstance(name, str) or not REPOSITORY.fullmatch(name) or any(x in ('.', '..') for x in name.split('/')):
            raise ValueError('invalid project identity')
        if name in names:
            raise ValueError('duplicate project identity')
        if any(existing.split('/')[1].lower() == name.split('/')[1].lower() for existing in names):
            raise ValueError('project checkout names collide')
        names.append(name)
        files = project['private_files']
        if not isinstance(files, list):
            raise ValueError('private_files must be a list')
        for item in files:
            if not isinstance(item, dict) or set(item) != {'source_repository', 'source_path', 'destination'}:
                raise ValueError('invalid private file mapping')
            repo, path, destination = item['source_repository'], item['source_path'], item['destination']
            if (not isinstance(repo, str) or not REPOSITORY.fullmatch(repo)
                    or repo not in PRIVATE_SOURCES or not relative(path)
                    or not relative(destination)):
                raise ValueError('private files must come from one of the two recovery repositories')
            target = PurePosixPath(destination).parts
            if len(target) < 3 or target[:2] != ('projects', name.split('/')[1]):
                raise ValueError('private destination must be inside its selected project')
            maps.append((repo, path, destination))
    if len({entry[2] for entry in maps}) != len(maps):
        raise ValueError('duplicate private destination')
    return names, maps


def write_private(path, content):
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd, name = tempfile.mkstemp(prefix='.project-input-', dir=path.parent)
    try:
        os.fchmod(fd, 0o600)
        with os.fdopen(fd, 'w') as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name, path)
    finally:
        if os.path.exists(name):
            os.unlink(name)


def apply(source, destination):
    names, maps = compile_inputs(source)
    root = Path(destination)
    write_private(root / 'projects.list', '# selection-complete: true\n' + ''.join(n + '\n' for n in names))
    write_private(root / 'private-recovery.tsv', '# source-repository<TAB>source-path<TAB>projects/target/path\n'
                  + ''.join('\t'.join(entry) + '\n' for entry in maps))


if __name__ == '__main__':
    try:
        if len(sys.argv) != 3:
            raise ValueError()
        apply(sys.argv[1], sys.argv[2])
        print('PROJECT_INPUTS=PASS')
    except (OSError, ValueError, TypeError, KeyError):
        print('PROJECT_INPUTS=FAIL: check the private project selection and mappings', file=sys.stderr)
        sys.exit(1)
