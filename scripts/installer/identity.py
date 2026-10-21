#!/usr/bin/env python3
"""Public target identity only; passwords never enter rendered configuration."""
import json
import os
from pathlib import Path
import re
import shlex
import sys
import tempfile

REPO = Path(__file__).resolve().parents[2]
CONFIG = Path('/etc/arch-blueprint/operator.conf')
SUDOERS = ('10-asyraf-nopasswd', 'arch-drive-sync')


def read_conf(path):
    values = {}
    for line in path.read_text().splitlines():
        if not line or line.startswith('#'):
            continue
        key, value = line.split('=', 1)
        if key in values:
            raise ValueError('duplicate identity field')
        values[key] = value
    return values


def validate(value):
    selected = dict(value)
    if set(selected) != {'username', 'hostname', 'uid', 'gid', 'home', 'shell'}:
        raise ValueError('identity fields')
    if (not isinstance(selected['username'], str)
            or not re.fullmatch(r'[a-z_][a-z0-9_-]{0,31}', selected['username'])
            or selected['username'] in ('root', 'guest', 'nobody')):
        raise ValueError('username')
    if not isinstance(selected['hostname'], str) or not re.fullmatch(r'[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?', selected['hostname']):
        raise ValueError('hostname')
    for key in ('uid', 'gid'):
        if type(selected[key]) is not int or not 1 <= selected[key] <= 2147483647:
            raise ValueError('numeric identity')
    target_home = selected['home']
    if (not isinstance(target_home, str) or not re.fullmatch(r'/home/[a-zA-Z0-9_./-]+', target_home)
            or any(part in ('.', '..') for part in target_home.split('/'))
            or str(Path(target_home)) != target_home):
        raise ValueError('home')
    if selected['shell'] != '/bin/bash':
        raise ValueError('shell')
    return selected


def from_private(folder, repo=REPO):
    # Read the selected public identity for provisioning; never log the JSON body.
    data = json.loads((folder / 'inputs/credentials.json').read_text())
    if data.get('schema') != 1:
        raise ValueError('input schema')
    value = data['identity']
    defaults = read_conf(repo / 'desired/host/zenbook/account/operator.conf')
    for key in ('uid', 'gid'):
        number = value.get(key, '')
        if not isinstance(number, str) or (number and not re.fullmatch(r'[0-9]+', number)):
            raise ValueError('numeric input')
    uid = int(value.get('uid') or defaults['UID'])
    return validate({'username': value['username'], 'hostname': value['hostname'],
                     'uid': uid, 'gid': int(value.get('gid') or uid),
                     'home': value.get('home') or '/home/' + value['username'],
                     'shell': defaults['SHELL']})


def load(path=CONFIG):
    value = read_conf(path)
    if (set(value) != {'USER', 'UID', 'GID', 'HOME', 'SHELL', 'HOSTNAME', 'SUPPLEMENTARY_GROUPS', 'PASSWORD_STATE'}
            or value['SUPPLEMENTARY_GROUPS'] != 'wheel' or value['PASSWORD_STATE'] != 'required-external'):
        raise ValueError('account policy')
    return validate({'username': value['USER'], 'hostname': value['HOSTNAME'],
                     'uid': int(value['UID']), 'gid': int(value['GID']),
                     'home': value['HOME'], 'shell': value['SHELL']})


def conf(value):
    value = validate(value)
    fields = [('USER', 'username'), ('UID', 'uid'), ('GID', 'gid'), ('HOME', 'home'),
              ('SHELL', 'shell'), ('HOSTNAME', 'hostname')]
    return ''.join(f'{key}={value[name]}\n' for key, name in fields) + 'SUPPLEMENTARY_GROUPS=wheel\nPASSWORD_STATE=required-external\n'


def stage(target_root, private_folder=None):
    destination = target_root / CONFIG.relative_to('/')
    if any(part.is_symlink() for part in (destination, *destination.parents)):
        raise ValueError('identity path')
    if destination.exists():
        previous = load(destination)
        if private_folder is not None and previous != from_private(private_folder):
            raise ValueError('existing target identity differs; preserved')
        return previous
    if private_folder is None:
        raise ValueError('private identity input required')
    value = from_private(private_folder)
    destination.parent.mkdir(parents=True, exist_ok=True, mode=0o755)
    fd, temporary = tempfile.mkstemp(dir=destination.parent)
    try:
        with os.fdopen(fd, 'w') as stream:
            os.fchmod(stream.fileno(), 0o644)
            stream.write(conf(value))
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, destination)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)
    return value


def sudoers(name, value, repo=REPO):
    if name not in SUDOERS:
        raise ValueError('sudoers source')
    value = validate(value)
    baseline = read_conf(repo / 'desired/host/zenbook/account/operator.conf')['USER']
    text = (repo / 'desired/host/zenbook/sudoers' / name).read_text()
    if len(text.splitlines()) != 1 or not text.startswith(baseline + ' ALL='):
        raise ValueError('sudoers anchor')
    return (value['username'] + text[len(baseline):]).encode()


def main(args):
    if args[0] == 'check-private' and len(args) == 2:
        from_private(Path(args[1]))
        print('TARGET_IDENTITY_INPUT=VALID')
    elif args[0] == 'stage' and len(args) == 3:
        stage(Path(args[1]), Path(args[2]) if args[2] else None)
    elif args[0] == 'env' and len(args) in (1, 2):
        value = load(Path(args[1]) if len(args) == 2 else CONFIG)
        for name, key in [('USERNAME', 'username'), ('UID', 'uid'), ('GID', 'gid'),
                          ('HOME', 'home'), ('HOSTNAME', 'hostname'), ('SHELL', 'shell')]:
            print('TARGET_' + name + '=' + shlex.quote(str(value[key])))
    elif args[0] == 'sudoers' and len(args) == 2:
        sys.stdout.buffer.write(sudoers(args[1], load()))
    else:
        return 64
    return 0


if __name__ == '__main__':
    try:
        raise SystemExit(main(sys.argv[1:]))
    except (OSError, ValueError, TypeError, KeyError, IndexError):
        sys.exit('TARGET_IDENTITY=INVALID_OR_CONFLICT (input/target preserved; values omitted)')
