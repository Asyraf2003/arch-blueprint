#!/usr/bin/env python3
"""One new owner→assembly seam, pinned private code only, synthetic providers.

This does not rerun accepted Docker/phone/barrier/keyring lifecycle suites.
"""
import argparse
import ast
from contextlib import closing, redirect_stdout
import copy
import hashlib
import io
import json
import os
from pathlib import Path
import shutil
import sqlite3
import subprocess
import sys
import tarfile
import tempfile
import types
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'scripts/installer'))
import recovery_staging as assembly
import recovery_kit as kit

VAULT_COMMIT = '0b5adbc90189b74892208cbf51557caa285d8720'
INPUTS_COMMIT = '07ac146ff9a81440b09b132e017754aace682494'


def native(args):
    return subprocess.check_output(args, stderr=subprocess.PIPE, timeout=30)


def load(name, text, filename):
    value = types.ModuleType(name)
    value.__file__ = str(filename)
    exec(compile(text, name, 'exec'), value.__dict__)
    return value


def run(vault_source, inputs_source):
    with tempfile.TemporaryDirectory(prefix='native-owner-assembly-seam-') as temporary:
        root = Path(temporary)
        repo = root / 'owner-code'
        repo.mkdir()
        source = {}
        for name in ('scripts/backup.sh', 'scripts/snapshot.py', 'scripts/restore.py', 'docker-compose.yml'):
            source[name] = native(['git', '-C', str(vault_source), 'show', VAULT_COMMIT + ':' + name])
            path = repo / name
            path.parent.mkdir(exist_ok=True)
            path.write_bytes(source[name])
        restore = load('seam_vault_restore', source['scripts/restore.py'].decode(), repo / 'scripts/restore.py')
        with patch.dict(sys.modules, {'restore': restore}):
            snapshot = load('seam_vault_snapshot', source['scripts/snapshot.py'].decode(), repo / 'scripts/snapshot.py')
        identity = root / 'dummy.agekey'
        native(['age-keygen', '-o', str(identity)])
        recipient = root / 'recipients.txt'
        recipient.write_bytes(native(['age-keygen', '-y', str(identity)]))
        data = root / 'data'
        (data / 'attachments').mkdir(parents=True)
        attachment = b'DUMMY_NATIVE_OWNER_ATTACHMENT'
        (data / 'attachments/item').write_bytes(attachment)
        with closing(sqlite3.connect(data / 'db.sqlite3')) as db:
            db.execute('CREATE TABLE fixture(sha256 TEXT)')
            db.execute('INSERT INTO fixture VALUES (?)', (hashlib.sha256(attachment).hexdigest(),))
            db.commit()
        cid = 'a' * 64
        image = snapshot.re.search(r'image: (\S+)', (repo / 'docker-compose.yml').read_text())[1]
        value = {'Id': cid, 'Image': 'sha256:' + 'b' * 64,
                 'Config': {'Image': image, 'Labels': {'com.docker.compose.service': 'vaultwarden',
                    'com.docker.compose.project': 'dummy', 'com.docker.compose.project.working_dir': str(repo)}},
                 'HostConfig': {'RestartPolicy': {'Name': 'unless-stopped'}, 'AutoRemove': False},
                 'Mounts': [{'Type': 'bind', 'Source': str(data), 'Destination': '/data', 'RW': True}],
                 'State': {'Status': 'exited', 'Running': False, 'StartedAt': 'DUMMY_START',
                           'FinishedAt': 'DUMMY_STOP', 'ExitCode': 0, 'Paused': False, 'Restarting': False, 'OOMKilled': False}}
        def provider(*args):
            if args == ('inspect', cid):
                return json.dumps([copy.deepcopy(value)]).encode()
            if args[:2] == ('ps', '-aq'):
                return (cid + '\n').encode()
            raise AssertionError('No service mutation permitted in this seam fixture')
        with patch.object(snapshot, 'docker', side_effect=provider):
            vault_folder = snapshot.capture(cid, data, recipient, root / 'snapshot-state', True, repo)
        # Actual published emitter/backup generated the receipt and ciphertext.
        stage = root / 'staging'
        stage.mkdir(mode=0o700)
        shutil.copytree(vault_folder, stage / 'vault')
        code = native(['git', '-C', str(inputs_source), 'show', INPUTS_COMMIT + ':keyring_inputs.py']).decode()
        exporter = load('seam_keyring_export', code, root / 'keyring_inputs.py')
        start = native(['git', '-C', str(inputs_source), 'show', INPUTS_COMMIT + ':start']).decode()
        node = next(n for n in ast.parse(start).body if isinstance(n, ast.FunctionDef) and n.name == 'private_write')
        sink = load('seam_private_sink', 'import os,tempfile\nfrom pathlib import Path\n'
                    'class InputError(Exception): pass\n' + ast.get_source_segment(start, node), root / 'sink.py')
        private = root / 'dummy-private'
        private.mkdir(mode=0o700)
        home = root / 'dummy-home'
        path = home / '.local/share/keyrings/login.keyring'
        path.parent.mkdir(parents=True)
        path.write_bytes(exporter.MAGIC + b'DUMMY_ENCRYPTED_NATIVE_BYTES')
        original = exporter.native
        def unlock(args, data=None):
            return b'b' * 64 if args[0] == 'sudo' else original(args, data)
        with patch.object(exporter.sys.stdin, 'isatty', return_value=True), \
                patch.object(exporter, 'native', side_effect=unlock), redirect_stdout(io.StringIO()):
            selected = exporter.stage(private, sink.private_write, stage / 'keyring', identity=identity, home=home)
        assert not (private / 'inputs').exists()
        expected = {'vault': kit.sha(stage / 'vault/snapshot.json'), 'keyring': kit.sha(stage / 'keyring/manifest.json')}
        assert expected['keyring'] == selected['manifest_sha256']
        context = {'revisions': {'blueprint': native(['git', '-C', str(ROOT), 'rev-parse', 'HEAD']).decode().strip(),
                                 'vault': VAULT_COMMIT, 'credentials': INPUTS_COMMIT},
                   'features': ['vault', 'keyring'], 'required_owners': ['vault', 'keyring']}
        candidate = root / 'candidate.age'
        assembly.create(stage, context, expected, [recipient.read_text().strip()], candidate, vault_source)
        kit.inspect(candidate, identity, context)
        kit.promote(candidate, identity, root / 'accepted', context)
        outer = root / 'outer.tar'
        native(['age', '-d', '-i', str(identity), '-o', str(outer), str(candidate)])
        with tarfile.open(outer) as archive:
            receipt = kit.decode(archive.extractfile('payload/vault/snapshot.json').read())
            recovered = root / 'vault.age'
            recovered.write_bytes(archive.extractfile('payload/vault/' + receipt['archive']).read())
            keyring_recovery = root / 'keyring.age'
            keyring_recovery.write_bytes(archive.extractfile('payload/keyring/recovery.age').read())
            assert archive.extractfile('payload/keyring/files/login.keyring').read() == path.read_bytes()
        restore.restore(recovered, identity, root / 'restored', root / 'restore.json')
        assert (root / 'restored/attachments/item').read_bytes() == attachment
        with closing(sqlite3.connect(root / 'restored/db.sqlite3')) as db:
            assert db.execute('SELECT sha256 FROM fixture').fetchone() == (hashlib.sha256(attachment).hexdigest(),)
        assert native(['age', '-d', '-i', str(identity), str(keyring_recovery)]) == b'b' * 64
        print(json.dumps({'native_owner_assembly_seam': 'PASS', 'vault_commit': VAULT_COMMIT,
                          'inputs_commit': INPUTS_COMMIT, 'fixture_sha256': kit.sha(Path(__file__)),
                          'vault_code_sha256': {name: hashlib.sha256(content).hexdigest() for name, content in source.items()},
                          'providers': 'dummy stopped Docker inventory + synthetic keyring unlock/TTY',
                          'real_service_or_items': 'NOT_PROVEN', 'workstation': 'NOT_PROVEN'}, sort_keys=True))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--vault-source', required=True, type=Path)
    parser.add_argument('--inputs-source', required=True, type=Path)
    options = parser.parse_args()
    run(options.vault_source, options.inputs_source)
