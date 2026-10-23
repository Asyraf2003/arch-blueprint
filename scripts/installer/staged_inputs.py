#!/usr/bin/env python3
"""Finite offline validators for already staged credential/recovery/project input.

No live discovery/export, Git input writes, provider login or target apply.
Native application/database snapshots must be completed before staging files.
"""
import argparse
import configparser
import hashlib
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile

import project_inputs
import recovery
import recovery_kit as kit

OWNERS = {'credentials', 'recovery', 'projects'}
CODE = ('start', 'installer_source.py', 'recovery_inputs.py', 'keyring_inputs.py')


def hashes(folder):
    files = {}
    for path in sorted(folder.rglob('*')):
        kit.safe(path)
        info = path.stat()
        kit.require(stat.S_ISDIR(info.st_mode) or stat.S_ISREG(info.st_mode), 'INPUT_FILE_TYPE_INVALID')
        if path.is_file() and path != folder / 'manifest.json':
            files[path.relative_to(folder).as_posix()] = kit.sha(path)
    return files


def exact(folder, names):
    kit.require(set(hashes(folder)) == set(names), 'INPUT_OWNER_LAYOUT_INVALID')


def json_input(path):
    kit.require(path.is_file() and path.stat().st_size <= 2 * 1024 * 1024, 'INPUT_JSON_MISSING_OR_LARGE')
    return kit.decode(path.read_bytes())


def credentials(folder, revision, source):
    exact(folder, {'inputs/credentials.json', 'inputs/vault/identity.txt'})
    json_input(folder / 'inputs/credentials.json')  # Duplicate keys fail before native loading.
    kit.require(source is not None, 'CREDENTIALS_SOURCE_REQUIRED')
    # Execute only the separately selected private owner's Git code objects.
    # Never execute working-tree edits or copy that repository's actual inputs.
    with tempfile.TemporaryDirectory(prefix='credential-owner-code-') as temporary:
        code = Path(temporary)
        for name in CODE:
            result = subprocess.run(['git', '-C', str(kit.safe(source)), 'show', revision + ':' + name],
                                    capture_output=True, timeout=30)
            kit.require(result.returncode == 0 and len(result.stdout) <= 1024 * 1024, 'CREDENTIALS_SOURCE_OBJECT_MISSING')
            (code / name).write_bytes(result.stdout)
        driver = ('import importlib.machinery,importlib.util,pathlib,sys\n'
                  'loader=importlib.machinery.SourceFileLoader("selected_credentials_owner",sys.argv[1])\n'
                  'spec=importlib.util.spec_from_loader(loader.name,loader)\n'
                  'app=importlib.util.module_from_spec(spec);loader.exec_module(app)\n'
                  'sys.exit(app.check(pathlib.Path(sys.argv[2])))\n')
        result = subprocess.run([sys.executable, '-B', '-c', driver, str(code / 'start'), str(folder)],
                                env={**os.environ, 'PYTHONPATH': str(code)},
                                capture_output=True, timeout=60)
        kit.require(result.returncode == 0, 'CREDENTIALS_NATIVE_CHECK_FAILED')


def recovery_files(folder, ctx):
    value = json_input(folder / 'inputs/recovery.json')
    kit.require(isinstance(value, dict) and set(value) == {'schema', 'ssh_passphrase', 'artifacts'}
                and type(value['schema']) is int and value['schema'] == 1
                and isinstance(value['artifacts'], dict) and set(value['artifacts']) == set(recovery.COMPONENTS),
                'RECOVERY_MAPPING_INVALID')
    mapping = recovery.mapping(folder)
    wanted = {'inputs/recovery.json'}
    for name, selected in mapping['artifacts'].items():
        if selected['kind'] == 'vault-note':
            kit.require(set(selected) == {'kind', 'item_id'} and
                        {'vault', 'credentials'} <= set(ctx['required_owners']), 'RECOVERY_VAULT_DEPENDENCY_MISSING')
            continue  # Native post-restore client owns access to this selected note.
        kit.require(set(selected) == {'kind', 'path'}, 'RECOVERY_FILE_MAPPING_INVALID')
        path = selected['path']
        kit.artifact_name('recovery/' + path)
        content, _ = recovery.source(name, folder, folder)  # File path only; no provider access.
        if name == 'ssh_key':
            result = subprocess.run(['ssh-keygen', '-E', 'sha256', '-lf', str(folder / path)],
                                    capture_output=True, timeout=30)
            kit.require(result.returncode == 0, 'SSH_NATIVE_FORMAT_INVALID')
        else:
            try:
                recovery.rclone_binding(content)
            except configparser.Error:
                raise kit.KitError('RCLONE_NATIVE_FORMAT_INVALID') from None
        wanted.add(path)
    exact(folder, wanted)


def projects(folder):
    path = folder / 'inputs/projects.json'
    value = json_input(path)
    kit.require(isinstance(value, dict) and type(value.get('schema')) is int, 'PROJECT_MAPPING_INVALID')
    _, mappings = project_inputs.compile_inputs(path)
    wanted = {'inputs/projects.json'}
    for _, source, destination in mappings:
        kit.artifact_name('projects/' + source)
        kit.require(not any(c in source + destination for c in '\t\r\n\x00'), 'PROJECT_MAPPING_CONTROL_CHARACTER')
        kit.artifact_name('projects/' + destination)
        name = 'files/' + destination
        staged = folder / name
        kit.require(staged.is_file() and staged.stat().st_size > 0, 'PROJECT_STAGED_FILE_MISSING')
        wanted.add(name)
    exact(folder, wanted)


def content(owner, folder, ctx, credentials_source=None):
    if owner == 'credentials':
        credentials(folder, ctx['revisions']['credentials'], credentials_source)
    elif owner == 'recovery':
        recovery_files(folder, ctx)
    elif owner == 'projects':
        projects(folder)
    else:
        raise kit.KitError('INPUT_OWNER_INVALID')


def validate(owner, folder, ctx, expected_hash, credentials_source=None):
    path = folder / 'manifest.json'
    kit.require(path.is_file() and path.stat().st_size <= 1024 * 1024, 'INPUT_MANIFEST_MISSING_OR_LARGE')
    kit.require(kit.sha(path) == expected_hash, 'OWNER_SELECTION_MISMATCH')
    value = kit.decode(path.read_bytes())
    kit.require(isinstance(value, dict) and set(value) == {'schema', 'owner', 'revision', 'files'}
                and type(value['schema']) is int and value['schema'] == 1 and value['owner'] == owner
                and value['revision'] == ctx['revisions']['credentials'], 'INPUT_MANIFEST_CONTEXT_MISMATCH')
    kit.require(isinstance(value['files'], dict) and value['files'] == hashes(folder), 'INPUT_MANIFEST_HASH_MISMATCH')
    content(owner, folder, ctx, credentials_source)


def seal(owner, folder, ctx, credentials_source=None):
    """Receipt for explicitly prepared data only; no source scanning/capture."""
    # Import locally to avoid a module cycle; reuse the same outside-Git guard.
    import recovery_staging
    folder = recovery_staging.outside_git(folder)
    ctx = kit.context(ctx)
    kit.require(owner in OWNERS and owner in ctx['required_owners'], 'INPUT_OWNER_NOT_SELECTED')
    kit.require(folder.is_dir() and folder.stat().st_uid == os.geteuid()
                and folder.stat().st_mode & 0o077 == 0, 'INPUT_STAGING_NOT_PRIVATE')
    manifest = folder / 'manifest.json'
    kit.require(not manifest.exists(), 'INPUT_MANIFEST_EXISTS')
    before = hashes(folder)
    content(owner, folder, ctx, credentials_source)
    kit.require(hashes(folder) == before, 'INPUT_CHANGED_DURING_VALIDATION')
    value = {'schema': 1, 'owner': owner, 'revision': ctx['revisions']['credentials'], 'files': before}
    encoded = kit.encoded(value)
    kit.require(len(encoded) <= 1024 * 1024, 'INPUT_MANIFEST_TOO_LARGE')
    # D1 only accepts the separately selected hash; a partial manifest is never
    # accepted. Publish exclusive and keep every existing receipt intact.
    with tempfile.TemporaryDirectory(prefix='.input-receipt-', dir=folder.parent) as temporary:
        ready = Path(temporary) / 'manifest.json'
        with ready.open('xb') as output:
            os.fchmod(output.fileno(), 0o600)
            output.write(encoded)
            output.flush()
            os.fsync(output.fileno())
        kit.require(hashes(folder) == before, 'INPUT_CHANGED_DURING_VALIDATION')
        os.link(ready, manifest)
        kit.sync_directory(folder)
    return hashlib.sha256(encoded).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--owner', choices=sorted(OWNERS), required=True)
    parser.add_argument('--staging', type=Path, required=True)
    parser.add_argument('--context', type=Path, required=True)
    parser.add_argument('--credentials-source', type=Path)
    args = parser.parse_args()
    try:
        checksum = seal(args.owner, args.staging, kit.decode(kit.safe(args.context).read_bytes()), args.credentials_source)
        print('INPUT_OWNER_STAGING=SEALED\nMANIFEST_SHA256=' + checksum)
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError):
        print('INPUT_OWNER_STAGING=FAIL; values withheld, existing inputs preserved', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
