#!/usr/bin/env python3
"""Read-only semantic checks shared by acceptance and update compatibility proof."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import struct
import sys


def pam_valid(text, included, login=False):
    lines = text.splitlines()
    anchors = [i for i, line in enumerate(lines)
               if re.fullmatch(r'\s*auth\s+include\s+' + re.escape(included) + r'\s*', line)]
    howdy = [i for i, line in enumerate(lines)
             if re.fullmatch(r'\s*auth\s+sufficient\s+pam_howdy\.so\s*', line)]
    # Refuse any other active occurrence rather than accepting a commented/string match.
    occurrences = [i for i, line in enumerate(lines)
                   if not line.lstrip().startswith('#') and 'pam_howdy.so' in line]
    if len(anchors) != 1 or len(howdy) != 1 or occurrences != howdy or howdy[0] >= anchors[0]:
        return False
    if login:
        gates = [i for i, line in enumerate(lines)
                 if re.match(r'\s*auth\s+required\s+pam_nologin\.so(?:\s|$)', line)]
        if len(gates) != 1 or gates[0] >= howdy[0]:
            return False
    return True


def output(*args):
    return subprocess.check_output(args, stderr=subprocess.DEVNULL)


def evidence_context(repo):
    return {
        'revision': output('git', '-C', str(repo), 'rev-parse', 'HEAD').decode().strip(),
        'tree': output('git', '-C', str(repo), 'rev-parse', 'HEAD^{tree}').decode().strip(),
        'boot_id': Path('/proc/sys/kernel/random/boot_id').read_text().strip(),
        'package_set_sha256': hashlib.sha256(output('pacman', '-Q')).hexdigest(),
    }


def fingerprint(repo):
    digest = hashlib.sha256()
    digest.update(output('git', '-C', str(repo), 'rev-parse', 'HEAD'))
    digest.update(output('pacman', '-Q'))
    digest.update(Path('/proc/sys/kernel/random/boot_id').read_bytes())
    for path in ('/etc/pam.d/login', '/etc/pam.d/sudo', '/etc/pam.d/browser-auth',
                 '/etc/howdy/config.ini', '/etc/kernel/cmdline',
                 '/boot/EFI/Linux/arch-linux.efi', '/boot/EFI/Linux/arch-linux-lts.efi'):
        digest.update(Path(path).read_bytes())
    return digest.hexdigest()


def pe_section(path, wanted):
    data = path.read_bytes()
    offset = struct.unpack_from('<I', data, 0x3c)[0]
    if data[offset:offset+4] != b'PE\0\0':
        raise ValueError('Not a PE image')
    count = struct.unpack_from('<H', data, offset+6)[0]
    optional = struct.unpack_from('<H', data, offset+20)[0]
    for number in range(count):
        section = offset + 24 + optional + number*40
        name = data[section:section+8].rstrip(b'\0').decode('ascii')
        if name == wanted:
            size = struct.unpack_from('<I', data, section+8)[0]
            raw_size, start = struct.unpack_from('<II', data, section+16)
            if size > raw_size or start+size > len(data):
                raise ValueError('Invalid PE section bounds')
            return data[start:start+size]
    raise ValueError('Missing PE section')


def signed_files_valid(records, expected):
    if not isinstance(records, list) or len(records) != len(expected):
        return False
    if any(not isinstance(r, dict) or type(r.get('is_signed')) is not int or r['is_signed'] != 1 for r in records):
        return False
    names = [r.get('file_name') for r in records]
    return len(set(names)) == len(names) and set(names) == set(expected)


def firmware_defaults_valid(directory=Path('/sys/firmware/efi/efivars')):
    # sbctl enroll-keys -m -f imports dbDefault and KEKDefault. Their absence
    # blocked actual OVMF enrollment; discover that before accepting disk erasure.
    for name in ('dbDefault', 'KEKDefault'):
        path = directory / f'{name}-8be4df61-93ca-11d2-aa0d-00e098032b8c'
        data = path.read_bytes()
        if len(data) < 32 or int.from_bytes(data[:4], 'little') & 1:
            return False  # Defaults must be volatile, as required by sbctl.
        offset = 4
        while offset < len(data):
            if len(data) - offset < 28:
                return False
            size, header, signature = struct.unpack_from('<III', data, offset + 16)
            body = size - 28 - header
            if (signature <= 16 or body < signature or body % signature
                    or size > len(data) - offset):
                return False
            offset += size
    return True


def direct_entry(text, partuuid, current_only=True):
    current = re.search(r'^BootCurrent: ([A-Fa-f0-9]{4})$', text, re.M)
    if current_only and not current:
        return False
    for line in text.splitlines():
        entry = re.fullmatch(r'Boot([A-Fa-f0-9]{4})\*?\s+(.+)', line)
        if not entry or (current_only and entry[1].lower() != current[1].lower()):
            continue
        description = entry[2].lower()
        if ('arch linux uki direct' in description and partuuid and
                f',gpt,{partuuid.lower()},' in description and
                r'\efi\linux\arch-linux.efi' in description):
            return True
    return False


def main(mode, repo):
    if mode == 'firmware-defaults':
        return firmware_defaults_valid()
    if mode == 'pam':
        return (pam_valid(Path('/etc/pam.d/sudo').read_text(), 'system-auth')
                and pam_valid(Path('/etc/pam.d/login').read_text(), 'system-local-login', True))
    if mode == 'context':
        print(json.dumps(evidence_context(repo)))
        return True
    if mode == 'fingerprint':
        print(fingerprint(repo))
        return True
    if mode == 'signatures':
        expected = ['/boot/EFI/Linux/arch-linux.efi', '/boot/EFI/Linux/arch-linux-lts.efi']
        # sbctl intentionally returns zero for unsigned, missing and invalid files.
        # Parse its structured per-file result; exit status alone cannot prove signing.
        records = json.loads(output('sudo', 'sbctl', '--json', 'verify', *expected))
        return signed_files_valid(records, expected)
    if mode in ('boot-path', 'boot-entry'):
        text = output('sudo', 'efibootmgr', '-v').decode()
        partuuid = output('findmnt', '-nro', 'PARTUUID', '/boot').decode().strip()
        return direct_entry(text, partuuid, current_only=mode == 'boot-path')
    if mode == 'editor':
        data = Path.home() / '.local/share/nvim'
        lock = json.loads((repo / 'desired/portable/nvim/lazy-lock.json').read_text())
        for name, entry in lock.items():
            if output('git', '-C', str(data / 'lazy' / name), 'rev-parse', 'HEAD').decode().strip() != entry['commit']:
                return False
        tools = ('gopls', 'intelephense', 'lua-language-server', 'typescript-language-server',
                 'vscode-html-language-server', 'vscode-css-language-server', 'vscode-json-language-server',
                 'emmet-language-server', 'prettier', 'stylua')
        return all(os.access(data / 'mason/bin' / name, os.X_OK) for name in tools)
    if mode == 'uki':
        uki = Path('/boot/EFI/Linux/arch-linux.efi')
        release = pe_section(uki, '.uname').rstrip(b'\0\n').decode()
        cmdline = pe_section(uki, '.cmdline').rstrip(b'\0\n').decode().strip()
        return (release == output('uname', '-r').decode().strip()
                and cmdline == Path('/etc/kernel/cmdline').read_text().strip()
                and hashlib.sha256(pe_section(uki, '.linux')).digest()
                == hashlib.sha256(Path('/boot/vmlinuz-linux').read_bytes()).digest())
    if mode == 'signing-hooks':
        hooks = ('/usr/lib/initcpio/post/sbctl', '/usr/share/libalpm/hooks/zz-sbctl.hook')
        return all(Path(h).is_file() and output('pacman', '-Qqo', h).strip() == b'sbctl' for h in hooks)
    return False


if __name__ == '__main__':
    try:
        success = main(sys.argv[1], Path(sys.argv[2]) if len(sys.argv) > 2 else Path.cwd())
    except (OSError, ValueError, TypeError, struct.error, subprocess.CalledProcessError):
        success = False
    sys.exit(0 if success else 1)
