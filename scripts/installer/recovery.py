#!/usr/bin/env python3
"""Finite private artifact consumers; native Vault/SSH/rclone retain ownership."""
import configparser
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import uuid

import identity
import payloads
import vault

REPO = Path(__file__).resolve().parents[2]
COMPONENTS = ('ssh_key', 'user_rclone', 'root_rclone')


def mapping(private, name=None):
    vault.safe(private / 'inputs/recovery.json')
    data = json.loads((private / 'inputs/recovery.json').read_text())
    if data.get('schema') != 1 or not isinstance(data.get('ssh_passphrase'), str):
        raise ValueError('Private recovery input is not configured')
    sources = data['artifacts']
    for component in (COMPONENTS if name is None else (name,)):
        source = sources[component]
        if source.get('kind') == 'vault-note':
            value = source.get('item_id', '')
            if not isinstance(value, str) or str(uuid.UUID(value)) != value.lower():
                raise ValueError('Select the explicit Secure Note in the private recovery input')
        elif source.get('kind') == 'file':
            path = Path(source['path'])
            if (path.is_absolute() or '..' in path.parts or len(path.parts) < 3
                    or path.parts[:2] != ('inputs', 'recovery')):
                raise ValueError('Private artifact must be inside inputs/recovery')
        else:
            raise ValueError('Unknown private recovery source')
    if name in (None, 'user_rclone', 'root_rclone') and sources['user_rclone'] == sources['root_rclone']:
        raise ValueError('Root and user rclone require separate explicit sources')
    return data


def source(name, private, home):
    selected = mapping(private, name)['artifacts'][name]
    if selected['kind'] == 'file':
        path = private / selected['path']
        vault.safe(path)
        content = path.read_bytes()
    else:
        code, env = vault.inputs(private)
        repo = home / 'projects/vault'
        vault.verify_source(repo, code['revision'], env)
        spec = importlib.util.spec_from_file_location('restored_vault_client', repo / 'scripts/client.py')
        client = importlib.util.module_from_spec(spec)
        # The approved native client imports its sibling restore owner.
        sys.path.insert(0, str(repo / 'scripts'))
        try:
            spec.loader.exec_module(client)
            url = (home / '.local/state/vaultwarden-recovery/domain').read_text().strip()
            if not url.startswith('https://') or not url.endswith('.ts.net'):
                raise ValueError('Restored Vault HTTPS is pending')
            with client.session(private, url) as bw:
                item = json.loads(bw('get', 'item', selected['item_id'], '--raw', '--nointeraction'))
                if (item.get('id', '').lower() != selected['item_id'].lower() or item.get('type') != 2
                        or not isinstance(item.get('notes'), str)):
                    raise ValueError('Selected item is not the expected Secure Note')
                content = item['notes'].encode()
        finally:
            sys.path.pop(0)
    if not content or len(content) > 2 * 1024 * 1024:
        raise ValueError('Recovery artifact is empty or exceeds the selected file boundary')
    if name == 'ssh_key' and not content.endswith(b'\n'):
        content += b'\n'  # Native OpenSSH text requires its final newline.
    return content, payloads.sha(json.dumps(selected, sort_keys=True).encode())


def rclone_binding(content):
    config = configparser.RawConfigParser()
    config.read_string(content.decode())
    if (config.get('ArchClone', 'type', fallback='') != 'drive'
            or config.get('ArchBackupCrypt', 'type', fallback='') != 'crypt'
            or not config.get('ArchBackupCrypt', 'remote', fallback='').startswith('ArchClone:')):
        raise ValueError('Expected independent Drive/crypt remotes are missing')
    # Only the native OAuth token field may refresh. Other remote/crypt identity
    # changes remain drift and are never replaced by an old recovery snapshot.
    stable = {section: {key: value for key, value in config.items(section) if key != 'token'}
              for section in config.sections()}
    return payloads.sha(json.dumps(stable, sort_keys=True).encode())


def target(name, operator, root):
    if name == 'root_rclone':
        return root / 'root/.config/rclone/rclone.conf', payloads.ROOT_OWNER
    home = root / Path(operator['home']).relative_to('/')
    return home / ('.ssh/id_ed25519' if name == 'ssh_key' else '.config/rclone/rclone.conf'), (operator['uid'], operator['gid'])


def install(name, content, selection, operator, root=Path('/'), revision=None, mode='apply', expected_fingerprint=None):
    operator = identity.validate(operator)
    revision = revision or subprocess.check_output(['git', '-c', 'safe.directory=' + str(REPO), '-C', str(REPO), 'rev-parse', 'HEAD'], text=True).strip()
    destination, owner = target(name, operator, root)
    home = root / Path(operator['home']).relative_to('/')
    state = root / 'var/lib/arch-blueprint-install/private-artifacts'
    if not payloads.no_symlinks(state):
        raise ValueError('Private journal path conflict')
    payloads.parents(state / 'journal', home, operator)
    state.chmod(0o700)
    journal = state / (name + '.json')
    if not payloads.no_symlinks(journal):
        raise ValueError('Private journal conflict; preserved')
    context = {'revision': revision, 'root': str(root), 'operator': operator, 'selection': selection}
    transaction = json.loads(journal.read_text()) if journal.exists() else None
    if transaction and transaction['context'] != context:
        raise ValueError('Private recovery context differs; preserved')
    if transaction and transaction['status'] in ('APPLYING', 'RECOVERY_REQUIRED'):
        payloads.recover(journal, transaction)
    if mode == 'rollback':
        if transaction and transaction['status'] == 'COMMITTED':
            payloads.recover(journal, transaction)
        return
    observed = payloads.snapshot(destination)
    expected = {'sha256': payloads.sha(content), 'mode': 0o600, 'uid': owner[0], 'gid': owner[1]}
    binding = rclone_binding(content) if name != 'ssh_key' else None
    if payloads.same(observed, expected):
        if transaction and transaction['status'] == 'COMMITTED':
            return
    elif (name != 'ssh_key' and transaction and transaction['status'] == 'COMMITTED'
          and transaction.get('binding') == binding and observed
          and (observed['uid'], observed['gid'], observed['mode']) == (*owner, 0o600)
          and rclone_binding(destination.read_bytes()) == binding):
        return  # Preserve the provider's refreshed OAuth token.
    elif observed is not None:
        raise ValueError('Existing private artifact differs; preserved')
    if name == 'ssh_key':
        import tempfile
        with tempfile.TemporaryDirectory(prefix='ssh-recovery-') as folder:
            key = Path(folder) / 'key'
            key.write_bytes(content)
            key.chmod(0o600)
            result = subprocess.run(['ssh-keygen', '-E', 'sha256', '-lf', str(key)], capture_output=True)
        fingerprints = ([expected_fingerprint] if expected_fingerprint else
                        re.findall(r'SHA256:[A-Za-z0-9+/]+', (REPO / 'docs/19-private-recovery.md').read_text()))
        if result.returncode or len(fingerprints) != 1 or result.stdout.decode().split()[1] != fingerprints[0]:
            raise ValueError('SSH fingerprint differs from the accepted recovery identity')
    transaction = {'schema': 1, 'context': context, 'status': 'APPLYING', 'binding': binding, 'changes': []}
    payloads.save(journal, transaction)
    if not payloads.same(observed, expected):
        try:
            payloads.change({'target': destination, 'content': content, 'before': observed, 'expected': expected},
                            home, operator, journal, transaction)
        except Exception:
            payloads.recover(journal, transaction)
            raise
    transaction['status'] = 'COMMITTED'
    payloads.save(journal, transaction)


def main(args):
    private = Path(os.environ.get('ARCH_BLUEPRINT_CREDENTIALS_DIR', str(Path.home() / 'projects/arch-credentials')))
    if len(args) == 2 and args[0] == 'dependency':
        try:
            data = json.loads((private / 'inputs/recovery.json').read_text())['artifacts']
            needed = any(data.get(name, {}).get('kind') != 'file' for name in (COMPONENTS if args[1] == 'any' else (args[1],)))
        except (OSError, ValueError, KeyError, TypeError):
            needed = True
        print('recovery_vault_ready' if needed else '')
    elif len(args) == 3 and args[0] in ('install', 'rollback') and args[1] in COMPONENTS:
        if os.geteuid() != 0:
            raise ValueError('Private file installation requires the recorded root worker')
        operator = identity.load()
        revision = subprocess.check_output(['git', '-c', 'safe.directory=' + str(REPO), '-C', str(REPO), 'rev-parse', 'HEAD'], text=True).strip()
        if Path('/var/lib/arch-blueprint-install/revision').read_text().strip() != revision:
            raise ValueError('Recorded source differs; no private file changes')
        content = sys.stdin.buffer.read(2 * 1024 * 1024 + 1) if args[0] == 'install' else b''
        if ((args[0] == 'install' and not content) or len(content) > 2 * 1024 * 1024
                or not re.fullmatch('[0-9a-f]{64}', args[2])):
            raise ValueError('Private artifact transfer invalid')
        install(args[1], content, args[2], operator, revision=revision,
                mode='rollback' if args[0] == 'rollback' else 'apply')
    elif len(args) == 2 and args[0] == 'restore' and args[1] in COMPONENTS and os.geteuid() != 0:
        content, selection = source(args[1], private, Path.home())
        result = subprocess.run(['sudo', 'python3', str(Path(__file__).resolve()), 'install', args[1], selection],
                                input=content, capture_output=True)
        if result.returncode:
            raise ValueError('Private restore worker refused; existing files retained')
        print('PRIVATE_' + args[1].upper() + '=PASS')
    elif args == ['probe', 'ssh'] and os.geteuid() != 0:
        env = {**os.environ, 'SSH_AUTH_SOCK': str(Path(os.environ['XDG_RUNTIME_DIR']) / 'ssh-agent.socket')}
        result = subprocess.run(['ssh', '-o', 'BatchMode=yes', '-o', 'IdentitiesOnly=yes', '-o',
                                 'StrictHostKeyChecking=accept-new', '-i', str(Path.home() / '.ssh/id_ed25519'),
                                 '-T', 'git@github.com'], env=env, capture_output=True, text=True, timeout=60)
        body = (result.stdout + result.stderr).lower()
        # GitHub's SSH test intentionally exits1 because it offers no shell.
        if result.returncode != 1 or 'hi asyraf2003!' not in body or 'successfully authenticated' not in body:
            raise ValueError('Native SSH GitHub authentication pending')
        print('SSH_GITHUB_AUTH=PASS')
    elif len(args) == 2 and args[0] == 'probe' and args[1] in ('root_rclone', 'user_rclone') and os.geteuid() != 0:
        config = '/root/.config/rclone/rclone.conf' if args[1] == 'root_rclone' else str(Path.home() / '.config/rclone/rclone.conf')
        command = (['sudo'] if args[1] == 'root_rclone' else []) + ['rclone', 'about', 'ArchClone:', '--config', config, '--json']
        result = subprocess.run(command, capture_output=True, timeout=90)
        if result.returncode:
            raise ValueError('Native rclone provider authentication pending; see the private guide')
        print('RCLONE_' + args[1].upper() + '=PASS')
    else:
        raise ValueError('Use the bounded recovery entrypoint as the selected target user')


if __name__ == '__main__':
    try:
        main(sys.argv[1:])
    except (OSError, ValueError, KeyError, TypeError, configparser.Error, subprocess.SubprocessError):
        print('PRIVATE_RECOVERY=FAIL: check inputs/recovery.json and the reported dependency; values withheld', file=sys.stderr)
        raise SystemExit(1)
