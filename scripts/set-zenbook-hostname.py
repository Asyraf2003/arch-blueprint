#!/usr/bin/env python3
"""Set the approved hostname, retaining local X11 cookies and rollback files."""
import os
from pathlib import Path
import shutil
import socket
import subprocess
import sys
import tempfile


def main():
    if os.geteuid() == 0:
        raise RuntimeError('Run as asyraf, without sudo; this script delegates only host identity writes.')
    old = socket.gethostname()
    if old not in ('asyraf-zenbook', 'zenbook'):
        raise RuntimeError(f'unreviewed hostname: {old}')
    # Check root availability before editing Xauthority. No cookie is printed or put in argv.
    subprocess.run(['sudo', '-v'], check=True)
    state = Path.home() / '.local/state/arch-blueprint/hostname'
    state.mkdir(parents=True, exist_ok=True, mode=0o700)
    state.chmod(0o700)
    backup = Path(tempfile.mkdtemp(prefix='before-', dir=state))
    auth = Path(os.environ.get('XAUTHORITY', Path.home() / '.Xauthority'))
    if auth.is_symlink():
        raise RuntimeError('Xauthority symlink refused')
    if auth.is_file():
        shutil.copy2(auth, backup / 'Xauthority')
        # FamilyLocal numerical records encode the hostname. Preserve each local display.
        entries = subprocess.run(['xauth', '-f', str(auth), 'nlist'], check=True,
                                 capture_output=True, text=True).stdout.splitlines()
        candidates = {}
        for line in entries:
            parts = line.split()
            if len(parts) != 9 or parts[0] != '0100':
                continue
            if bytes.fromhex(parts[2]).decode(errors='replace') not in (old, 'frankenstein', 'zenbook'):
                continue
            if bytes.fromhex(parts[6]) != b'MIT-MAGIC-COOKIE-1':
                continue
            candidates.setdefault(parts[4], {})[parts[8]] = parts
        aliases = {}
        for display, choices in candidates.items():
            if len(choices) == 1:
                selected = next(iter(choices.values()))[:]
            else:
                # A previous login can leave conflicting local aliases. Test each
                # cookie against the actual server, never choose by file order.
                valid = []
                number = bytes.fromhex(display).decode('ascii')
                for candidate in choices.values():
                    probe = candidate[:]
                    probe[1:3] = [f'{len(old.encode()):04x}', old.encode().hex()]
                    with tempfile.TemporaryDirectory(prefix='xauth-probe-', dir=backup) as tmp:
                        probe_auth = Path(tmp) / 'authority'
                        probe_auth.touch(mode=0o600)
                        subprocess.run(['xauth', '-f', str(probe_auth), 'nmerge', '-'],
                                       input=' '.join(probe) + '\n', text=True,
                                       capture_output=True, check=True)
                        env = dict(os.environ, XAUTHORITY=str(probe_auth), DISPLAY=':' + number)
                        try:
                            result = subprocess.run(['xset', 'q'], env=env,
                                                    capture_output=True, timeout=5)
                        except subprocess.TimeoutExpired:
                            continue
                        if result.returncode == 0:
                            valid.append(candidate)
                if len(valid) != 1:
                    current_display = os.environ.get('DISPLAY', '').split('.')[0]
                    if current_display in (':' + number, 'unix:' + number):
                        raise RuntimeError('Cannot identify one valid cookie for the active display; hostname unchanged.')
                    print(f'X11_DISPLAY_{number}=INACTIVE_OR_AMBIGUOUS_SKIPPED')
                    continue
                selected = valid[0][:]
            selected[1:3] = ['0007', 'zenbook'.encode().hex()]
            aliases[display] = selected
        if aliases:
            data = '\n'.join(' '.join(parts) for parts in aliases.values()) + '\n'
            subprocess.run(['xauth', '-f', str(auth), 'nmerge', '-'], input=data,
                           check=True, text=True, capture_output=True)
            print(f'X11_HOST_ALIASES={len(aliases)}')
    # Root script is fixed and supplied on stdin; no credential contents cross this boundary.
    root_code = r'''
import os, pathlib, re, shutil, socket, subprocess, tempfile
root = pathlib.Path('/var/lib/arch-blueprint')
root.mkdir(mode=0o700, parents=True, exist_ok=True)
backup = pathlib.Path(tempfile.mkdtemp(prefix='hostname-before-', dir=root))
hosts = pathlib.Path('/etc/hosts')
hostname = pathlib.Path('/etc/hostname')
for path in (hosts, hostname):
    if path.is_symlink() or not path.is_file():
        raise RuntimeError('unexpected host identity file')
    shutil.copy2(path, backup / path.name)
before = hosts.read_text()
after = re.sub(r'(?<![\w.-])asyraf-zenbook(?=\.localdomain|[\s#]|$)', 'zenbook', before)
if not any('zenbook' in line.split('#', 1)[0].split()[1:] for line in after.splitlines()):
    after += '\n127.0.0.1 zenbook.localdomain zenbook\n'
try:
    hosts.write_text(after)
    subprocess.run(['hostnamectl', 'set-hostname', 'zenbook'], check=True)
    if socket.gethostname() != 'zenbook' or hostname.read_text().strip() != 'zenbook':
        raise RuntimeError('hostname readback mismatch')
except Exception:
    shutil.copy2(backup / 'hosts', hosts)
    shutil.copy2(backup / 'hostname', hostname)
    subprocess.run(['hostnamectl', 'set-hostname', (backup / 'hostname').read_text().strip()], check=True)
    raise
print('HOSTNAME=zenbook')
print('ROOT_BACKUP=' + str(backup))
'''
    subprocess.run(['sudo', 'python3', '-c', root_code], check=True)
    print(f'USER_BACKUP={backup}')
    print('New terminal: asyraf@zenbook$ (existing terminals: source ~/.bashrc)')


if __name__ == '__main__':
    try:
        main()
    except (RuntimeError, OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(f'HOSTNAME=UNAVAILABLE: {exc}', file=sys.stderr)
        sys.exit(1)
