#!/usr/bin/env python3
"""Prove path/timer/worker wiring in disposable user units, never the live vault."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import tempfile
import time
import uuid


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--vault-repo', type=Path, required=True)
    args = parser.parse_args()
    assert os.geteuid() != 0, 'Run as the operator without sudo'
    os.umask(0o077)
    blueprint = Path(__file__).resolve().parents[1]
    source = blueprint / 'desired/host/zenbook/vaultwarden'
    runtime = Path(os.environ['XDG_RUNTIME_DIR']) / 'systemd/user'
    result = subprocess.run(['systemctl', '--user', 'show', '--property=Version'], capture_output=True)
    assert result.returncode == 0, 'Native user manager required'
    del result
    names = ('vaultwarden-backup.path', 'vaultwarden-backup.service', 'vaultwarden-backup-check.timer')
    verification = subprocess.run(['systemd-analyze', 'verify', *[str(source / n) for n in names]],
                                  capture_output=True)
    proof = {'unit_syntax_valid': verification.returncode == 0,
             'source_sha256': {n: hashlib.sha256((source / n).read_bytes()).hexdigest() for n in names},
             'live_vault_touched': False}
    stem = 'arch-blueprint-vault-fixture-' + uuid.uuid4().hex
    mapping = {names[0]: stem + '.path', names[1]: stem + '.service', names[2]: stem + '-check.timer'}
    linked = []

    def systemctl(*command, check=True):
        p = subprocess.run(['systemctl', '--user', *command], capture_output=True, timeout=30)
        if check and p.returncode:
            raise RuntimeError('Fixture user-manager action failed: ' + command[0])
        return p

    def wait_for(condition, label):
        deadline = time.monotonic() + 25
        while not condition():
            if time.monotonic() > deadline:
                raise RuntimeError('Fixture deadline: ' + label)
            time.sleep(0.1)

    with tempfile.TemporaryDirectory(prefix='vault-unit-fixture-') as temporary:
        root = Path(temporary)
        data = root / 'data'
        (data / 'attachments/item').mkdir(parents=True)
        (data / 'sends/item').mkdir(parents=True)
        for n in ('attachments/item/file', 'sends/item/file', 'rsa_key.pem'):
            (data / n).write_text('SYNTHETIC_INITIAL')
        with sqlite3.connect(data / 'db.sqlite3') as db:
            db.execute('CREATE TABLE fixture(value TEXT)')
            db.commit()
        repo = root / 'repo'
        (repo / 'scripts').mkdir(parents=True)
        shutil.copyfile(args.vault_repo / 'scripts/backup.sh', repo / 'scripts/backup.sh')
        (repo / 'backups').mkdir()
        (root / 'plaintext').mkdir(mode=0o700)
        key = root / 'fixture.agekey'
        subprocess.run(['age-keygen', '-o', str(key)], capture_output=True, check=True)
        recipient = root / 'recipient'
        recipient.write_bytes(subprocess.check_output(['age-keygen', '-y', str(key)]))
        environment = {'VAULT_REPO': repo, 'VAULT_DATA_DIR': data, 'VAULT_RECIPIENT': recipient,
                       'VAULT_BACKUPS_DIR': repo / 'backups', 'VAULT_BACKUP_RUNTIME': root / 'plaintext',
                       'VAULT_BACKUP_LOCK': root / 'lock', 'VAULT_BACKUP_STATE': root / 'state'}
        env = root / 'fixture.env'
        env.write_text(''.join(str(k) + '=' + str(v) + '\n' for k, v in environment.items()))
        runner = root / 'worker.py'
        runner.write_text('import importlib.util,subprocess,time\n'
            'spec=importlib.util.spec_from_file_location("fixture_worker",' + repr(str(source / 'backup-changes.py')) + ')\n'
            'worker=importlib.util.module_from_spec(spec);spec.loader.exec_module(worker)\n'
            'sleep=time.sleep;worker.time.sleep=lambda seconds:sleep(0.15)\n'
            'native=subprocess.run\n'
            'def publish(args,**kwargs):\n'
            ' if args[0]=="/usr/bin/runuser":return subprocess.CompletedProcess(args,0)\n'
            ' return native(args,**kwargs)\n'
            'worker.subprocess.run=publish;worker.main()\n')
        units = []
        for n in names:
            text = (source / n).read_text()
            for old, new in mapping.items():
                text = text.replace(old, new)
            text = text.replace('/home/asyraf/vaultwarden-data', str(data))
            text = text.replace('OnActiveSec=120s', 'OnActiveSec=1s').replace('OnUnitInactiveSec=120s', 'OnUnitInactiveSec=1s')
            text = text.replace('AccuracySec=5s', 'AccuracySec=100ms')
            text = '\n'.join(line for line in text.splitlines()
                              if line not in ('Wants=network-online.target', 'After=network-online.target')
                              and not line.startswith('RequiresMountsFor=')) + '\n'
            if n.endswith('.service'):
                text = '\n'.join(('EnvironmentFile=' + str(env) if line.startswith('EnvironmentFile=') else
                                   'ExecStart=/usr/bin/python3 ' + str(runner) if line.startswith('ExecStart=') else line)
                                  for line in text.splitlines()) + '\n'
            unit = root / mapping[n]
            unit.write_text(text)
            units.append(unit)
        try:
            systemctl('link', '--runtime', *map(str, units))
            linked = units
            systemctl('daemon-reload')
            systemctl('start', mapping[names[0]])
            receipt = root / 'state/published.json'
            spec = importlib.util.spec_from_file_location('fingerprint_fixture', source / 'backup-changes.py')
            worker = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(worker)

            def caught_up():
                return receipt.exists() and json.loads(receipt.read_text())['fingerprint'] == worker.fingerprint(data)

            wait_for(caught_up, 'startup backup')
            assert systemctl('is-active', mapping[names[2]]).stdout.strip() == b'active'
            proof['path_starts_worker_and_check_timer'] = True
            initial = len(list((repo / 'backups').glob('*.age')))
            for n in ('attachments/item/file', 'sends/item/file'):
                (data / n).write_text('SYNTHETIC_NESTED_UPDATE')
            wait_for(caught_up, 'fallback captures nested edits')
            count = len(list((repo / 'backups').glob('*.age')))
            assert count == initial + 1
            proof['nested_attachment_and_send_edits_batched_once'] = True
            time.sleep(2.5)
            assert len(list((repo / 'backups').glob('*.age'))) == count
            proof['unchanged_periodic_checks_create_no_ciphertext'] = True
            systemctl('stop', mapping[names[0]])
            assert systemctl('is-active', mapping[names[2]], check=False).stdout.strip() == b'inactive'
            assert systemctl('is-active', mapping[names[1]], check=False).stdout.strip() == b'inactive'
            proof['path_stop_stops_timer_and_worker'] = True
            assert not list((root / 'plaintext').iterdir())
            proof['plaintext_staging_cleaned'] = True
        except Exception:
            status = systemctl('show', mapping[names[1]], '--property=Result',
                               '--property=ExecMainStatus', '--property=ActiveState', check=False)
            print('SYNTHETIC_UNIT_STATUS=' + status.stdout.decode().strip(), flush=True)
            journal = subprocess.run(['journalctl', '--user', '-u', mapping[names[1]],
                                      '-n', '15', '--no-pager', '--output=cat'], capture_output=True, timeout=10)
            # Only this disposable synthetic unit; it has no real credentials/data.
            print(journal.stdout.decode(errors='replace'), flush=True)
            raise
        finally:
            systemctl('stop', *mapping.values(), check=False)
            for unit in linked:
                link = runtime / unit.name
                if link.is_symlink() and link.resolve() == unit:
                    link.unlink()
            systemctl('daemon-reload', check=False)
    proof['result'] = 'PASS' if all(v is True for k, v in proof.items()
                                  if k not in ('source_sha256', 'live_vault_touched')) else 'FAIL'
    private = Path.home() / '.local/state/arch-blueprint/vaultwarden-domain3'
    private.mkdir(parents=True, exist_ok=True, mode=0o700)
    target = private / ('native-unit-proof-' + uuid.uuid4().hex + '.json')
    target.write_text(json.dumps(proof, indent=2) + '\n')
    (private / 'latest-unit-proof.json').write_text(json.dumps({'path': str(target)}) + '\n')
    print('VAULT_CHANGE_UNITS_FIXTURE=' + proof['result'] + '; LIVE_VAULT_TOUCHED=NO')
    assert proof['result'] == 'PASS', 'Native source unit verification failed'


if __name__ == '__main__':
    main()
