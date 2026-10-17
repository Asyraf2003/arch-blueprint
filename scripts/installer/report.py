#!/usr/bin/env python3
"""Evidence-only aggregation. Missing categories can never produce READY."""
from datetime import datetime, timezone
import json
import os
import re
from pathlib import Path
import sys
import tempfile

CATEGORIES = ('BOOT', 'SECURITY', 'ACCOUNTS', 'PACKAGES', 'OPENBOX', 'FEATURES',
              'VAULT', 'PROJECTS', 'PRIVATE_ENV', 'UPDATE_COMPATIBILITY')


REQUIRED_CHECKS = {
    'EXTERNAL_DEPENDENCIES': 'OPENBOX',
    'TARGET_IDENTITY': 'BOOT',
    'ROOT_LUKS': 'BOOT',
    'DIRECT_UKI_BOOT': 'BOOT',
    'UKI_KERNEL_MATCH': 'BOOT',
    'SECURE_BOOT_ENABLED': 'SECURITY',
    'SIGNED_BOOT_ARTIFACTS': 'SECURITY',
    'TPM_ENROLLMENT': 'SECURITY',
    'TPM_REBOOTED': 'SECURITY',
    'PAM_HOWDY_SEMANTICS': 'SECURITY',
    'PRIVATE_PERMISSIONS': 'SECURITY',
    'AUTH_AND_RECOVERY_BEHAVIOR': 'SECURITY',
    'ACCOUNT_POLICY': 'ACCOUNTS',
    'GUEST_NOSUDO': 'ACCOUNTS',
    'GUEST_DESKTOP_BEHAVIOR': 'ACCOUNTS',
    'INSTALLER_DEPENDENCIES': 'PACKAGES',
    'NATIVE_MANIFEST': 'PACKAGES',
    'AUR_MANIFEST': 'PACKAGES',
    'DEVELOPER_PROVIDERS': 'PACKAGES',
    'DEV_DATABASE': 'PACKAGES',
    'CANONICAL_PAYLOADS': 'OPENBOX',
    'GRAPHICAL_SESSION': 'OPENBOX',
    'SOURCE_CLEAN': 'FEATURES',
    'HOST_RECONCILE': 'FEATURES',
    'SSH_IDENTITY': 'FEATURES',
    'ACCEPTED_HARDWARE_BEHAVIOR': 'FEATURES',
    'VAULT_RESTORE_CHECKPOINT': 'VAULT',
    'VAULT_HEALTH': 'VAULT',
    'GITHUB_AUTH': 'PROJECTS',
    'PROJECT_RECOVERY': 'PROJECTS',
    'MAINTENANCE_WORKTREE': 'PROJECTS',
    'PRIVATE_RECOVERY': 'PRIVATE_ENV',
    'POST_UPDATE_RUNTIME': 'UPDATE_COMPATIBILITY',
}


def summarize(checks):
    checks = [dict(c) for c in checks]
    for name, category in REQUIRED_CHECKS.items():
        if not any(c['name'] == name and c['category'] == category for c in checks):
            checks.append({'category': category, 'name': name, 'status': 'UNVERIFIED'})
    categories = {}
    for category in CATEGORIES:
        values = [c['status'] for c in checks if c['category'] == category]
        categories[category] = ('FAIL' if 'FAIL' in values else
                                'UNVERIFIED' if not values or any(v != 'PASS' for v in values)
                                else 'PASS')
    final = ('READY' if all(v == 'PASS' for v in categories.values()) else
             'FAILED' if any(v == 'FAIL' for v in categories.values()) else 'PARTIAL')
    return {'schema_version': 1, 'generated_at': datetime.now(timezone.utc).isoformat(),
            'categories': categories, 'checks': checks, 'final': final,
            'scope': 'Selected canonical revision and installed package set; runtime checks plus explicit physical acceptance. No future update immunity or 100% identity claim.'}


def atomic(path, content):
    fd, temporary = tempfile.mkstemp(dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


def write(findings, state, context=None):
    context = context or {}
    if not isinstance(context, dict):
        raise ValueError('Report context must be an object')
    patterns = {'revision': r'[0-9a-f]{40}', 'tree': r'[0-9a-f]{40}',
                'boot_id': r'[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}',
                'package_set_sha256': r'[0-9a-f]{64}'}
    if any(key not in patterns or not isinstance(value, str) or not re.fullmatch(patterns[key], value)
           for key, value in context.items()):
        raise ValueError('Invalid report context')
    checks = []
    for line in findings.read_text().splitlines():
        category, name, status = line.split('\t')
        if category not in CATEGORIES or status not in ('PASS', 'FAIL', 'UNVERIFIED'):
            raise ValueError('Invalid evidence record')
        if any(c['name'] == name for c in checks):
            raise ValueError('Duplicate evidence record')
        checks.append({'category': category, 'name': name, 'status': status})
    report = summarize(checks)
    report['context'] = context
    checks = report['checks']
    text = ''.join(f'{key.upper()}={value}\n' for key, value in context.items())
    text += ''.join(f"{c['name']}={c['status']}\n" for c in checks)
    text += ''.join(f'{key}: {value}\n' for key, value in report['categories'].items())
    text += f"REPORT_FAIL={sum(c['status'] == 'FAIL' for c in checks)}\n"
    text += f"REPORT_PENDING={sum(c['status'] == 'UNVERIFIED' for c in checks)}\n"
    text += f"FINAL: {report['final']}\n"
    if report['final'] == 'READY':
        text += 'Welcome asyraf to Arch Linux\n'
    else:
        text += 'ARCH_BLUEPRINT=NOT_YET_100_PERCENT_VERIFIED\n'
    atomic(state / 'installation-report.json', json.dumps(report, indent=2) + '\n')
    atomic(state / 'installation-report.txt', text)
    print(text, end='')
    return report['final'] == 'READY'


if __name__ == '__main__':
    try:
        context = json.loads(Path(sys.argv[3]).read_text()) if len(sys.argv) > 3 else {}
        ready = write(Path(sys.argv[1]), Path(sys.argv[2]), context)
    except (OSError, ValueError, IndexError):
        sys.exit('REPORT=FAIL (invalid or incomplete evidence)')
    sys.exit(0 if ready else 1)
