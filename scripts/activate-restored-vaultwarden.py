#!/usr/bin/env python3
"""Activate the inspected native restore, retain the blank volume, verify old items."""
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile


def run(args, **kwargs):
    return subprocess.run(args, check=True, **kwargs)


def private_write(path, text):
    with tempfile.NamedTemporaryFile(mode='w', dir=path.parent, prefix='.activate-', delete=False) as stream:
        stream.write(text)
        name = Path(stream.name)
    name.chmod(0o600)
    name.replace(path)


def main():
    if os.geteuid() == 0:
        raise RuntimeError('Run as asyraf, without sudo in front of the script.')
    os.umask(0o077)
    home = Path.home()
    repo = Path(__file__).resolve().parents[1]
    vault = home / 'projects/vault'
    private = home / 'projects/arch-credentials'
    state = home / '.local/state/vaultwarden-recovery'
    target = home / 'projects/infrastructure/vaultwarden/data'
    env_file = home / '.config/arch-blueprint/vaultwarden/tailscale.env'
    record = json.loads((state / 'restore.json').read_text())
    if (record.get('phase') not in ('RESTORED', 'ACTIVATED') or
            record['context']['target'] != str(target) or
            record['context']['archive_sha256'] != '6c22379e7031fa299bccc37f71f2c97f6ff6f9c40db99d469fadfc23ab3554ec'):
        raise RuntimeError('Restore identity/source differs; live server preserved.')
    if any(p.is_symlink() for p in (target, env_file, *target.parents)):
        raise RuntimeError('Restore/runtime path conflict; preserved.')
    before = env_file.read_text()
    values = dict(line.split('=', 1) for line in before.splitlines() if line)
    if set(values) - {'VAULTWARDEN_DOMAIN', 'VAULTWARDEN_DATA_DIR', 'VAULTWARDEN_IMAGE'}:
        raise RuntimeError('Unreviewed runtime fields; preserved.')
    domain = values.get('VAULTWARDEN_DOMAIN', '')
    if not re.fullmatch(r'https://[a-z0-9-]+\.[a-z0-9.-]+\.ts\.net', domain):
        raise RuntimeError('Native Tailscale URL missing.')
    if values.get('VAULTWARDEN_DATA_DIR') not in (None, str(target)):
        raise RuntimeError('Another data directory is selected; preserved.')
    image = 'vaultwarden/server@sha256:efb3cde962015fcc036b2ea625242248611943b27212ebf4392841fb30fad055'
    if values.get('VAULTWARDEN_IMAGE') not in (None, image):
        raise RuntimeError('Another restore image is selected; preserved.')
    run(['sudo', '-v'])
    project = run(['sudo', 'docker', 'inspect', 'arch-vaultwarden-vaultwarden-1',
                   '--format', '{{index .Config.Labels "com.docker.compose.project"}}'],
                  capture_output=True, text=True).stdout.strip()
    if project != 'arch-vaultwarden':
        raise RuntimeError('Running container has another owner; preserved.')
    mounts = json.loads(run(['sudo', 'docker', 'inspect', 'arch-vaultwarden-vaultwarden-1',
                             '--format', '{{json .Mounts}}'], capture_output=True, text=True).stdout)
    data_mounts = [m for m in mounts if m.get('Destination') == '/data']
    if len(data_mounts) != 1:
        raise RuntimeError('Ambiguous data mount; preserved.')
    current = data_mounts[0]
    if not ((current.get('Type') == 'volume' and current.get('Name') == 'arch-vaultwarden_data') or
            (current.get('Type') == 'bind' and current.get('Source') == str(target))):
        raise RuntimeError('Unreviewed active data; preserved.')
    backup = Path(tempfile.mkdtemp(prefix='cutover-before-', dir=state))
    shutil.copy2(env_file, backup / 'tailscale.env')
    (backup / 'mounts.json').write_text(json.dumps(data_mounts) + '\n')
    after = ('VAULTWARDEN_DOMAIN=' + domain + '\nVAULTWARDEN_DATA_DIR=' + str(target) +
             '\nVAULTWARDEN_IMAGE=' + image + '\n')
    manage = repo / 'desired/host/zenbook/vaultwarden/manage.sh'
    private_write(env_file, after)
    try:
        run(['bash', str(manage), 'up'])
        run(['bash', str(manage), 'verify'])
        check = "import sqlite3,sys; d=sqlite3.connect('file:'+sys.argv[1]+'?mode=ro',uri=True); assert d.execute('PRAGMA integrity_check').fetchall()==[('ok',)]; u=d.execute('SELECT count(*) FROM users').fetchone()[0]; n=d.execute('SELECT count(*) FROM ciphers').fetchone()[0]; assert u>0 and n>0; print('ACTIVE_USERS='+str(u)); print('ACTIVE_ENCRYPTED_ITEMS='+str(n))"
        run(['sudo', 'python3', '-c', check, str(target / 'db.sqlite3')])
    except Exception:
        if env_file.read_text() == after:
            private_write(env_file, before)
            run(['bash', str(manage), 'up'])
            print('PREVIOUS_VOLUME_RESTORED=PASS', file=sys.stderr)
        raise
    # Update the native restore owner's own activation journal before client proof.
    run(['python3', str(vault / 'scripts/recovery-input.py'), 'activated',
         str(private), str(state), str(vault)])
    private_write(state / 'domain', domain + '\n')
    run(['python3', str(vault / 'scripts/client.py'), 'verify', str(private), str(state)])
    result = json.loads((state / 'client.json').read_text())
    (state / 'cutover.json').write_text(json.dumps({
        'verified_utc': datetime.now(timezone.utc).isoformat(),
        'target': str(target), 'old_volume_retained': 'arch-vaultwarden_data',
        'items_observed': result['items_observed'], 'rollback': str(backup)}) + '\n')
    print('RESTORED_ITEMS_OBSERVED=' + str(result['items_observed']))
    print('VAULT_RESTORE_CUTOVER=PASS')
    print('OLD_BLANK_VOLUME=RETAINED')
    print('RELOGIN_EXISTING_VAULT_ACCOUNT=REQUIRED')


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, OSError, ValueError, KeyError, subprocess.CalledProcessError) as exc:
        print('VAULT_RESTORE_CUTOVER=UNAVAILABLE (' + type(exc).__name__ + '); recovery inputs retained', file=sys.stderr)
        sys.exit(1)
