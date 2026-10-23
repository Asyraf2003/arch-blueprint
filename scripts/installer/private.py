#!/usr/bin/env python3
"""Explicit private repository/file recovery. Never prints provider bodies or secrets."""
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import stat
import subprocess
import sys
import tempfile

REPOSITORY = re.compile(r'[A-Za-z0-9][A-Za-z0-9_.-]*/[A-Za-z0-9][A-Za-z0-9_.-]*')


def command(*args):
    # Capture stderr as well: GitHub HTTP errors can otherwise disclose a raw body.
    result = subprocess.run(args, stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=False)
    if result.returncode:
        raise ValueError('Private provider operation failed')
    return result.stdout


def repository(value):
    if not REPOSITORY.fullmatch(value) or any(x in ('.', '..') for x in value.split('/')):
        raise ValueError('Invalid repository identity')
    return value


def relative(value):
    path = PurePosixPath(value)
    if not value or path.is_absolute() or any(x in ('', '.', '..') for x in value.split('/')):
        raise ValueError('Unsafe relative path')
    return path


def safe(path):
    if any(p.is_symlink() for p in (path, *path.parents)):
        raise ValueError('Symlink in recovery path')
    return path


def identity(path, name):
    safe(path)
    if not (path / '.git').exists():
        return False
    # A native clone of an empty selected repository has no HEAD yet.
    # Validate the actual worktree/origin without inventing a first commit.
    if command('git', '-C', str(path), 'rev-parse', '--is-inside-work-tree').strip() != b'true':
        return False
    if command('git', '-C', str(path), 'status', '--porcelain', '--untracked-files=no').strip():
        return False
    remote = command('git', '-C', str(path), 'remote', 'get-url', 'origin').decode().strip()
    return remote in (f'https://github.com/{name}', f'https://github.com/{name}.git',
                      f'git@github.com:{name}', f'git@github.com:{name}.git')


def clone(name, path):
    repository(name)
    safe(path)
    if not path.exists():
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        command('gh', 'repo', 'clone', name, str(path))
    if not identity(path, name):
        raise ValueError('Repository collision or wrong origin')


def inputs(home):
    config = home / '.config/arch-blueprint'
    projects = config / 'projects.list'
    maps = config / 'private-recovery.tsv'
    names = []
    project_lines = projects.read_text().splitlines()
    complete = '# selection-complete: true' in project_lines
    for line in project_lines:
        line = line.strip()
        if line and not line.startswith('#'):
            names.append(repository(line))
    if (not complete and not names) or len(names) != len(set(names)):
        raise ValueError('Explicit complete project selection required, without duplicate entries')
    if len({n.split('/')[1].lower() for n in names}) != len(names):
        raise ValueError('Projects with colliding destination names require a canonical path decision')
    mappings = []
    for line in maps.read_text().splitlines():
        if not line.strip() or line.startswith('#'):
            continue
        parts = line.split('\t')
        if len(parts) != 3:
            raise ValueError('Recovery mapping requires exactly three tab-separated columns')
        source, path, destination = parts
        repository(source)
        relative(path)
        dest = relative(destination)
        # Secrets must land in an explicitly selected project, never the blueprint.
        if len(dest.parts) < 3 or dest.parts[0] != 'projects':
            raise ValueError('Destination must be inside a selected project')
        matches = [n for n in names if n.split('/')[1] == dest.parts[1]]
        if len(matches) != 1 or matches[0] == 'Asyraf2003/arch-blueprint':
            raise ValueError('Destination project is not an explicit private recovery target')
        mappings.append((source, path, destination, matches[0]))
    if len({x[2] for x in mappings}) != len(mappings):
        raise ValueError('Duplicate private file destination')
    # Digest binds NONE and receipts to the current explicit lists, not a stale marker.
    digest = hashlib.sha256(projects.read_bytes() + b'\0' + maps.read_bytes()).hexdigest()
    return names, mappings, digest


def atomic_json(destination, data):
    destination.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
    fd, temporary = tempfile.mkstemp(dir=destination.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            json.dump(data, stream)
            stream.write('\n')
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, destination)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def run(mode, home=None):
    home = home or Path.home()
    state = home / '.local/state/arch-blueprint-install'
    names, mappings, digest = inputs(home)
    receipt = state / 'private-receipt.json'
    if mode == 'projects':
        for name in names:
            clone(name, home / 'projects' / name.split('/')[1])
        return
    if mode == 'verify-projects':
        if not all(identity(home / 'projects' / n.split('/')[1], n) for n in names):
            raise ValueError('Project absent or origin mismatch')
        return
    if mode == 'none':
        if mappings:
            raise ValueError('NONE cannot override existing private mappings')
        atomic_json(receipt, {'digest': digest, 'none': True, 'files': {}})
        return
    if mode == 'verify':
        data = json.loads(receipt.read_text())
        if data['digest'] != digest or (not mappings and not data.get('none')):
            raise ValueError('Recovery input changed or NONE was not explicitly confirmed')
        if set(data['files']) != {x[2] for x in mappings}:
            raise ValueError('Incomplete private receipt')
        for _, _, dest, name in mappings:
            destination = safe(home / dest)
            metadata = destination.stat()
            if (not stat.S_ISREG(metadata.st_mode) or stat.S_IMODE(metadata.st_mode) != 0o600
                    or (metadata.st_uid, metadata.st_gid) != (os.getuid(), os.getgid())
                    or hashlib.sha256(destination.read_bytes()).hexdigest() != data['files'][dest]):
                raise ValueError('Private file absent or differs from restored content')
        return
    if not mappings:
        # An existing, digest-bound explicit NONE declaration is resumable.
        return run('verify', home)
    files = {}
    for source, path, dest, name in mappings:
        private = command('gh', 'repo', 'view', source, '--json', 'visibility', '--jq', '.visibility').strip()
        if private != b'PRIVATE':
            raise ValueError('Secret source repository must be PRIVATE')
        checkout = home / '.local/share/arch-blueprint-recovery' / source
        clone(source, checkout)
        destination = safe(home / dest)
        project = home / 'projects' / name.split('/')[1]
        if not identity(project, name):
            raise ValueError('Destination project origin mismatch')
        relative_dest = str(destination.relative_to(project))
        ignored = subprocess.run(['git', '-C', str(project), 'check-ignore', '-q', '--', relative_dest],
                                 stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        tracked = command('git', '-C', str(project), 'ls-files', '--', relative_dest)
        if ignored.returncode or tracked:
            raise ValueError('Secret destination must be untracked and Git-ignored by its project')
        # cat-file refuses symlink/tree entries rather than treating a link as a secret.
        entry = command('git', '-C', str(checkout), 'ls-tree', 'HEAD', '--', path).decode()
        if not re.match(r'^100(644|755) blob ', entry):
            raise ValueError('Secret source is not a regular committed file')
        content = command('git', '-C', str(checkout), 'show', f'HEAD:{path}')
        if not content:
            raise ValueError('Empty secret source')
        if destination.exists() and destination.read_bytes() != content:
            raise ValueError('Existing private file differs; resolve explicitly before resume')
        destination.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        safe(destination)
        fd, temporary = tempfile.mkstemp(dir=destination.parent)
        try:
            with os.fdopen(fd, 'wb') as stream:
                stream.write(content)
                stream.flush()
                os.fsync(stream.fileno())
            os.replace(temporary, destination)
        finally:
            if os.path.exists(temporary):
                os.unlink(temporary)
        files[dest] = hashlib.sha256(content).hexdigest()
    atomic_json(receipt, {'digest': digest, 'none': False, 'files': files})
    run('verify', home)


if __name__ == '__main__':
    if len(sys.argv) != 2 or sys.argv[1] not in ('projects', 'apply', 'none', 'verify', 'verify-projects'):
        sys.exit('Usage: private.py projects|apply|none|verify|verify-projects')
    try:
        run(sys.argv[1])
        print('PRIVATE_' + sys.argv[1].upper().replace('-', '_') + '=PASS')
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError):
        print('PRIVATE_RECOVERY=FAIL (check explicit inputs, origins, ignored paths and permissions)', file=sys.stderr)
        sys.exit(1)
