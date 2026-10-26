#!/usr/bin/env python3
"""Finite five-owner input consumer for the existing installer.

Code stays in a pinned private Git checkout; newly recovered input stays in a
separate private tree. Native feature owners still perform every target apply.
"""
import argparse
import ctypes
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

import paired_opening as paired
import recovery_opening as emergency
import recovery_kit as kit
import recovery_staging as staging

PROFILE = 'inputs/android-pair.json'
MARKER = 'recovery-view.json'
PRIVATE_URL = 'https://github.com/Asyraf2003/arch-credentials.git'
VAULT_URL = 'https://github.com/Asyraf2003/vault.git'
ROOT = Path(__file__).resolve().parents[2]
CONTROLLED = ('inputs/credentials.json', 'inputs/vault/identity.txt', 'inputs/recovery.json',
              'inputs/recovery/', 'inputs/projects.json', 'inputs/keyring/')


def publish_directory(source, destination):
    """Arch-native atomic publication, including refusal of an empty foreign dir."""
    directories = [source]
    for path in sorted(source.rglob('*')):
        kit.safe(path)
        if path.is_dir():
            directories.append(path)
        else:
            with path.open('rb') as stream:
                os.fsync(stream.fileno())
    for path in reversed(directories):
        kit.sync_directory(path)
    libc = ctypes.CDLL(None, use_errno=True)
    rename = libc.renameat2
    rename.argtypes = (ctypes.c_int, ctypes.c_char_p, ctypes.c_int, ctypes.c_char_p, ctypes.c_uint)
    rename.restype = ctypes.c_int
    if rename(-100, os.fsencode(source), -100, os.fsencode(destination), 1):
        code = ctypes.get_errno()
        raise OSError(code, 'Exclusive recovery publication failed')
    kit.sync_directory(destination.parent)


def copy_exclusive(source, destination):
    """Publish a fully flushed file; a power loss cannot expose half its bytes."""
    kit.private_directories(destination.parent)
    # A killed writer must not leave scratch names inside an exact-layout
    # device/opening bundle, where a retry would correctly reject extra files.
    fd, name = tempfile.mkstemp(prefix='.recovery-copy-', dir=destination.parent.parent)
    temporary = Path(name)
    try:
        with os.fdopen(fd, 'wb') as stream, kit.safe(source).open('rb') as incoming:
            os.fchmod(stream.fileno(), 0o600)
            shutil.copyfileobj(incoming, stream)
            stream.flush(); os.fsync(stream.fileno())
        kit.publish_exclusive(temporary, kit.safe(destination))
        kit.sync_directory(destination.parent)
    finally:
        temporary.unlink(missing_ok=True)


def git(root, *args, token=''):
    env = {**os.environ, 'GIT_TERMINAL_PROMPT': '0'}
    if token:
        env['GH_TOKEN'] = token
    result = subprocess.run(['git', '-c', 'safe.directory=' + str(root),
                             '-c', 'credential.helper=', '-c', 'credential.helper=!gh auth git-credential',
                             '-C', str(root), *args], env=env, capture_output=True, timeout=300)
    kit.require(result.returncode == 0, 'RECOVERY_CODE_GIT_FAILED')
    return result.stdout


def origin(root, expected):
    actual = git(root, 'remote', 'get-url', 'origin').decode().strip()
    ssh = expected.replace('https://github.com/', 'git@github.com:')
    kit.require(actual in (expected, expected.removesuffix('.git'), ssh, ssh.removesuffix('.git')),
                'RECOVERY_CODE_ORIGIN_MISMATCH')


def selected(code):
    code = kit.safe(code).resolve()
    origin(code, PRIVATE_URL)
    revision = git(code, 'rev-parse', 'HEAD').decode().strip()
    git(code, 'diff', '--exit-code', 'HEAD', '--')
    # Read the selected committed policy, never a self-declared package policy.
    profile = kit.decode(git(code, 'show', revision + ':' + PROFILE))
    selection = profile.get('kit')
    kit.require(profile.get('schema') == 1 and isinstance(selection, dict), 'RECOVERY_PROFILE_REQUIRED')
    context = kit.profile_context(selection['context'])
    kit.require(set(context['required_owners']) == kit.OWNERS and
                isinstance(selection.get('sha256'), str) and re.fullmatch('[0-9a-f]{64}', selection['sha256']),
                'COMPLETE_RECOVERY_SELECTION_REQUIRED')
    return code, revision, profile, context


def files(root):
    result = {}
    for path in sorted(root.rglob('*')):
        relative = path.relative_to(root).as_posix()
        if relative == MARKER or relative == 'checkouts' or relative.startswith('checkouts/'):
            continue
        kit.safe(path)
        kit.require(path.is_dir() or path.is_file(), 'RECOVERY_VIEW_FILE_TYPE')
        kit.require(path.stat().st_mode & 0o077 == 0, 'RECOVERY_VIEW_NOT_PRIVATE')
        if path.is_file():
            result[relative] = kit.sha(path)
    return result


def view_code(root, marker):
    relative = marker.get('code_relative')
    kit.require(isinstance(relative, str) and not Path(relative).is_absolute(), 'RECOVERY_CODE_LOCATION_INVALID')
    return kit.safe(root / relative).resolve()


def validate_view(root, repo=ROOT):
    root = paired.outside_git(root)
    kit.require(root.is_dir() and root.stat().st_mode & 0o077 == 0, 'RECOVERY_VIEW_NOT_PRIVATE')
    marker = kit.decode(kit.safe(root / MARKER).read_bytes())
    kit.require(marker.get('schema') == 1 and marker.get('kind') == 'paired-native-input-view',
                'RECOVERY_VIEW_MARKER_INVALID')
    code, revision, profile, context = selected(view_code(root, marker))
    runtime = git(repo, 'rev-parse', 'HEAD').decode().strip()
    kit.require(revision == marker['private_revision'] and runtime == marker['runtime_revision']
                and context == marker['context'] and profile['kit']['sha256'] == marker['archive_sha256'],
                'RECOVERY_VIEW_CONTEXT_MISMATCH')
    kit.require(files(root) == marker['files'], 'RECOVERY_VIEW_CHANGED')
    mapping = kit.decode((root / 'recovery-map.json').read_bytes())
    kit.require(mapping['installer']['revision'] == runtime, 'RECOVERY_RUNTIME_PIN_MISMATCH')
    return marker


def clone_code(source, destination, revision):
    kit.safe(destination)
    if destination.exists():
        origin(destination, PRIVATE_URL)
        kit.require(git(destination, 'rev-parse', 'HEAD').decode().strip() == revision
                    and not git(destination, 'status', '--porcelain').strip(), 'RECOVERY_CODE_COPY_CONFLICT')
        return
    destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with tempfile.TemporaryDirectory(prefix='.recovery-code-', dir=destination.parent) as temporary:
        copied = Path(temporary) / 'code'
        result = subprocess.run(['git', 'clone', '--no-local', '--no-checkout', '--', str(source), str(copied)],
                                capture_output=True, timeout=300)
        kit.require(result.returncode == 0, 'RECOVERY_CODE_COPY_FAILED')
        git(copied, 'remote', 'set-url', 'origin', PRIVATE_URL)
        git(copied, 'checkout', '--detach', revision)
        copied.chmod(0o700)
        kit.require(not destination.exists(), 'RECOVERY_CODE_COPY_CONFLICT')
        publish_directory(copied, destination)


def vault_code(context, token, base):
    revision = context['revisions']['vault']
    existing = Path.home() / 'projects/vault'
    if existing.is_dir():
        try:
            origin(existing, VAULT_URL)
            git(existing, 'show', revision + ':scripts/snapshot.py')
            return existing
        except (OSError, ValueError):
            pass
    destination = base / 'owner-code/vault' / revision
    if not destination.exists():
        destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        with tempfile.TemporaryDirectory(prefix='.vault-code-', dir=destination.parent) as temporary:
            code = Path(temporary)
            git(code, 'init', '-q')
            git(code, 'remote', 'add', 'origin', VAULT_URL)
            git(code, 'fetch', '--no-tags', '--depth=1', 'origin', revision, token=token)
            git(code, 'checkout', '--detach', revision)
            code.rename(destination)
    origin(destination, VAULT_URL)
    kit.require(git(destination, 'rev-parse', 'HEAD').decode().strip() == revision, 'VAULT_OWNER_CODE_MISMATCH')
    return destination


def private_write(path, content):
    path = kit.safe(path)
    kit.private_directories(path.parent)
    with path.open('xb') as stream:
        os.fchmod(stream.fileno(), 0o600)
        stream.write(content)
        stream.flush()
        os.fsync(stream.fileno())


def prepare(code, repo=ROOT, *, fetch_phone=True, base=None, vault_source=None):
    code, revision, profile, context = selected(code)
    runtime = git(repo, 'rev-parse', 'HEAD').decode().strip()
    mapping = kit.decode(git(code, 'show', revision + ':recovery-map.json'))
    kit.require(mapping['installer']['revision'] == runtime, 'RECOVERY_RUNTIME_PIN_MISMATCH')
    store = paired.outside_git(Path(profile['kit']['store']).expanduser())
    pair = paired.outside_git(Path(profile['paired']).expanduser())
    fallback = paired.outside_git(Path(profile['emergency']).expanduser())
    receipt = kit.current(store)
    if (not pair.exists() or not fallback.exists() or receipt is None
            or receipt['archive_sha256'] != profile['kit']['sha256']):
        kit.require(fetch_phone, 'RECOVERY_PHONE_REQUIRED')
        result = subprocess.run([sys.executable, '-B', str(repo / 'scripts/installer/recovery_phone.py'),
                                 '--profile', str(code / PROFILE)], capture_output=True)
        if result.returncode or b'PHONE_JOB_RESULT=PASS\n' not in result.stdout:
            for tag in ('PHONE_USB_AUTHORIZATION_REQUIRED', 'SELECTED_USB_DEVICE_UNAVAILABLE',
                        'TERMUX_FOREGROUND_REQUIRED', 'TERMUX_USER0_UNAVAILABLE', 'PHONE_HOST_CHANGED',
                        'PHONE_SELECTED_KIT_MISSING', 'PHONE_ACTIVE_USER_MISMATCH'):
                if ('RECOVERY_PHONE=FAIL (' + tag + ')').encode() in result.stderr:
                    raise kit.KitError(tag)
            raise kit.KitError('RECOVERY_PHONE_FAILED')
        receipt = kit.current(store)
    kit.require(receipt is not None and receipt['archive_sha256'] == profile['kit']['sha256'],
                'RECOVERY_KIT_NOT_AVAILABLE')
    paired.verify(pair, profile['paired_manifest_sha256'])
    emergency.inspect(fallback, profile['emergency_manifest_sha256'])
    base = paired.outside_git(base or Path.home() / '.local/state/arch-blueprint/recovery-inputs')
    generation = base / (receipt['archive_sha256'] + '-' + revision[:12] + '-' + runtime[:12])
    kit.private_directories(generation)
    destination, copied_code = generation / 'credentials', generation / 'credentials-code'
    clone_code(code, copied_code, revision)
    if destination.exists():
        validate_view(destination, repo)
        return destination
    with tempfile.TemporaryDirectory(prefix='.inputs-', dir=generation) as temporary:
        view = Path(temporary) / 'view'
        view.mkdir(mode=0o700)
        owners = view / 'recovery-kit/owners'
        proof = kit.materialize(store / receipt['archive'], pair / 'identity.txt', context,
                                owners, profile['kit']['sha256'])
        credentials = kit.decode((owners / 'credentials/inputs/credentials.json').read_bytes())
        vault_source = vault_source or vault_code(context, credentials['github']['token'], base)
        expected = {name: kit.sha(owners / name / ('snapshot.json' if name == 'vault' else 'manifest.json'))
                    for name in context['required_owners']}
        staging.validate(owners, context, expected, vault_source, copied_code)
        # Carry selected legacy intent/assets while replacing every kit-owned input.
        names = git(code, 'ls-tree', '-r', '--name-only', revision, '--', 'inputs', 'files').decode().splitlines()
        for name in names:
            if any(name == prefix or name.startswith(prefix) for prefix in CONTROLLED):
                continue
            private_write(view / name, git(code, 'show', revision + ':' + name))
        for owner in ('credentials', 'recovery', 'projects'):
            for source in (owners / owner / 'inputs').rglob('*'):
                if source.is_file():
                    private_write(view / 'inputs' / source.relative_to(owners / owner / 'inputs'), source.read_bytes())
        for source in (owners / 'keyring').rglob('*'):
            if source.is_file():
                private_write(view / 'inputs/keyring' / source.relative_to(owners / 'keyring'), source.read_bytes())
        for source in (owners / 'projects/files').rglob('*'):
            if source.is_file():
                private_write(view / 'files' / source.relative_to(owners / 'projects/files'), source.read_bytes())
        vault_receipt = kit.decode((owners / 'vault/snapshot.json').read_bytes())
        mapping['vault'].update(archive=vault_receipt['archive'], archive_sha256=vault_receipt['archive_sha256'],
                                archive_source='recovery-kit/owners/vault/' + vault_receipt['archive'])
        private_write(view / 'recovery-map.json', kit.encoded(mapping))
        marker = {'schema': 1, 'kind': 'paired-native-input-view', 'private_revision': revision,
                  'runtime_revision': runtime, 'archive_sha256': profile['kit']['sha256'], 'context': context,
                  'archive': receipt['archive'],
                  'code_relative': os.path.relpath(copied_code, destination), 'files': files(view)}
        private_write(view / MARKER, kit.encoded(marker))
        kit.require(not destination.exists(), 'RECOVERY_VIEW_EXISTS')
        publish_directory(view, destination)
    validate_view(destination, repo)
    return destination


def copy_view(source, destination, code_destination, repo=ROOT):
    destination = paired.outside_git(destination)
    code_destination = kit.safe(code_destination).resolve()
    kit.require(not code_destination.is_relative_to(destination), 'RECOVERY_CODE_INPUT_OVERLAP')
    marker = validate_view(source, repo)
    source_code = view_code(source, marker)
    clone_code(source_code, code_destination, marker['private_revision'])
    if destination.exists():
        existing = validate_view(destination, repo)
        kit.require(existing['files'] == marker['files'] and existing['archive_sha256'] == marker['archive_sha256'],
                    'RECOVERY_INPUT_SNAPSHOT_CONFLICT')
        return destination
    destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with tempfile.TemporaryDirectory(prefix='.input-copy-', dir=destination.parent) as temporary:
        view = Path(temporary) / 'view';view.mkdir(mode=0o700)
        for name, checksum in marker['files'].items():
            private_write(view / name, kit.safe(source / name).read_bytes())
            kit.require(kit.sha(view / name) == checksum, 'RECOVERY_VIEW_CHANGED')
        marker = {**marker, 'code_relative': os.path.relpath(code_destination, destination)}
        private_write(view / MARKER, kit.encoded(marker))
        kit.require(not destination.exists(), 'RECOVERY_INPUT_SNAPSHOT_CONFLICT')
        publish_directory(view, destination)
    validate_view(destination, repo)
    return destination


def opening_profile(view, repo=ROOT):
    marker = validate_view(view, repo)
    return marker, selected(view_code(view, marker))[2]


def stage_openings(view, destination, repo=ROOT):
    """Keep outer opening material separately from the data it opens."""
    marker, profile = opening_profile(view, repo)
    destination = paired.outside_git(destination)
    if destination.exists():
        paired.verify(destination / 'device-v1', profile['paired_manifest_sha256'])
        emergency.inspect(destination / 'opening-v1', profile['emergency_manifest_sha256'])
        archive = kit.safe(destination / 'kit-v1' / marker['archive'])
        kit.require(kit.sha(archive) == marker['archive_sha256'], 'STAGED_OPENING_KIT_MISMATCH')
        return destination
    destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with tempfile.TemporaryDirectory(prefix='.opening-stage-', dir=destination.parent) as temporary:
        staged = Path(temporary) / 'openings'
        staged.mkdir(mode=0o700)
        source = paired.outside_git(Path(profile['paired']).expanduser())
        paired.publish(source, staged / 'device-v1', profile['paired_manifest_sha256'])
        from phone_recovery_peer import capsule_copy
        capsule_copy(Path(profile['emergency']).expanduser(), staged / 'opening-v1',
                     profile['emergency_manifest_sha256'])
        store = paired.outside_git(Path(profile['kit']['store']).expanduser())
        archive = kit.safe(store / marker['archive'])
        kit.require(kit.sha(archive) == marker['archive_sha256'], 'STAGED_OPENING_KIT_MISMATCH')
        kit.promote(archive, source / 'identity.txt', staged / 'kit-v1', marker['context'])
        kit.sync_directory(staged)
        publish_directory(staged, destination)
    return destination


def deliver_openings(view, staged, home, uid, gid, repo=ROOT):
    """Privileged delivery to the recorded operator, preserving different data."""
    marker, profile = opening_profile(view, repo)
    paired.verify(staged / 'device-v1', profile['paired_manifest_sha256'])
    emergency.inspect(staged / 'opening-v1', profile['emergency_manifest_sha256'])
    destination = kit.safe(home / '.local/share/arch-blueprint/recovery')
    user_parents(home, destination, uid, gid)
    destination.mkdir(parents=True, exist_ok=True, mode=0o700)
    kit.require(destination.stat().st_mode & 0o077 == 0, 'TARGET_OPENING_NOT_PRIVATE')
    for name, names in (('device-v1', paired.FILES), ('opening-v1', emergency.FILES)):
        folder = kit.safe(destination / name)
        folder.mkdir(mode=0o700, exist_ok=True)
        kit.require(folder.stat().st_mode & 0o077 == 0, 'TARGET_OPENING_NOT_PRIVATE')
        kit.require({p.name for p in folder.iterdir()} <= names, 'TARGET_OPENING_CONFLICT')
        for filename in sorted(names, key=lambda name: name == 'manifest.json'):
            source, target = kit.safe(staged / name / filename), kit.safe(folder / filename)
            if target.exists():
                kit.require(kit.sha(target) == kit.sha(source), 'TARGET_OPENING_CONFLICT')
            else:
                copy_exclusive(source, target)
            kit.require(target.stat().st_mode & 0o077 == 0, 'TARGET_OPENING_NOT_PRIVATE')
            os.chown(target, uid, gid)
        os.chown(folder, uid, gid)
    source_store, target_store = staged / 'kit-v1', kit.safe(destination / 'kit-v1')
    source_receipt = kit.current(source_store)
    kit.require(source_receipt is not None and source_receipt['archive_sha256'] == marker['archive_sha256']
                and source_receipt['archive'] == marker['archive'], 'STAGED_OPENING_KIT_MISMATCH')
    target_store.mkdir(mode=0o700, exist_ok=True)
    previous = kit.current(target_store)
    kit.require(previous is None or previous == source_receipt, 'TARGET_KIT_CONFLICT')
    archive = kit.safe(target_store / marker['archive'])
    if archive.exists():
        kit.require(kit.sha(archive) == marker['archive_sha256'], 'TARGET_KIT_CONFLICT')
    else:
        copy_exclusive(source_store / marker['archive'], archive)
    if not (target_store / 'latest.json').exists():
        copy_exclusive(source_store / 'latest.json', target_store / 'latest.json')
    kit.current(target_store)
    for path in (destination, target_store, archive, target_store / 'latest.json'):
        kit.require(path.stat().st_mode & 0o077 == 0, 'TARGET_OPENING_NOT_PRIVATE')
        os.chown(path, uid, gid)
    return destination


def user_parents(home, destination, uid, gid):
    """Assign only the explicit installed-user directory chain, never its siblings."""
    home, destination = kit.safe(home), kit.safe(destination)
    kit.require(destination.is_relative_to(home), 'TARGET_HOME_PATH_CONFLICT')
    for relative in reversed(destination.relative_to(home).parents):
        path = kit.safe(home / relative)
        if path == home:
            continue
        path.mkdir(mode=0o700, exist_ok=True)
        kit.require(path.is_dir() and path.stat().st_uid in (0, uid), 'TARGET_HOME_OWNER_CONFLICT')
        os.chown(path, uid, gid)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument('--code', type=Path)
    modes.add_argument('--verify-view', type=Path)
    parser.add_argument('--local-only', action='store_true')
    args = parser.parse_args()
    try:
        if args.verify_view is not None:
            validate_view(args.verify_view)
            print('RECOVERY_INPUTS=VERIFIED')
        else:
            print('RECOVERY_INPUTS=' + str(prepare(args.code, fetch_phone=not args.local_only)))
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as error:
        # Fixed protocol tags only; native/provider diagnostic bodies stay private.
        allowed = {'PHONE_USB_AUTHORIZATION_REQUIRED', 'SELECTED_USB_DEVICE_UNAVAILABLE',
                   'TERMUX_FOREGROUND_REQUIRED', 'TERMUX_USER0_UNAVAILABLE', 'PHONE_HOST_CHANGED',
                   'PHONE_SELECTED_KIT_MISSING', 'PHONE_ACTIVE_USER_MISMATCH', 'RECOVERY_PHONE_REQUIRED'}
        tag = str(error) if isinstance(error, kit.KitError) and str(error) in allowed else 'FAILED'
        print('RECOVERY_INPUTS=' + tag + ' (values withheld)', file=sys.stderr)
        raise SystemExit(1)
