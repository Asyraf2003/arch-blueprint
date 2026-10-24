#!/usr/bin/env python3
"""Native noninteractive opening for an enrolled PC/phone pair.

Routine key material stays in private local/app storage outside Git and travels
only over the authenticated paired transport. The passphrase capsule remains
an independent emergency recipient; normal operations never unlock it.
"""
import argparse
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile

import recovery_kit as kit
import recovery_opening as emergency
from recovery_staging import outside_git

FILES = {'identity.txt', 'recipient.txt', 'manifest.json'}
PURPOSE = 'paired-device-opening-v1'


def inspect(folder, expected_manifest):
    folder = outside_git(folder)
    kit.require(folder.is_dir() and folder.stat().st_uid == os.geteuid()
                and folder.stat().st_mode & 0o077 == 0, 'PAIRED_OPENING_NOT_PRIVATE')
    kit.require(isinstance(expected_manifest, str) and re.fullmatch('[0-9a-f]{64}', expected_manifest),
                'PAIRED_OPENING_EXPECTATION_REQUIRED')
    kit.require({p.name for p in folder.iterdir()} == FILES, 'PAIRED_OPENING_LAYOUT_INVALID')
    for name in FILES:
        path = kit.safe(folder / name)
        info = path.stat()
        kit.require(stat.S_ISREG(info.st_mode) and info.st_uid == os.geteuid()
                    and info.st_mode & 0o077 == 0 and 0 < info.st_size <= 4096,
                    'PAIRED_OPENING_FILE_INVALID')
    manifest = folder / 'manifest.json'
    kit.require(kit.sha(manifest) == expected_manifest, 'PAIRED_OPENING_SELECTION_MISMATCH')
    value = kit.decode(manifest.read_bytes())
    kit.require(isinstance(value, dict) and set(value) == {'schema', 'purpose', 'recipient',
                'emergency_recipient', 'emergency_manifest_sha256', 'files'}
                and type(value['schema']) is int and value['schema'] == 1 and value['purpose'] == PURPOSE,
                'PAIRED_OPENING_MANIFEST_INVALID')
    for name in ('recipient', 'emergency_recipient'):
        kit.require(isinstance(value[name], str) and re.fullmatch('age1[0-9a-z]{58}', value[name]),
                    'PAIRED_OPENING_RECIPIENT_INVALID')
    kit.require(value['recipient'] != value['emergency_recipient']
                and isinstance(value['emergency_manifest_sha256'], str)
                and re.fullmatch('[0-9a-f]{64}', value['emergency_manifest_sha256']),
                'PAIRED_OPENING_EMERGENCY_BINDING_INVALID')
    kit.require(isinstance(value['files'], dict) and set(value['files']) == {'identity.txt', 'recipient.txt'}
                and all(kit.sha(folder / n) == checksum for n, checksum in value['files'].items()),
                'PAIRED_OPENING_HASH_MISMATCH')
    kit.require((folder / 'recipient.txt').read_bytes() == (value['recipient'] + '\n').encode(),
                'PAIRED_OPENING_RECIPIENT_MISMATCH')
    public = emergency.native(['age-keygen', '-y', str(folder / 'identity.txt')]).decode().strip()
    kit.require(public == value['recipient'], 'PAIRED_OPENING_NATIVE_IDENTITY_MISMATCH')
    return value


def verify(folder, expected_manifest):
    value = inspect(folder, expected_manifest)
    with tempfile.TemporaryDirectory(prefix='paired-opening-check-') as temporary:
        root = Path(temporary)
        plain, encrypted, restored = (root / n for n in ('probe', 'probe.age', 'restored'))
        wanted = os.urandom(64)
        emergency.private_write(plain, wanted)
        emergency.native(['age', '--recipient', value['recipient'], '--recipient', value['emergency_recipient'],
                          '--output', str(encrypted), str(plain)])
        emergency.native(['age', '--decrypt', '--identity', str(kit.safe(folder) / 'identity.txt'),
                          '--output', str(restored), str(encrypted)])
        kit.require(restored.read_bytes() == wanted, 'PAIRED_OPENING_NATIVE_CHECK_FAILED')
    kit.require(inspect(folder, expected_manifest) == value, 'PAIRED_OPENING_CHANGED')
    return value


def publish(source, destination, expected_manifest):
    """After authenticated transfer: stable private copy, then exclusive sink."""
    source, destination = outside_git(source), outside_git(destination)
    if destination.exists():
        inspect(destination, expected_manifest)  # Same selected key: reuse, never rotate.
        return expected_manifest
    inspect(source, expected_manifest)
    destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with tempfile.TemporaryDirectory(prefix='.paired-copy-', dir=destination.parent) as temporary:
        copied = Path(temporary)
        for name in FILES:
            shutil.copyfile(kit.safe(source / name), copied / name)
            (copied / name).chmod(0o600)
        verify(copied, expected_manifest)
        destination.mkdir(mode=0o700)
        reserved = destination.stat()
        try:
            # Manifest last; incomplete data never becomes an enrolled identity.
            for name in ('identity.txt', 'recipient.txt', 'manifest.json'):
                with (copied / name).open('rb') as stream:
                    os.fsync(stream.fileno())
                kit.publish_exclusive(copied / name, destination / name)
            kit.sync_directory(destination)
            kit.sync_directory(destination.parent)
            inspect(destination, expected_manifest)
        except BaseException:
            if destination.exists() and not destination.is_symlink():
                now = destination.stat()
                if (now.st_dev, now.st_ino) == (reserved.st_dev, reserved.st_ino):
                    shutil.rmtree(destination)
            raise
    return expected_manifest


def enroll(destination, emergency_folder, expected_emergency):
    destination = outside_git(destination)
    kit.require(not destination.exists(), 'PAIRED_OPENING_DESTINATION_EXISTS')
    fallback = emergency.inspect(emergency_folder, expected_emergency)
    destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with tempfile.TemporaryDirectory(prefix='.paired-enroll-', dir=destination.parent) as temporary:
        root = Path(temporary)
        emergency.native(['age-keygen', '--output', str(root / 'identity.txt')])
        (root / 'identity.txt').chmod(0o600)
        recipient = emergency.native(['age-keygen', '-y', str(root / 'identity.txt')]).decode().strip()
        emergency.private_write(root / 'recipient.txt', (recipient + '\n').encode())
        value = {'schema': 1, 'purpose': PURPOSE, 'recipient': recipient,
                 'emergency_recipient': fallback['recipient'], 'emergency_manifest_sha256': expected_emergency,
                 'files': {n: kit.sha(root / n) for n in ('identity.txt', 'recipient.txt')}}
        emergency.private_write(root / 'manifest.json', kit.encoded(value))
        checksum = kit.sha(root / 'manifest.json')
        emergency.inspect(emergency_folder, expected_emergency)
        publish(root, destination, checksum)
    return checksum


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('enroll', 'verify', 'recipients', 'publish'))
    parser.add_argument('--paired', type=Path, required=True)
    parser.add_argument('--expected-manifest')
    parser.add_argument('--emergency', type=Path)
    parser.add_argument('--expected-emergency')
    parser.add_argument('--source', type=Path)
    args = parser.parse_args()
    try:
        if args.action == 'enroll':
            kit.require(args.emergency is not None, 'EMERGENCY_OPENING_REQUIRED')
            checksum = enroll(args.paired, args.emergency, args.expected_emergency)
            print('PAIRED_OPENING=ENROLLED\nMANIFEST_SHA256=' + checksum)
        elif args.action == 'publish':
            kit.require(args.source is not None, 'PAIRED_SOURCE_REQUIRED')
            publish(args.source, args.paired, args.expected_manifest)
            print('PAIRED_OPENING=PUBLISHED')
        else:
            value = (inspect if args.action == 'recipients' else verify)(args.paired, args.expected_manifest)
            if args.action == 'recipients':
                print(value['recipient'] + '\n' + value['emergency_recipient'])
            else:
                print('PAIRED_OPENING=VERIFIED')
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        tag = str(error) if isinstance(error, kit.KitError) else type(error).__name__
        print('PAIRED_OPENING=FAIL (' + tag + '); values withheld', file=sys.stderr)
        return 1
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
