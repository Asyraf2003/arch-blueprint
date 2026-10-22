#!/usr/bin/env python3
"""Installer mapping only; native reconcilers retain generated/host state ownership."""
import json
import base64
import fcntl
import hashlib
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile

import identity

REPO = Path(__file__).resolve().parents[2]
ROOT_OWNER = (0, 0)


def entries(repo, home, pending=False, root=Path('/')):
    result = []
    for scope, source, target, mode in json.loads((repo / 'scripts/installer/payloads.json').read_text()):
        if scope == 'home':
            if Path(target).is_absolute() or '..' in Path(target).parts:
                raise ValueError('Unsafe home mapping')
            if pending and target == '.bash_profile':
                target = '.bash_profile.canonical'
            destination = home / target
        elif scope == 'root':
            if not Path(target).is_absolute() or '..' in Path(target).parts:
                raise ValueError('Unsafe root mapping')
            destination = root / Path(target).relative_to('/')
        else:
            raise ValueError('Unknown payload scope')
        if Path(source).is_absolute() or '..' in Path(source).parts:
            raise ValueError('Unsafe source mapping')
        result.append((scope, repo / source, destination, int(mode, 8)))
    # Future promoted ~/bin payloads are discovered without changing the installer.
    for source in sorted((repo / 'desired/host/zenbook/bin').iterdir()):
        if not source.is_file() or source.is_symlink():
            raise ValueError('Canonical bin payload must be a regular file')
        directory = '.local/bin' if source.name in ('ds', 'secure-launch') else 'bin'
        result.append(('home', source, home / directory / source.name, 0o711 if source.name == 'secure-launch' else 0o755))
    if len({entry[2] for entry in result}) != len(result):
        raise ValueError('Duplicate payload destination')
    return result


def no_symlinks(path):
    return all(not part.is_symlink() for part in (path, *path.parents))


def matches(scope, source, destination, mode, expected=None):
    expected = source.read_bytes() if expected is None else expected
    try:
        if scope == 'root':
            metadata = subprocess.check_output(['sudo', 'stat', '-c', '%u:%g:%a', str(destination)], stderr=subprocess.DEVNULL).decode().strip()
            subprocess.run(['sudo', 'test', '-f', str(destination)], check=True)
            subprocess.run(['sudo', 'test', '!', '-L', str(destination)], check=True)
            content = subprocess.check_output(['sudo', 'cat', str(destination)], stderr=subprocess.DEVNULL)
            return metadata == f'0:0:{mode:o}' and content == expected
        metadata = destination.stat()
        return (no_symlinks(destination) and stat.S_ISREG(metadata.st_mode)
                and stat.S_IMODE(metadata.st_mode) == mode
                and (metadata.st_uid, metadata.st_gid) == (os.getuid(), os.getgid())
                and expected == destination.read_bytes())
    except (OSError, subprocess.CalledProcessError):
        return False


def sha(content):
    return hashlib.sha256(content).hexdigest()


def snapshot(path):
    if not no_symlinks(path):
        raise ValueError('Symlink payload path; preserved')
    try:
        meta = path.lstat()
    except FileNotFoundError:
        return None
    if not stat.S_ISREG(meta.st_mode):
        raise ValueError('Nonregular payload path; preserved')
    return {'sha256': sha(path.read_bytes()), 'mode': stat.S_IMODE(meta.st_mode),
            'uid': meta.st_uid, 'gid': meta.st_gid, 'device': meta.st_dev, 'inode': meta.st_ino}


def same(observed, expected):
    return observed is not None and all(observed.get(k) == v for k, v in expected.items())


def sync_directory(path):
    fd = os.open(path, os.O_RDONLY | os.O_DIRECTORY)
    try:
        os.fsync(fd)
    finally:
        os.close(fd)


def save(path, value):
    fd, temporary = tempfile.mkstemp(dir=path.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            json.dump(value, stream, indent=2)
            stream.write('\n')
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
        sync_directory(path.parent)
    finally:
        Path(temporary).unlink(missing_ok=True)


def parents(path, home, operator):
    if not no_symlinks(path):
        raise ValueError('Symlink parent; preserved')
    missing = []
    current = path.parent
    while not current.exists():
        missing.append(current)
        current = current.parent
    for folder in reversed(missing):
        user = folder == home or home in folder.parents
        folder.mkdir(mode=0o700 if folder == home else 0o755)
        os.chown(folder, operator['uid'] if user else ROOT_OWNER[0],
                 operator['gid'] if user else ROOT_OWNER[1])


def stage(path, content, metadata):
    fd, temporary = tempfile.mkstemp(prefix='.blueprint-', dir=path.parent)
    temporary = Path(temporary)
    try:
        with os.fdopen(fd, 'wb') as stream:
            os.fchown(stream.fileno(), metadata['uid'], metadata['gid'])
            os.fchmod(stream.fileno(), metadata['mode'])
            stream.write(content)
            stream.flush()
            os.fsync(stream.fileno())
        return temporary
    except BaseException:
        temporary.unlink(missing_ok=True)
        raise


def put(candidate, destination, before):
    if snapshot(destination) != before:
        raise ValueError('Payload changed after preflight; preserved')
    if before is None:
        os.link(candidate, destination)  # EEXIST refuses a concurrent new file.
    else:
        os.replace(candidate, destination)
    sync_directory(destination.parent)


def change(item, home, operator, journal, transaction):
    destination = item['target']
    parents(destination, home, operator)
    candidate = stage(destination, item['content'], item['expected'])
    try:
        if snapshot(destination) != item['before']:
            raise ValueError('Payload changed after preflight; preserved')
        record = {'target': str(destination), 'before': item['before'],
                  'after': snapshot(candidate), 'staged': str(candidate),
                  'backup': base64.b64encode(destination.read_bytes()).decode() if item['before'] else None}
        transaction['changes'].append(record)
        save(journal, transaction)
        put(candidate, destination, item['before'])
        if snapshot(destination) != record['after']:
            raise ValueError('Written payload differs')
    finally:
        candidate.unlink(missing_ok=True)
        sync_directory(destination.parent)


def remove_staged(record):
    for name, expected in (('staged', record['after']), ('restore_staged', record.get('restoration'))):
        if name not in record:
            continue
        path = Path(record[name])
        observed = snapshot(path)
        if observed is not None:
            if observed != expected:
                raise ValueError('Staged file drifted; preserved')
            path.unlink()
            sync_directory(path.parent)


def recover(journal, transaction):
    conflicts = []
    for record in reversed(transaction['changes']):
        if record.get('restored'):
            continue
        destination = Path(record['target'])
        try:
            remove_staged(record)
            current = snapshot(destination)
            if current != record['before'] and current != record.get('restoration', object()):
                # Inode + bytes/mode/owner prove this write belongs to the apply.
                if current != record['after']:
                    raise ValueError('Rollback target drifted; preserved')
                if record['before'] is None:
                    destination.unlink()
                    sync_directory(destination.parent)
                else:
                    temporary = stage(destination, base64.b64decode(record['backup']), record['before'])
                    try:
                        record['restoration'] = snapshot(temporary)
                        record['restore_staged'] = str(temporary)
                        save(journal, transaction)
                        put(temporary, destination, current)
                    finally:
                        temporary.unlink(missing_ok=True)
            record['restored'] = True
            save(journal, transaction)
        except (OSError, ValueError):
            conflicts.append(destination.name)
    transaction['status'] = 'RECOVERY_REQUIRED' if conflicts else 'ROLLED_BACK'
    save(journal, transaction)
    if conflicts:
        raise ValueError('Rollback drift; preserve target and original source')


def prepared(repo, home, operator, root, pending):
    result = []
    for scope, source, destination, mode in entries(repo, home, pending, root):
        if not source.is_file() or not no_symlinks(source):
            raise ValueError('Unsafe source')
        content = (identity.sudoers(source.name, operator, repo)
                   if source.parent == repo / 'desired/host/zenbook/sudoers' else source.read_bytes())
        uid, gid = ROOT_OWNER if scope == 'root' else (operator['uid'], operator['gid'])
        expected = {'sha256': sha(content), 'mode': mode, 'uid': uid, 'gid': gid}
        before = snapshot(destination)
        baseline = False
        if before is not None and not same(before, expected):
            # Native useradd copies these exact package-owned skeleton files.
            # They are a known fresh baseline, not permission to adopt any drift.
            relative = destination.relative_to(home) if scope == 'home' else None
            if pending and relative in (Path('.bashrc'), Path('.xinitrc')):
                skeleton = root / 'etc/skel' / relative
                if skeleton.is_file() and no_symlinks(skeleton):
                    provider = subprocess.check_output(['pacman', '-Qqo', '--', str(skeleton)], text=True).strip()
                    baseline = (provider in ('bash', 'xorg-xinit')
                                and before['sha256'] == sha(skeleton.read_bytes())
                                and (before['uid'], before['gid'], before['mode']) == (uid, gid, mode))
            if not baseline:
                raise ValueError('Existing payload differs; preserved: ' + destination.name)
        if source.parent == repo / 'desired/host/zenbook/sudoers':
            with tempfile.TemporaryDirectory(prefix='blueprint-sudoers-') as folder:
                candidate = Path(folder) / source.name
                candidate.write_bytes(content)
                candidate.chmod(0o440)
                subprocess.run(['visudo', '-cf', str(candidate)], check=True, stdout=subprocess.DEVNULL)
        result.append({'target': destination, 'content': content, 'expected': expected,
                       'before': before, 'reuse': same(before, expected), 'baseline': baseline})
    return result


def materialize(mode, repo, operator, root=Path('/'), revision=None, pending_override=None):
    """Root worker; root prefix/revision injection support isolated fixture proof."""
    operator = identity.validate(operator)
    root = root.absolute()
    home = root / Path(operator['home']).relative_to('/')
    pending = ((home / '.local/state/arch-blueprint-install/pending').is_file()
               if pending_override is None else pending_override)
    revision = revision or subprocess.check_output(
        ['git', '-c', 'safe.directory=' + str(repo), '-C', str(repo), 'rev-parse', 'HEAD'], text=True).strip()
    if len(revision) != 40 or any(c not in '0123456789abcdef' for c in revision):
        raise ValueError('Invalid source revision')
    context = {'revision': revision, 'root': str(root), 'operator': operator, 'pending': pending}
    state = root / 'var/lib/arch-blueprint-install/payloads'
    if not no_symlinks(state):
        raise ValueError('State path conflict')
    if mode != 'verify':
        parents(state / 'journal.json', home, operator)
        state.chmod(0o700)
    journal = state / 'journal.json'
    if not no_symlinks(journal):
        raise ValueError('Journal path conflict')
    transaction = json.loads(journal.read_text()) if journal.exists() else None
    if transaction and transaction['status'] in ('APPLYING', 'RECOVERY_REQUIRED'):
        if transaction['context'] != context:
            raise ValueError('Interrupted source/context differs; preserved')
        if mode == 'verify':
            raise ValueError('Interrupted apply requires recovery')
        recover(journal, transaction)
    if mode == 'rollback':
        if transaction and transaction['status'] == 'COMMITTED':
            if transaction['context'] != context:
                raise ValueError('Rollback source/context differs')
            recover(journal, transaction)
        print('PAYLOAD_ROLLBACK=PASS')
        return
    items = prepared(repo, home, operator, root, pending)
    receipt = {'schema': 1, 'context': context, 'files': [
        {'path': str(item['target']), **item['expected']} for item in items]}
    receipt_path = state / 'receipt.json'
    receipt_bytes = (json.dumps(receipt, indent=2) + '\n').encode()
    observed = snapshot(receipt_path)
    receipt_expected = {'sha256': sha(receipt_bytes), 'mode': 0o600,
                        'uid': ROOT_OWNER[0], 'gid': ROOT_OWNER[1]}
    if mode == 'verify':
        if (not all(item['reuse'] for item in items) or not same(observed, receipt_expected)
                or not transaction or transaction['status'] != 'COMMITTED'
                or transaction['context'] != context):
            raise ValueError('Payload missing or mismatched')
    elif mode == 'apply':
        if (all(item['reuse'] for item in items) and same(observed, receipt_expected)
                and transaction and transaction['status'] == 'COMMITTED'
                and transaction['context'] == context):
            print('CANONICAL_PAYLOADS=PASS (reused)')
            return
        # Archive only successful transaction metadata before the next apply.
        if transaction and transaction['status'] == 'COMMITTED':
            save(state / ('committed-' + sha(json.dumps(transaction, sort_keys=True).encode()) + '.json'), transaction)
        transaction = {'schema': 1, 'context': context, 'status': 'APPLYING', 'changes': []}
        save(journal, transaction)
        try:
            for item in items:
                if item['reuse']:
                    continue
                change(item, home, operator, journal, transaction)
            change({'target': receipt_path, 'content': receipt_bytes,
                    'expected': receipt_expected, 'before': observed},
                   home, operator, journal, transaction)
            transaction['status'] = 'COMMITTED'
            save(journal, transaction)
        except Exception:
            recover(journal, transaction)
            raise
    else:
        raise ValueError('Unknown materialization mode')
    print('CANONICAL_PAYLOADS=PASS')


def run(mode, repo=REPO, home=None, operator=None):
    home = home or Path.home()
    operator = identity.load() if operator is None else identity.validate(operator)
    if (operator['uid'], operator['gid'], operator['home']) != (os.getuid(), os.getgid(), str(home)):
        raise ValueError('Payload caller differs from selected target identity')
    subprocess.run(['sudo', 'python3', str(repo / 'scripts/installer/payloads.py'), 'worker', mode], check=True)


if __name__ == '__main__':
    try:
        if len(sys.argv) == 3 and sys.argv[1] == 'worker' and sys.argv[2] in ('apply', 'verify', 'verify-pending', 'rollback'):
            selected = identity.load()
            if os.geteuid() != 0 or int(os.environ.get('SUDO_UID', '-1')) != selected['uid']:
                raise ValueError('Root worker requires selected operator sudo')
            lock = Path('/var/lib/arch-blueprint-install/payloads.lock')
            if not no_symlinks(lock):
                raise ValueError('Lock path conflict')
            with lock.open('r' if sys.argv[2] in ('verify', 'verify-pending') else 'a') as stream:
                if sys.argv[2] not in ('verify', 'verify-pending'):
                    os.fchmod(stream.fileno(), 0o600)
                fcntl.flock(stream, fcntl.LOCK_EX | fcntl.LOCK_NB)
                if sys.argv[2] == 'verify-pending':
                    materialize('verify', REPO, selected, pending_override=True)
                else:
                    materialize(sys.argv[2], REPO, selected)
        elif len(sys.argv) == 2 and sys.argv[1] in ('apply', 'verify', 'verify-pending', 'rollback'):
            run(sys.argv[1])
        else:
            sys.exit('Usage: payloads.py apply|verify|verify-pending|rollback')
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f'CANONICAL_PAYLOADS=FAIL ({type(error).__name__})', file=sys.stderr)
        sys.exit(1)
