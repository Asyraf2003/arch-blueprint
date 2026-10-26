#!/usr/bin/env python3
"""Fetch approved Vault code and current ciphertext; native Vault owns recovery."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

URL = 'https://github.com/Asyraf2003/vault.git'
NAME = 'Asyraf2003/vault'
ARCHIVE = re.compile(r'vaultwarden-[0-9T-]+\.tar\.gz\.age')
CODE_PATHS = ('.', ':(exclude)backups')


def safe(path):
    if any(item.is_symlink() for item in (path, *path.parents)):
        raise ValueError('Recovery path conflict; preserved')


def run(args, env=None):
    result = subprocess.run(args, env=env, capture_output=True, timeout=300)
    if result.returncode:
        raise ValueError('Private Vault source access failed; provider output withheld')
    return result.stdout


def git(repo, *args, env=None):
    return run(['git', '-c', 'credential.helper=', '-c',
                'credential.helper=!gh auth git-credential', '-C', str(repo), *args], env)


def inputs(private):
    safe(private)
    mapping = json.loads((private / 'recovery-map.json').read_text())
    selected = mapping['vault']
    if (mapping['repositories']['vault'] != NAME or selected.get('connected') is not True
            or not re.fullmatch('[0-9a-f]{40}', selected.get('revision', ''))):
        raise ValueError('Pinned private Vault source is required')
    env = {**os.environ, 'GIT_TERMINAL_PROMPT': '0'}
    data = json.loads((private / 'inputs/credentials.json').read_text())
    if data['github']['token']:
        env['GH_TOKEN'] = data['github']['token']
    return selected, env


def verify_source(repo, revision, env):
    safe(repo)
    if not (repo / '.git').is_dir() or git(repo, 'config', '--get', 'remote.origin.url', env=env).decode().strip() != URL:
        raise ValueError('Existing Vault checkout has a different owner; preserved')
    # Data-only commits from native backup publication may advance HEAD. Code
    # still has to equal the reviewed pin, with no uncommitted tracked changes.
    git(repo, 'diff', '--exit-code', revision, 'HEAD', '--', *CODE_PATHS, env=env)
    git(repo, 'diff', '--exit-code', '--', env=env)
    git(repo, 'diff', '--cached', '--exit-code', env=env)
    if git(repo, 'ls-files', '--others', '--exclude-standard', '--', *CODE_PATHS, env=env).strip():
        raise ValueError('Untracked Vault source files are preserved; review before recovery')


def atomic(path, content):
    safe(path)
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd, name = tempfile.mkstemp(dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as stream:
            os.fchmod(stream.fileno(), 0o600)
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def prepare(private, home):
    selected, env = inputs(private)
    if run(['gh', 'repo', 'view', NAME, '--json', 'visibility', '--jq', '.visibility'], env).strip() != b'PRIVATE':
        raise ValueError('Vault source must remain private')
    repo = home / 'projects/vault'
    state = home / '.local/state/vaultwarden-recovery'
    safe(repo)
    safe(state)
    if not repo.exists():
        repo.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        temporary = Path(tempfile.mkdtemp(prefix='.vault-', dir=repo.parent))
        try:
            git(temporary, 'init', '-q', env=env)
            git(temporary, 'remote', 'add', 'origin', URL, env=env)
            git(temporary, 'fetch', '--no-tags', 'origin', selected['revision'], env=env)
            git(temporary, 'checkout', '--detach', selected['revision'], env=env)
            verify_source(temporary, selected['revision'], env)
            temporary.rename(repo)
        finally:
            if temporary.exists():
                shutil.rmtree(temporary)
    verify_source(repo, selected['revision'], env)
    receipt = state / 'restore.json'
    if receipt.exists():
        # Once restore has begun, retry keeps its exact archive. Never exchange
        # an activated database for a newer snapshot just because main advanced.
        archive = Path(json.loads(receipt.read_text())['context']['archive'])
        safe(archive)
        source = json.loads((state / 'source.json').read_text())
        external = source.get('archive_path')
        permitted = archive == Path(external) if external else archive.parent == repo / 'backups'
        if (not permitted or not archive.is_file()
                or hashlib.sha256(archive.read_bytes()).hexdigest() != source['archive_sha256']):
            raise ValueError('Original restore archive is missing; data preserved')
        return repo
    if selected.get('archive_source'):
        relative = Path(selected['archive_source'])
        chosen, expected = selected.get('archive'), selected.get('archive_sha256')
        if (relative.is_absolute() or any(p in ('.', '..') for p in relative.parts)
                or not chosen or not ARCHIVE.fullmatch(chosen) or relative.name != chosen
                or not isinstance(expected, str) or not re.fullmatch('[0-9a-f]{64}', expected)):
            raise ValueError('Packaged Vault archive selection invalid')
        archive = private / relative
        safe(archive)
        blob = archive.read_bytes()
        if hashlib.sha256(blob).hexdigest() != expected:
            raise ValueError('Packaged Vault archive differs; preserved')
        target = state / 'archives' / expected / chosen
        safe(target)
        if target.exists() and target.read_bytes() != blob:
            raise ValueError('Existing packaged Vault archive differs; preserved')
        if not target.exists():
            atomic(target, blob)
        atomic(state / 'source.json', (json.dumps({'schema': 1, 'code_revision': selected['revision'],
               'data_revision': None, 'archive': chosen, 'archive_sha256': expected,
               'archive_path': str(target)}) + '\n').encode())
        return repo
    git(repo, 'fetch', '--no-tags', 'origin', '+refs/heads/main:refs/remotes/origin/main', env=env)
    data_revision = git(repo, 'rev-parse', 'refs/remotes/origin/main', env=env).decode().strip()
    names = git(repo, 'ls-tree', '--name-only', data_revision + ':backups', env=env).decode().splitlines()
    choices = sorted(name for name in names if ARCHIVE.fullmatch(name))
    chosen = selected.get('archive') or (choices[-1] if choices else None)
    if chosen not in choices:
        raise ValueError('Selected encrypted Vault archive is unavailable')
    blob = git(repo, 'show', data_revision + ':backups/' + chosen, env=env)
    checksum = hashlib.sha256(blob).hexdigest()
    if selected.get('archive_sha256') and checksum != selected['archive_sha256']:
        raise ValueError('Private archive checksum differs; preserved')
    target = repo / 'backups' / chosen
    safe(target)
    if target.exists() and target.read_bytes() != blob:
        raise ValueError('Existing encrypted archive differs; preserved')
    if not target.exists():
        atomic(target, blob)
    atomic(state / 'source.json', (json.dumps({'schema': 1, 'code_revision': selected['revision'],
           'data_revision': data_revision, 'archive': chosen, 'archive_sha256': checksum}) + '\n').encode())
    return repo


def main(args):
    if os.geteuid() == 0 or args not in (['source'], ['verify']):
        raise ValueError('Run the bounded Vault source phase as the target user')
    private = Path(os.environ.get('ARCH_BLUEPRINT_CREDENTIALS_DIR', str(Path.home() / 'projects/arch-credentials')))
    if args == ['source']:
        prepare(private, Path.home())
        print('VAULT_SOURCE=PASS; reviewed code and current ciphertext selected separately')
    else:
        selected, env = inputs(private)
        verify_source(Path.home() / 'projects/vault', selected['revision'], env)
        state = Path.home() / '.local/state/vaultwarden-recovery'
        safe(state)
        observed = json.loads((state / 'client.json').read_text())
        domain = (state / 'domain').read_text().strip()
        if (observed.get('authenticated') is not True or observed.get('items_observed', 0) < 1
                or observed.get('server') != domain or not domain.startswith('https://')
                or not domain.endswith('.ts.net')):
            raise ValueError('Restored old-item login has not been proven for this server')
        print('VAULT_CLIENT_RECEIPT=PASS')


if __name__ == '__main__':
    try:
        main(sys.argv[1:])
    except (OSError, ValueError, KeyError, TypeError, subprocess.TimeoutExpired):
        print('VAULT_SOURCE=FAIL: check the pinned private source/archive; existing data retained', file=sys.stderr)
        raise SystemExit(1)
