#!/usr/bin/env python3
"""Describe the selected source; no target/provider probing or mutation."""
import json
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]


def describe(root=ROOT):
    data = json.loads((root / 'scripts/installer/source.json').read_text())
    if data.get('schema') != 1 or data.get('entrypoint') != 'install':
        raise ValueError('source contract')
    if not re.fullmatch(r'[0-9a-f]{40}', data.get('origin_commit', '')):
        raise ValueError('origin')
    pending = data.get('assembly_pending')
    if not isinstance(pending, list) or any(not isinstance(x, str) or not re.fullmatch(r'[a-z][a-z0-9-]+', x) for x in pending):
        raise ValueError('assembly')
    if data.get('failure_policy') != 'continue-independent-and-summarize':
        raise ValueError('failure policy')
    revision = subprocess.run(['git', '-C', str(root), 'rev-parse', 'HEAD'],
                              capture_output=True, text=True, check=True).stdout.strip()
    if not re.fullmatch(r'[0-9a-f]{40}', revision):
        raise ValueError('revision')
    return {
        'schema': 1, 'kind': 'arch-blueprint-installer',
        'revision': revision, 'entrypoint': data['entrypoint'],
        'implementation': data['implementation'], 'origin_commit': data['origin_commit'],
        'failure_policy': data['failure_policy'], 'assembly_pending': pending,
        'foundation_connected': 'iso-boot-resume' not in pending,
        'packages_connected': not any(x in pending for x in ('iso-boot-resume', 'native-aur-local-packages')),
        'files_connected': not any(x in pending for x in ('iso-boot-resume', 'native-aur-local-packages', 'fresh-file-materialization')),
        'services_connected': not any(x in pending for x in ('iso-boot-resume', 'native-aur-local-packages', 'fresh-file-materialization', 'native-services')),
        'vault_connected': not any(x in pending for x in ('iso-boot-resume', 'native-aur-local-packages', 'fresh-file-materialization', 'native-services', 'two-repository-vault-recovery')),
        'keyring_connected': not any(x in pending for x in ('iso-boot-resume', 'native-aur-local-packages', 'fresh-file-materialization', 'native-services', 'two-repository-vault-recovery', 'ssh-rclone-keyring-recovery', 'native-keyring-recovery')),
        'recovery_connected': not any(x in pending for x in ('iso-boot-resume', 'native-aur-local-packages', 'fresh-file-materialization', 'native-services', 'two-repository-vault-recovery', 'ssh-rclone-keyring-recovery', 'ssh-rclone-recovery')),
        'auth_connected': 'native-face-auth' not in pending and 'camera' in data.get('assets_connected', []),
        'providers_connected': 'providers-and-projects' not in pending,
        'projects_connected': 'providers-and-projects' not in pending,
        'paired_recovery_connected': data.get('paired_recovery_connected') is True,
        'workstation_proven': False,
        'assets_connected': data.get('assets_connected', []),
    }


def main(args=None):
    args = sys.argv[1:] if args is None else args
    try:
        data = describe()
        if args == ['describe']:
            print(json.dumps(data, sort_keys=True))
            return 0
        if args == ['require-auth']:
            if not data['auth_connected']:
                print('ARCH_INSTALL=FAIL: native auth not connected', file=sys.stderr)
                return 2
            return main(['require-asset', 'camera'])
        if len(args) == 2 and args[0] == 'require-asset':
            if args[1] not in data['assets_connected']:
                print('ARCH_INSTALL=FAIL: asset owner not connected', file=sys.stderr)
                return 2
            return main(['require-files'])
        if args in (['require-assembled'], ['require-foundation'], ['require-packages'], ['require-files'], ['require-services'], ['require-vault'], ['require-recovery'], ['require-keyring']):
            boundaries = ('iso-boot-resume',)
            if args in (['require-packages'], ['require-files'], ['require-services'], ['require-vault'], ['require-recovery'], ['require-keyring']):
                boundaries += ('native-aur-local-packages',)
            if args in (['require-files'], ['require-services'], ['require-vault'], ['require-recovery'], ['require-keyring']):
                boundaries += ('fresh-file-materialization',)
            if args in (['require-services'], ['require-vault'], ['require-recovery'], ['require-keyring']):
                boundaries += ('native-services',)
            if args in (['require-vault'], ['require-recovery'], ['require-keyring']):
                boundaries += ('two-repository-vault-recovery',)
            if args == ['require-keyring']:
                boundaries += ('ssh-rclone-keyring-recovery', 'native-keyring-recovery')
            if args == ['require-recovery']:
                boundaries += ('ssh-rclone-keyring-recovery', 'ssh-rclone-recovery')
            pending = data['assembly_pending'] if args == ['require-assembled'] else [x for x in data['assembly_pending'] if x in boundaries]
            if pending:
                print('ARCH_INSTALL=FAIL: assembly pending: ' + ', '.join(pending), file=sys.stderr)
                return 2
            return 0
        return 64
    except (OSError, ValueError, TypeError, subprocess.CalledProcessError):
        print('ARCH_INSTALL=FAIL: source contract unavailable or invalid', file=sys.stderr)
        return 2


if __name__ == '__main__':
    raise SystemExit(main())
