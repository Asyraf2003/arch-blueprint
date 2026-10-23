#!/usr/bin/env python3
"""Validate explicitly selected native owner outputs before D1 packaging.

No capture, restore, promotion, transfer or installer activation.
The selected native credentials checker reads its staged inner age identity.
Only explicitly selected owners are read; readiness of live items remains separate.
"""
import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile

import keyring
import recovery_kit as kit
import staged_inputs

SUPPORTED = {'vault', 'keyring'} | staged_inputs.OWNERS
VAULT_CODE = {'scripts/backup.sh', 'scripts/snapshot.py', 'docker-compose.yml'}


def digest(value):
    return isinstance(value, str) and re.fullmatch('[0-9a-f]{64}', value) is not None


def outside_git(path):
    path = kit.safe(path).resolve()
    existing = path if path.is_dir() else path.parent
    while not existing.exists():
        existing = existing.parent
    # Ask native Git, including gitfile/worktree semantics. The sandbox can
    # expose placeholder .git directories that are not actual repositories.
    env = {k: v for k, v in os.environ.items() if k not in
           ('GIT_DIR', 'GIT_WORK_TREE', 'GIT_INDEX_FILE', 'GIT_COMMON_DIR')}
    result = subprocess.run(['git', '-C', str(existing), 'rev-parse', '--is-inside-work-tree', '--is-inside-git-dir'],
                            capture_output=True, timeout=30, env=env)
    kit.require(result.returncode != 0 or b'true' not in result.stdout.splitlines(), 'OUTPUTS_MUST_BE_OUTSIDE_GIT')
    return path


def receipt(path, expected_hash):
    kit.require(digest(expected_hash), 'OWNER_EXPECTATION_INVALID')
    kit.require(path.is_file() and path.stat().st_size <= 1024 * 1024, 'OWNER_RECEIPT_MISSING_OR_LARGE')
    kit.require(kit.sha(path) == expected_hash, 'OWNER_SELECTION_MISMATCH')
    return kit.decode(path.read_bytes())


def vault_output(folder, expected_hash, source, revision):
    value = receipt(folder / 'snapshot.json', expected_hash)
    kit.require(isinstance(value, dict) and set(value) == {'schema', 'generation', 'context', 'image_id',
                'image_ref', 'stopped_at', 'archive', 'archive_sha256', 'source_sha256', 'resume'}
                and type(value['schema']) is int and value['schema'] == 1, 'VAULT_RECEIPT_INVALID')
    kit.require(isinstance(value['generation'], str) and re.fullmatch('[0-9a-f]{32}', value['generation'])
                and isinstance(value['stopped_at'], str) and value['stopped_at'], 'VAULT_BARRIER_RECEIPT_INVALID')
    context = value['context']
    kit.require(isinstance(context, dict) and set(context) == {'container', 'data', 'recipient_sha256', 'repo'}
                and digest(context['container']) and digest(context['recipient_sha256'])
                and all(isinstance(context[k], str) and Path(context[k]).is_absolute()
                        and not any(c in context[k] for c in '\x00\r\n') for k in ('data', 'repo')),
                'VAULT_OWNER_CONTEXT_INVALID')
    kit.require(isinstance(value['image_id'], str) and re.fullmatch('sha256:[0-9a-f]{64}', value['image_id'])
                and value['resume'] in ('native-healthcheck-passed', 'kept-stopped'), 'VAULT_RESUME_RECEIPT_INVALID')
    checksums = value['source_sha256']
    kit.require(isinstance(checksums, dict) and set(checksums) == VAULT_CODE
                and all(digest(v) for v in checksums.values()), 'VAULT_SOURCE_RECEIPT_INVALID')
    # Bind native code bytes to the separately selected Vault context revision.
    # Read only these Git objects; never execute or inspect private repo inputs.
    compose = None
    for name in sorted(VAULT_CODE):
        result = subprocess.run(['git', '-C', str(kit.safe(source)), 'show', revision + ':' + name],
                                capture_output=True, timeout=30)
        kit.require(result.returncode == 0, 'VAULT_SOURCE_OBJECT_MISSING')
        kit.require(hashlib.sha256(result.stdout).hexdigest() == checksums[name], 'VAULT_SOURCE_REVISION_MISMATCH')
        if name == 'docker-compose.yml':
            compose = result.stdout.decode()
    image = re.search(r'^\s+image: (vaultwarden/server@sha256:[0-9a-f]{64})$', compose, re.M)
    kit.require(image and image[1] == value['image_ref'], 'VAULT_IMAGE_REVISION_MISMATCH')
    archive = value['archive']
    kit.require(isinstance(archive, str) and re.fullmatch('vaultwarden-[0-9T-]+\\.tar\\.gz\\.age', archive)
                and digest(value['archive_sha256']), 'VAULT_ARCHIVE_RECEIPT_INVALID')
    kit.require({p.name for p in folder.iterdir()} == {'snapshot.json', archive}, 'VAULT_OUTPUT_LAYOUT_INVALID')
    path = folder / archive
    kit.require(path.is_file() and path.stat().st_size > 0 and kit.sha(path) == value['archive_sha256'],
                'VAULT_ARCHIVE_HASH_MISMATCH')
    # Contents remain opaque; the native Vault restore owner validates them.


def keyring_output(folder, expected_hash):
    value = receipt(folder / 'manifest.json', expected_hash)
    kit.require(isinstance(value, dict) and set(value) == {'schema', 'envelope', 'files', 'recovery_sha256'}
                and type(value['schema']) is int and value['schema'] == 1
                and value['envelope'] == 'private-age-identity-v1', 'KEYRING_MANIFEST_INVALID')
    files = value['files']
    kit.require(isinstance(files, dict) and 0 < len(files) <= 100
                and all(isinstance(name, str) and digest(checksum) for name, checksum in files.items())
                and digest(value['recovery_sha256']), 'KEYRING_FILES_INVALID')
    for name in files:
        kit.artifact_name('keyring/' + name)
    # Reuse the native consumer's existing bytes/hash/header/size checks. Its
    # exporter retains the before/after BUSY guard; this reader never exports.
    keyring.staged(folder)
    actual = {p.relative_to(folder).as_posix() for p in folder.rglob('*') if p.is_file()}
    wanted = {'manifest.json', 'recovery.age', *('files/' + name for name in files)}
    if (folder / 'original-recovery.age').is_file():
        wanted.add('original-recovery.age')
    kit.require(actual == wanted, 'KEYRING_OUTPUT_LAYOUT_INVALID')


def validate(staging, ctx, expected, vault_source=None, credentials_source=None):
    ctx = kit.context(ctx)
    selected = set(ctx['required_owners'])
    kit.require(selected <= SUPPORTED, 'OWNER_ADAPTER_NOT_INTEGRATED')
    kit.require(isinstance(expected, dict) and set(expected) == selected
                and all(digest(v) for v in expected.values()), 'OWNER_EXPECTATION_INVALID')
    kit.require({p.name for p in staging.iterdir()} == selected, 'OWNER_SET_MISMATCH')
    if 'vault' in selected:
        kit.require(vault_source is not None, 'VAULT_SOURCE_REQUIRED')
        vault_output(staging / 'vault', expected['vault'], vault_source, ctx['revisions']['vault'])
    if 'keyring' in selected:
        keyring_output(staging / 'keyring', expected['keyring'])
    for owner in sorted(selected & staged_inputs.OWNERS):
        staged_inputs.validate(owner, staging / owner, ctx, expected[owner], credentials_source)
    return ctx


def create(staging, ctx, expected, recipients, candidate, vault_source=None, credentials_source=None):
    staging, candidate = outside_git(staging), outside_git(candidate)
    kit.require(staging.is_dir(), 'STAGING_MISSING')
    kit.require(not candidate.exists(), 'CANDIDATE_EXISTS')
    kit.require(not candidate.is_relative_to(staging), 'STAGING_OUTPUT_OVERLAP')
    ctx = kit.context(ctx)
    kit.require(set(ctx['required_owners']) <= SUPPORTED, 'OWNER_ADAPTER_NOT_INTEGRATED')
    kit.require(staging.stat().st_uid == os.geteuid() and staging.stat().st_mode & 0o077 == 0,
                'STAGING_NOT_PRIVATE')
    before = kit.inventory(staging)
    hashes = {name: kit.sha(staging / name) for name, info in before.items() if stat.S_ISREG(info[2])}
    candidate.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    # The only published result is D1's encrypted candidate. Plaintext scratch
    # copies remain private and disappear on success or failure.
    with tempfile.TemporaryDirectory(prefix='.owner-assembly-', dir=candidate.parent) as temporary:
        folder = Path(temporary)
        copied = folder / 'staging'
        copied.mkdir(mode=0o700)
        for name, info in before.items():
            if name == '.':
                continue
            source, target = kit.safe(staging / name), copied / name
            kit.require(kit.stable(source.stat()) == info, 'OWNER_STAGING_CHANGED')
            if stat.S_ISDIR(info[2]):
                target.mkdir(mode=0o700)
            else:
                shutil.copyfile(source, target)
                target.chmod(0o600)
                kit.require(kit.sha(target) == hashes[name], 'OWNER_STAGING_CHANGED')
        kit.require(kit.inventory(staging) == before and
                    all(kit.sha(staging / name) == checksum for name, checksum in hashes.items()), 'OWNER_STAGING_CHANGED')
        validate(copied, ctx, expected, vault_source, credentials_source)
        return kit.create(copied, ctx, recipients, candidate)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--staging', required=True, type=Path)
    parser.add_argument('--context', required=True, type=Path)
    parser.add_argument('--expected-owners', required=True, type=Path)
    parser.add_argument('--vault-source', type=Path)
    parser.add_argument('--credentials-source', type=Path)
    parser.add_argument('--recipient', action='append', required=True)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    try:
        create(args.staging, kit.decode(kit.safe(args.context).read_bytes()),
               kit.decode(kit.safe(args.expected_owners).read_bytes()), args.recipient, args.output,
               args.vault_source, args.credentials_source)
        print('NATIVE_OWNER_CANDIDATE=CREATED (selected owners only; full recovery readiness separate)')
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        tag = str(error) if isinstance(error, kit.KitError) else type(error).__name__
        print('RECOVERY_STAGING=FAIL (' + tag + ')', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
