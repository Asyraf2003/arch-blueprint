#!/usr/bin/env python3
"""Installer mapping only; native reconcilers retain generated/host state ownership."""
import json
import os
from pathlib import Path
import stat
import subprocess
import sys

REPO = Path(__file__).resolve().parents[2]


def entries(repo, home, pending=False):
    result = []
    for scope, source, target, mode in json.loads((repo / 'scripts/installer/payloads.json').read_text()):
        if scope == 'home':
            if pending and target == '.bash_profile':
                target = '.bash_profile.canonical'
            destination = home / target
        elif scope == 'root':
            destination = Path(target)
        else:
            raise ValueError('Unknown payload scope')
        result.append((scope, repo / source, destination, int(mode, 8)))
    # Future promoted ~/bin payloads are discovered without changing the installer.
    for source in sorted((repo / 'desired/host/zenbook/bin').iterdir()):
        if not source.is_file() or source.is_symlink():
            raise ValueError('Canonical bin payload must be a regular file')
        directory = '.local/bin' if source.name in ('ds', 'secure-launch') else 'bin'
        result.append(('home', source, home / directory / source.name, 0o755))
    return result


def no_symlinks(path):
    return all(not part.is_symlink() for part in (path, *path.parents))


def matches(scope, source, destination, mode):
    try:
        if scope == 'root':
            metadata = subprocess.check_output(['sudo', 'stat', '-c', '%u:%g:%a', str(destination)], stderr=subprocess.DEVNULL).decode().strip()
            subprocess.run(['sudo', 'test', '-f', str(destination)], check=True)
            subprocess.run(['sudo', 'test', '!', '-L', str(destination)], check=True)
            content = subprocess.check_output(['sudo', 'cat', str(destination)], stderr=subprocess.DEVNULL)
            return metadata == f'0:0:{mode:o}' and content == source.read_bytes()
        metadata = destination.stat()
        return (no_symlinks(destination) and stat.S_ISREG(metadata.st_mode)
                and stat.S_IMODE(metadata.st_mode) == mode
                and (metadata.st_uid, metadata.st_gid) == (os.getuid(), os.getgid())
                and source.read_bytes() == destination.read_bytes())
    except (OSError, subprocess.CalledProcessError):
        return False


def run(mode, repo=REPO, home=None):
    home = home or Path.home()
    pending = (home / '.local/state/arch-blueprint-install/pending').is_file()
    mapping = entries(repo, home, pending)
    for scope, source, destination, permissions in mapping:
        if not source.is_file() or source.is_symlink() or not no_symlinks(destination):
            raise ValueError('Unsafe payload path')
        if mode == 'apply':
            command = ['install', '-D', '-m', f'{permissions:04o}', str(source), str(destination)]
            if scope == 'root':
                command = ['sudo', *command[:1], '-o', 'root', '-g', 'root', *command[1:]]
            subprocess.run(command, check=True)
        if not matches(scope, source, destination, permissions):
            raise ValueError(f'Payload mismatch: {destination.name}')
    print('CANONICAL_PAYLOADS=PASS')


if __name__ == '__main__':
    if len(sys.argv) != 2 or sys.argv[1] not in ('apply', 'verify'):
        sys.exit('Usage: payloads.py apply|verify')
    try:
        run(sys.argv[1])
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f'CANONICAL_PAYLOADS=FAIL ({type(error).__name__})', file=sys.stderr)
        sys.exit(1)
