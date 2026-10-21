#!/usr/bin/env python3
"""Finite native service lifecycle; configurations reuse the file journal owner."""
import configparser
import json
import os
from pathlib import Path
import subprocess
import sys

import identity
import payloads

REPO = Path(__file__).resolve().parents[2]
COMPONENTS = {
    'network': [('NetworkManager.service', True, True),
                ('NetworkManager-dispatcher.service', True, False),
                ('NetworkManager-wait-online.service', True, False)],
    'time': [('systemd-timesyncd.service', True, True)],
    'storage': [('fstrim.timer', True, True), ('dev-zram0.swap', False, True)],
    'power': [('acpid.service', True, True)],
    'radio': [('bluetooth.service', True, False)],
    'audio': [('pipewire.socket', True, True), ('pipewire-pulse.socket', True, True),
              ('pipewire.service', False, True), ('pipewire-pulse.service', False, True),
              ('wireplumber.service', True, True)],
}
CONFIGS = {
    'network': [('NetworkManager/conf.d/90-dns-none.conf', '/etc/NetworkManager/conf.d/90-dns-none.conf'),
                ('resolv.conf', '/etc/resolv.conf')],
    'time': [('timesyncd.conf', '/etc/systemd/timesyncd.conf')],
}


def ctl(component, *args, output=False):
    command = ['systemctl', *(['--user'] if component == 'audio' else []), *args]
    if output:
        return subprocess.check_output(command, text=True).strip()
    subprocess.run(command, check=True, stdout=subprocess.DEVNULL)


def unit_info(component, unit):
    result = dict(line.split('=', 1) for line in ctl(component, 'show', unit,
                  '--property=LoadState,UnitFileState,ActiveState', output=True).splitlines())
    if result.get('LoadState') != 'loaded':
        raise ValueError('Required native unit unavailable: ' + unit)
    return result


def enabled(info):
    return info['UnitFileState'] in ('enabled', 'enabled-runtime')


def configuration(component, repo, root):
    result = []
    for source, destination in CONFIGS.get(component, []):
        source = repo / 'core/etc-snapshots/00-baseline' / source
        if not payloads.no_symlinks(source):
            raise ValueError('Configuration source conflict')
        content = source.read_bytes()
        target = root / Path(destination).relative_to('/')
        result.append({'target': target, 'content': content, 'before': payloads.snapshot(target),
                       'expected': {'sha256': payloads.sha(content), 'mode': 0o644,
                                    'uid': payloads.ROOT_OWNER[0], 'gid': payloads.ROOT_OWNER[1]}})
    return result


def check(component, items, root):
    for item in items:
        if not payloads.same(payloads.snapshot(item['target']), item['expected']):
            raise ValueError('Service configuration differs; preserved')
    for unit, enable, start in COMPONENTS[component]:
        info = unit_info(component, unit)
        if enable and not enabled(info):
            raise ValueError('Required unit is not enabled: ' + unit)
        if start and info['ActiveState'] != 'active':
            raise ValueError('Required unit is not active: ' + unit)
    if component == 'network':
        # Static DNS and resolved must not compete; never restart the link owner.
        resolver = unit_info(component, 'systemd-resolved.service')
        if resolver['ActiveState'] == 'active' or enabled(resolver):
            raise ValueError('Competing DNS owner active; preserved')
        subprocess.run(['getent', 'hosts', 'github.com'], check=True, stdout=subprocess.DEVNULL)
    elif component == 'radio':
        conf = configparser.ConfigParser(strict=False)
        conf.read(root / 'etc/bluetooth/main.conf')
        if conf.get('Policy', 'AutoEnable', fallback='').lower() != 'false':
            raise ValueError('Bluetooth radio policy differs; preserved')
    elif component == 'audio':
        subprocess.run(['pw-cli', 'info', '0'], check=True, stdout=subprocess.DEVNULL)


def lifecycle(mode, component, operator, repo=REPO, root=Path('/'), revision=None):
    operator = identity.validate(operator)
    root = root.absolute()
    revision = revision or subprocess.check_output(
        ['git', '-c', 'safe.directory=' + str(repo), '-C', str(repo), 'rev-parse', 'HEAD'], text=True).strip()
    context = {'revision': revision, 'operator': operator, 'root': str(root), 'component': component}
    home = root / Path(operator['home']).relative_to('/')
    state = ((home / '.local/state/arch-blueprint-install/services') if component == 'audio'
             else root / 'var/lib/arch-blueprint-install/services')
    if not payloads.no_symlinks(state):
        raise ValueError('Service state path conflict')
    if mode != 'verify':
        payloads.parents(state / 'component.json', home, operator)
        state.chmod(0o700)
    path, files_path = state / (component + '.json'), state / (component + '-files.json')
    if not payloads.no_symlinks(path) or not payloads.no_symlinks(files_path):
        raise ValueError('Service journal path conflict')
    receipt = json.loads(path.read_text()) if path.exists() else None
    files = json.loads(files_path.read_text()) if files_path.exists() else None
    if receipt and receipt['context'] != context:
        raise ValueError('Service source/identity context differs; preserved')
    items = configuration(component, repo, root)
    if mode == 'verify':
        if not receipt or receipt['status'] != 'COMMITTED':
            raise ValueError('Service apply has not completed')
        check(component, items, root)
    elif mode == 'rollback':
        if not receipt or receipt['status'] == 'ROLLED_BACK':
            return
        receipt['status'] = 'ROLLING_BACK'
        payloads.save(path, receipt)
        # Only native units listed by this component are restored. No radio,
        # connection or unrelated container/service is reset.
        for unit, enable, start in reversed(COMPONENTS[component]):
            before = receipt['units'][unit]
            now = unit_info(component, unit)
            if start and before['ActiveState'] != 'active' and now['ActiveState'] == 'active':
                ctl(component, 'stop', unit)
            if enable and not enabled(before) and enabled(now):
                ctl(component, 'disable', unit)
        if files and files['status'] != 'ROLLED_BACK':
            payloads.recover(files_path, files)
        if component == 'network':
            subprocess.run(['nmcli', 'general', 'reload', 'conf'], check=True)
        elif component == 'time' and receipt['units']['systemd-timesyncd.service']['ActiveState'] == 'active':
            ctl(component, 'restart', 'systemd-timesyncd.service')
        receipt['status'] = 'ROLLED_BACK'
        payloads.save(path, receipt)
    elif mode == 'apply':
        if component == 'network':
            resolver = unit_info(component, 'systemd-resolved.service')
            if resolver['ActiveState'] == 'active' or enabled(resolver):
                raise ValueError('Competing DNS owner configured; preserved')
        if receipt and receipt['status'] == 'COMMITTED':
            # Preserve the first before-state; repeated apply may restart a
            # stopped required unit, but it cannot silently overwrite config drift.
            for item in items:
                if not payloads.same(item['before'], item['expected']):
                    raise ValueError('Service configuration drift; preserved')
        else:
            if not receipt or receipt['status'] == 'ROLLED_BACK':
                receipt = {'context': context, 'status': 'APPLYING', 'configuration_activated': False, 'units': {
                    unit: unit_info(component, unit) for unit, _, _ in COMPONENTS[component]}}
                payloads.save(path, receipt)
            if files and files['status'] in ('APPLYING', 'RECOVERY_REQUIRED'):
                payloads.recover(files_path, files)
                items = configuration(component, repo, root)
            if not files or files['status'] == 'ROLLED_BACK':
                files = {'context': context, 'status': 'APPLYING', 'changes': []}
                payloads.save(files_path, files)
                try:
                    for item in items:
                        if not payloads.same(item['before'], item['expected']):
                            payloads.change(item, home, operator, files_path, files)
                    files['status'] = 'COMMITTED'
                    payloads.save(files_path, files)
                except Exception:
                    payloads.recover(files_path, files)
                    raise
        for item in items:
            if not payloads.same(payloads.snapshot(item['target']), item['expected']):
                raise ValueError('Service configuration drift; preserved')
        if not receipt.get('configuration_activated'):
            if component == 'network':
                subprocess.run(['nmcli', 'general', 'reload', 'conf'], check=True)
            elif component == 'time' and unit_info(component, 'systemd-timesyncd.service')['ActiveState'] == 'active':
                ctl(component, 'restart', 'systemd-timesyncd.service')
            receipt['configuration_activated'] = True
            payloads.save(path, receipt)
        for unit, enable, start in COMPONENTS[component]:
            info = unit_info(component, unit)
            if enable and not enabled(info):
                if info['UnitFileState'] not in ('disabled', 'indirect'):
                    raise ValueError('Refuse non-enableable unit: ' + unit)
                ctl(component, 'enable', unit)
            if start and info['ActiveState'] != 'active':
                ctl(component, 'start', unit)
        check(component, items, root)
        receipt['status'] = 'COMMITTED'
        receipt['files'] = [{k: v for k, v in item['expected'].items()} | {'path': str(item['target'])} for item in items]
        payloads.save(path, receipt)
    else:
        raise ValueError('Unknown service operation')
    print('SERVICE_' + component.upper() + '=' + ('ROLLED_BACK' if mode == 'rollback' else 'PASS'))


def main(args):
    worker = args[:1] == ['worker']
    if worker:
        args = args[1:]
    if len(args) != 2 or args[0] not in ('apply', 'verify', 'rollback') or args[1] not in COMPONENTS:
        return 64
    mode, component = args
    operator = identity.load()
    if component == 'audio':
        if (os.getuid(), os.getgid(), str(Path.home())) != (operator['uid'], operator['gid'], operator['home']):
            raise ValueError('Audio requires the selected native user session')
    elif worker:
        if os.geteuid() != 0 or int(os.environ.get('SUDO_UID', '-1')) != operator['uid']:
            raise ValueError('Service worker requires selected operator sudo')
        revision = subprocess.check_output(['git', '-c', 'safe.directory=' + str(REPO),
                                            '-C', str(REPO), 'rev-parse', 'HEAD'], text=True).strip()
        if Path('/var/lib/arch-blueprint-install/revision').read_text().strip() != revision:
            raise ValueError('Service worker requires recorded target source')
    else:
        return subprocess.run(['sudo', 'python3', str(REPO / 'scripts/installer/services.py'),
                               'worker', mode, component]).returncode
    lifecycle(mode, component, operator)
    return 0


if __name__ == '__main__':
    try:
        raise SystemExit(main(sys.argv[1:]))
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        print('NATIVE_SERVICES=FAIL (' + type(error).__name__ + ')', file=sys.stderr)
        raise SystemExit(1)
