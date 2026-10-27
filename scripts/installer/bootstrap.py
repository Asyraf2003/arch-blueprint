#!/usr/bin/env python3
"""Private bootstrap transport and native password input. Never emit input values."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

import identity

PRIVATE_URL = 'https://github.com/Asyraf2003/arch-credentials.git'
BLUEPRINT_URL = 'https://github.com/Asyraf2003/arch-blueprint.git'
STAGED = Path('/var/lib/arch-blueprint-install/credentials')
REPO = Path(__file__).resolve().parents[2]
PASSWORDS = ('root_password', 'user_password', 'guest_password', 'luks_passphrase')


def native(argv, **kwargs):
    # Provider diagnostics can include values supplied on stdin. Keep them local.
    result = subprocess.run(argv, stdout=subprocess.PIPE, stderr=subprocess.PIPE, **kwargs)
    if result.returncode:
        raise ValueError('native provider failed')
    return result.stdout


def git(folder, *args):
    # ISO/chroot root resumes a checkout handed to the recorded operator UID.
    # Trust only this exact explicit path for this command, never global config.
    return native(['git', '-c', 'safe.directory=' + str(folder), '-C', str(folder), *args]).decode().strip()


def safe(path):
    if any(p.is_symlink() for p in (path, *path.parents)):
        raise ValueError('symlink path')


def inputs(folder):
    safe(folder / 'inputs/credentials.json')
    data = json.loads((folder / 'inputs/credentials.json').read_text())
    if data.get('schema') != 1:
        raise ValueError('input schema')
    profile = identity.from_private(folder)
    values = data['identity']
    for key in PASSWORDS:
        value = values.get(key)
        if not isinstance(value, str) or not value or any(c in value for c in '\x00\r\n'):
            raise ValueError('missing or invalid native input')
    mode = values.get('password_format', 'plaintext')
    if mode not in ('plaintext', 'shadow'):
        raise ValueError('password input format')
    if mode == 'shadow':
        import re
        for key in ('root_password', 'user_password', 'guest_password'):
            value = values[key]
            locked = key == 'root_password' and re.fullmatch(r'[!*]+', value)
            hashed = re.fullmatch(r'!?\$(?:y|[56]|2[abxy])\$[A-Za-z0-9./$=,+-]{10,4096}', value)
            if not (locked or hashed) or key != 'root_password' and value.startswith('!'):
                raise ValueError('native password hash format')
    return profile, values


def input_files(folder):
    base = folder / 'inputs'
    safe(base)
    files = {}
    for path in sorted(base.rglob('*')):
        safe(path)
        if path.is_dir():
            continue
        if not path.is_file():
            raise ValueError('non-regular input')
        files[path.relative_to(base)] = path.read_bytes()
    return files


def validate(folder, repo=REPO):
    inputs(folder)
    safe(folder)
    if (folder / 'recovery-view.json').is_file():
        import recovery_consumer
        return recovery_consumer.validate_view(folder, repo)['private_revision']
    if not (folder / '.git').is_dir() or (folder / '.git').is_symlink():
        raise ValueError('private checkout required')
    if git(folder, 'remote', 'get-url', 'origin') != PRIVATE_URL:
        raise ValueError('private origin')
    mapping = json.loads((folder / 'recovery-map.json').read_text())
    selected = mapping['installer']
    if (mapping.get('schema') != 1 or selected.get('connected') is not True
            or selected.get('entrypoint') != 'install'
            or selected.get('revision') != git(repo, 'rev-parse', 'HEAD')):
        raise ValueError('source revision conflict')
    # Local input edits are expected. Bootstrap code must be the reviewed commit.
    changed = git(folder, 'diff', '--name-only', 'HEAD', '-z').split('\0')
    if any(name and not name.startswith('inputs/') for name in changed):
        raise ValueError('private code changed')
    input_files(folder)
    return git(folder, 'rev-parse', 'HEAD')


def snapshot(source, destination, repo=REPO):
    revision = validate(source, repo)
    safe(destination)
    if (source / 'recovery-view.json').is_file():
        import recovery_consumer
        return recovery_consumer.copy_view(source, destination, destination.parent / 'credentials-code', repo)
    if destination.exists():
        if (validate(destination, repo) != revision
                or input_files(destination) != input_files(source)):
            raise ValueError('existing private snapshot differs; preserved')
        return destination
    destination.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    temporary = Path(tempfile.mkdtemp(prefix='.credentials-', dir=destination.parent))
    try:
        native(['git', 'clone', '--no-local', '--no-checkout', '--', str(source), str(temporary)])
        git(temporary, 'remote', 'set-url', 'origin', PRIVATE_URL)
        git(temporary, 'checkout', '-B', 'main', revision)
        for name, content in input_files(source).items():
            path = temporary / 'inputs' / name
            path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
            path.write_bytes(content)
            path.chmod(0o600)
        # The enclosing checkout is private, including plaintext local inputs.
        temporary.chmod(0o700)
        validate(temporary, repo)
        temporary.rename(destination)
    finally:
        if temporary.exists():
            shutil.rmtree(temporary)
    return destination


def stage(target, folder, repo=REPO):
    destination = target / STAGED.relative_to('/')
    if destination.exists():
        # Cold resume keeps the original input snapshot, even if the phone guide
        # or a freshly cloned private checkout has since changed.
        validate(destination, repo)
        if (destination / 'recovery-view.json').is_file():
            import recovery_consumer
            recovery_consumer.stage_openings(destination, target / 'var/lib/arch-blueprint-install/recovery-openings', repo)
        return destination
    result = snapshot(folder, destination, repo)
    if (folder / 'recovery-view.json').is_file():
        import recovery_consumer
        recovery_consumer.stage_openings(folder, target / 'var/lib/arch-blueprint-install/recovery-openings', repo)
    return result


def handoff(folder, repo=REPO):
    profile, _ = inputs(folder)
    if profile != identity.load():
        raise ValueError('recorded target identity differs')
    home = Path(profile['home'])
    view = (folder / 'recovery-view.json').is_file()
    if view:
        import recovery_consumer
        destination = home / '.local/state/arch-blueprint/recovery-inputs/installed/credentials'
        code = home / 'projects/arch-credentials'
        recovery_consumer.user_parents(home, destination, profile['uid'], profile['gid'])
        private = recovery_consumer.copy_view(folder, destination, code, repo)
        recovery_consumer.deliver_openings(folder, Path('/var/lib/arch-blueprint-install/recovery-openings'),
                                            home, profile['uid'], profile['gid'], repo)
    else:
        private = snapshot(folder, home / 'projects/arch-credentials', repo)
        code = private
    cache = code / 'checkouts/arch-blueprint' / git(repo, 'rev-parse', 'HEAD')
    safe(cache)
    if not cache.exists():
        cache.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        with tempfile.TemporaryDirectory(prefix='.runtime-handoff-', dir=cache.parent) as temporary:
            copied = Path(temporary) / 'runtime'
            # This is committed public runtime, separate from the private view.
            # Preserve canonical 0644/0755 checkout modes under installer umask077.
            native(['git', 'clone', '--no-local', '--no-checkout', '--', str(repo), str(copied)], umask=0o022)
            git(copied, 'remote', 'set-url', 'origin', BLUEPRINT_URL)
            native(['git', '-C', str(copied), 'checkout', '--detach', git(repo, 'rev-parse', 'HEAD')], umask=0o022)
            import recovery_consumer
            recovery_consumer.publish_directory(copied, cache)
    if (git(cache, 'remote', 'get-url', 'origin') != BLUEPRINT_URL
            or git(cache, 'rev-parse', 'HEAD') != git(repo, 'rev-parse', 'HEAD')
            or git(cache, 'status', '--porcelain')):
        raise ValueError('source handoff conflict')
    for path in (private, *private.rglob('*')):
        safe(path)
        os.chown(path, profile['uid'], profile['gid'])
    if view:
        for path in (code, *code.rglob('*')):
            safe(path)
            os.chown(path, profile['uid'], profile['gid'])
    return private


def luks(folder, action, device):
    _, values = inputs(folder)
    if action == 'format':
        argv = ['cryptsetup', 'luksFormat', '--type', 'luks2', '--batch-mode', '--key-file', '-', device]
    elif action == 'open':
        argv = ['cryptsetup', 'open', '--key-file', '-', device, 'cryptroot']
    else:
        raise ValueError('action')
    native(argv, input=values['luks_passphrase'].encode())


def passwords(folder, root=Path('/')):
    profile, values = inputs(folder)
    if profile != identity.load():
        raise ValueError('account input conflict')
    failed = False
    options = [] if root == Path('/') else ['--root', str(root)]
    shadow = values.get('password_format') == 'shadow'
    for user, key in (('root', 'root_password'), (profile['username'], 'user_password'), ('guest', 'guest_password')):
        try:
            status = native(['passwd', *options, '-S', user]).split()[1]
            wanted = values[key]
            if shadow:
                if root == Path('/'):
                    rows = native(['getent', 'shadow', user]).decode().splitlines()
                else:
                    rows = [line for line in (root / 'etc/shadow').read_text().splitlines()
                            if line.split(':', 1)[0] == user]
                if len(rows) != 1 or rows[0].split(':')[0] != user:
                    raise ValueError('native shadow selection')
                actual = rows[0].split(':')[1]
                locked = wanted.startswith(('!', '*'))
                if actual != wanted and not (locked and status == b'L'):
                    if status == b'P':
                        raise ValueError('existing account password differs; preserved')
                    native(['chpasswd', *options, '--encrypted'], input=(user + ':' + wanted + '\n').encode())
                expected = b'L' if locked else b'P'
            else:
                # Preserve native successful password state on interrupted resume.
                if status != b'P':
                    native(['chpasswd', *options], input=(user + ':' + wanted + '\n').encode())
                expected = b'P'
            if native(['passwd', *options, '-S', user]).split()[1] != expected:
                raise ValueError('password state')
            print('PASSWORD_ACCOUNT=' + user + ' STATUS=PASS')
        except (OSError, ValueError, IndexError):
            print('PASSWORD_ACCOUNT=' + user + ' STATUS=FAIL (values omitted)')
            failed = True
    if failed:
        raise ValueError('account password incomplete')


def expected_password_status(folder, account):
    profile, values = inputs(folder)
    keys = {'root': 'root_password', profile['username']: 'user_password', 'guest': 'guest_password'}
    if account not in keys:
        raise ValueError('unselected account')
    return 'L' if values.get('password_format') == 'shadow' and values[keys[account]].startswith(('!', '*')) else 'P'


def enroll(folder, device):
    _, values = inputs(folder)
    fd = os.memfd_create('blueprint-luks-input', os.MFD_CLOEXEC)
    try:
        os.write(fd, values['luks_passphrase'].encode())
        os.lseek(fd, 0, os.SEEK_SET)
        native(['systemd-cryptenroll', '--tpm2-device=auto', '--tpm2-pcrs=7',
                '--unlock-key-file=/proc/self/fd/' + str(fd), device], pass_fds=(fd,))
    finally:
        os.close(fd)


def main(args):
    try:
        if len(args) == 2 and args[0] == 'check':
            validate(Path(args[1]))
        elif len(args) == 2 and args[0] == 'revision':
            print(validate(Path(args[1])))
        elif len(args) == 3 and args[0] == 'stage':
            stage(Path(args[1]), Path(args[2]))
        elif len(args) == 2 and args[0] == 'handoff':
            handoff(Path(args[1]))
        elif len(args) == 2 and args[0] == 'passwords':
            passwords(Path(args[1]))
        elif len(args) == 3 and args[0] == 'expected-password-status':
            print(expected_password_status(Path(args[1]), args[2]))
        elif len(args) == 3 and args[0] in ('format', 'open'):
            luks(Path(args[1]), args[0], args[2])
        elif len(args) == 3 and args[0] == 'enroll':
            enroll(Path(args[1]), args[2])
        else:
            return 64
        return 0
    except (OSError, ValueError, TypeError, KeyError, IndexError):
        print('BOOTSTRAP_INPUT=FAILED_OR_CONFLICT (values omitted; existing input preserved)', file=sys.stderr)
        return 2


if __name__ == '__main__':
    raise SystemExit(main(sys.argv[1:]))
