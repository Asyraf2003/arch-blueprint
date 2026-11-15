#!/usr/bin/env python3
"""Reconstruct permanent OLED protection with its independent Openbox startup."""
import argparse
import ast
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import stat
import subprocess
import tempfile
import time


REPO = Path(__file__).resolve().parents[1]
BEGIN = '# BEGIN arch-blueprint OLED pixel shift'
END = '# END arch-blueprint OLED pixel shift'
IMPORT = 'dbus-update-activation-environment --systemd --all'


def startup_path():
    config = Path(os.environ.get('XDG_CONFIG_HOME') or Path.home() / '.config')
    return config / 'openbox/autostart'


def startup_block():
    source = (REPO / 'desired/host/zenbook/openbox/autostart').read_text()
    if source.count(BEGIN) != 1 or source.count(END) != 1:
        raise ValueError('canonical OLED startup block is not unique')
    return source[source.index(BEGIN):source.index(END) + len(END)] + '\n'


def startup_text(current):
    block = startup_block()
    if BEGIN in current or END in current:
        if current.count(BEGIN) != 1 or current.count(END) != 1 or current.count(block) != 1:
            raise ValueError('preserving changed/duplicate OLED startup block')
        if current.index(block) < current.index(IMPORT):
            raise ValueError('OLED startup precedes X11 environment import')
        return current
    if not current:
        current = IMPORT + '\n'
    lines = list(re.finditer(r'^' + re.escape(IMPORT) + r'[ \t]*\n', current, re.M))
    if len(lines) != 1:
        raise ValueError('Openbox must import the X11 environment exactly once before OLED')
    position = lines[0].end()
    return current[:position] + block + current[position:]


def assets():
    home = Path.home()
    config = Path(os.environ.get('XDG_CONFIG_HOME') or home / '.config')
    return [
        (REPO / 'desired/host/zenbook/bin/oled', home / 'bin/oled', 0o755),
        (REPO / 'desired/host/zenbook/oled/shift.py',
         home / '.local/libexec/arch-blueprint/oled-shift', 0o755),
        (plugin_source(), home / '.local/libexec/arch-blueprint/oled-render.so', 0o755),
        *[(REPO / 'desired/host/zenbook/oled' / name,
           config / 'systemd/user' / name, 0o644)
          for name in ('blueprint-oled-shift.service', 'blueprint-oled-shift-probe.service')],
        (REPO / 'desired/host/zenbook/oled/picom.desktop', config / 'autostart/picom.desktop', 0o644),
    ]


def plugin_source():
    root = REPO / 'desired/host/zenbook/oled'
    inputs = [root / 'render.c', root / 'include/types.h',
              Path('/usr/include/picom/api.h'), Path('/usr/include/picom/backend.h')]
    key = hashlib.sha256(b''.join(path.read_bytes() for path in inputs)).hexdigest()
    cache = Path(os.environ.get('XDG_CACHE_HOME') or Path.home() / '.cache')
    return cache / 'arch-blueprint/oled-shift' / (key + '.so')


def build_plugin():
    target = plugin_source()
    guard(target)
    # Rebuild from canonical inputs; a filename in a writable cache is not
    # sufficient proof of the binary's provenance. Identical bytes keep the
    # installed worker, receipt and active session unchanged.
    target.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    root = REPO / 'desired/host/zenbook/oled'
    flags = shlex.split(subprocess.check_output(
        ['pkg-config', '--cflags', '--libs', 'pixman-1', 'xcb'], text=True))
    fd, temporary = tempfile.mkstemp(prefix='.render-', suffix='.so', dir=target.parent)
    os.close(fd)
    try:
        subprocess.run(['/usr/bin/cc', '-std=gnu11', '-Wall', '-Wextra', '-Werror',
                        '-Wno-missing-braces', '-O2', '-fPIC', '-shared', '-Wl,-z,relro,-z,now',
                        '-I' + str(root / 'include'), str(root / 'render.c'), '-o', temporary,
                        *flags], check=True, timeout=30)
        os.chmod(temporary, 0o755)
        os.replace(temporary, target)
    finally:
        Path(temporary).unlink(missing_ok=True)


def receipt_path():
    state = Path(os.environ.get('XDG_STATE_HOME') or Path.home() / '.local/state')
    return state / 'arch-blueprint/oled-shift/install.json'


def canonical_link(path):
    sources = {target: source for source, target, _ in assets()}
    sources[startup_path()] = REPO / 'desired/host/zenbook/openbox/autostart'
    return path in sources and path.is_symlink() and path.resolve() == sources[path].resolve()


def guard(path):
    for item in (path, *path.parents):
        if item.is_symlink() and not (item == path and canonical_link(path)):
            raise ValueError(f'refusing symlink: {item}')
    if path.exists() and (not path.is_file() or path.stat().st_uid != os.getuid()):
        raise ValueError(f'not a regular file owned by current user: {path}')


def fingerprint(path):
    guard(path)
    if not path.exists():
        return None
    return dict(sha256=hashlib.sha256(path.read_bytes()).hexdigest(),
                mode=stat.S_IMODE(path.stat().st_mode))


def manifest():
    expected = {}
    for source, target, mode in assets():
        found = fingerprint(source)
        if found is None:
            raise ValueError('build plugin with install/reconstruct before verification')
        expected[str(target)] = found | {'mode': mode}
    return expected


def atomic(path, data, mode):
    guard(path)
    if canonical_link(path):
        if path.read_bytes() != data or stat.S_IMODE(path.stat().st_mode) != mode:
            raise ValueError(f'preserving canonical link with different requested content/mode: {path}')
        return
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    fd, name = tempfile.mkstemp(prefix='.' + path.name, dir=path.parent)
    try:
        with os.fdopen(fd, 'wb') as stream:
            stream.write(data)
        os.chmod(name, mode)
        os.replace(name, path)
    finally:
        Path(name).unlink(missing_ok=True)


def load_receipt():
    path = receipt_path()
    guard(path)
    if not path.exists():
        return None
    receipt = json.loads(path.read_text())
    paths = {str(target) for _, target, _ in assets()}
    old = paths - {str(Path(os.environ.get('XDG_CONFIG_HOME') or Path.home() / '.config') / 'autostart/picom.desktop')}
    legacy = old - {str(Path.home() / '.local/libexec/arch-blueprint/oled-render.so')}
    if receipt.get('schema') != 1 or set(receipt.get('files', {})) not in (paths, old, legacy, paths - {str(Path.home() / '.local/libexec/arch-blueprint/oled-render.so')}):
        raise ValueError('installation receipt has unexpected paths/schema')
    return receipt['files']


def verify():
    expected = manifest()
    receipt = load_receipt()
    if receipt != expected:
        raise ValueError('receipt does not match this canonical source')
    for path, wanted in expected.items():
        if fingerprint(Path(path)) != wanted:
            raise ValueError(f'installed file differs: {path}')
    target = startup_path()
    guard(target)
    current = target.read_text()
    if startup_text(current) != current or startup_block() not in current:
        raise ValueError('Openbox OLED startup is absent')
    receipt = json.loads(receipt_path().read_text())
    if receipt.get('startup_sha256') != hashlib.sha256(startup_block().encode()).hexdigest():
        raise ValueError('OLED startup receipt differs')
    return expected


def install():
    build_plugin()
    cli, helper, *_ = assets()
    subprocess.run(['bash', '-n', str(cli[0])], check=True)
    ast.parse(helper[0].read_text())
    expected = manifest()
    receipt = load_receipt()
    startup = startup_path()
    before_startup = fingerprint(startup)
    current_startup = startup.read_text() if before_startup else ''
    candidate_startup = startup_text(current_startup)
    subprocess.run(['bash', '-n'], input=candidate_startup, text=True, check=True)
    try:
        verify()
    except (OSError, ValueError):
        pass
    else:
        print('OLED_INSTALL=UNCHANGED\nSTARTUP=OPENBOX\nPC_MODES=INDEPENDENT')
        return
    original = {}
    for _, target, _ in assets():
        actual = fingerprint(target)
        if (actual is not None and actual != (receipt or expected).get(str(target))
                and not (canonical_link(target) and actual == expected.get(str(target)))):
            raise ValueError(f'preserving unowned/modified file: {target}')
        original[target] = (target.read_bytes(), actual['mode']) if actual else None
    original[startup] = (startup.read_bytes(), before_startup['mode']) if before_startup else None
    # A live/crashed lease needs its native recovery helper, not replacement.
    runtime = os.environ.get('XDG_RUNTIME_DIR')
    if runtime and any((Path(runtime) / 'arch-blueprint').glob('oled-shift-*/lease.json')):
        raise ValueError('run oled off in the native session before changing pilot files')
    receipt_file = receipt_path()
    previous_receipt = receipt_file.read_bytes() if receipt_file.exists() else None
    try:
        for source, target, mode in assets():
            if fingerprint(target) != expected[str(target)]:
                atomic(target, source.read_bytes(), mode)
        if candidate_startup != current_startup:
            atomic(startup, candidate_startup.encode(), before_startup['mode'] if before_startup else 0o755)
        data = (json.dumps(dict(schema=1, files=expected,
                    startup_sha256=hashlib.sha256(startup_block().encode()).hexdigest()), indent=2) + '\n').encode()
        atomic(receipt_file, data, 0o600)
        verify()
    except BaseException:
        for target, old in original.items():
            if old is None:
                target.unlink(missing_ok=True)
            else:
                atomic(target, *old)
        if previous_receipt is None:
            receipt_file.unlink(missing_ok=True)
        else:
            atomic(receipt_file, previous_receipt, 0o600)
        raise
    print(f'OLED_INSTALL=PASS\nFILES={len(expected)}\nSERVICES_NOT_STARTED=YES\nSTARTUP=OPENBOX\nPC_MODES=INDEPENDENT')


def reconstruct():
    install()
    if os.environ.get('DISPLAY'):
        subprocess.run([str(assets()[0][1]), '_session'], check=True, timeout=70)
    else:
        print('OLED_ACTIVATION=NEXT_OPENBOX_SESSION')


def native():
    verify()
    cli = assets()[0][1]
    started = int(time.time())
    result = subprocess.run([str(cli), 'test'], capture_output=True, text=True, timeout=65)
    observed = subprocess.run([str(cli), 'status'], capture_output=True, text=True, timeout=12)
    report = dict(schema=1, started_epoch=started, test_exit=result.returncode,
                  stdout=result.stdout, stderr=result.stderr,
                  status=json.loads(observed.stdout) if observed.returncode == 0 else None,
                  production_worker_started=False)
    report['api_pass'] = (result.returncode == 0 and report['status'] is not None
                          and report['status'].get('native_api') == 'PASS_FOR_THIS_SOURCE_AND_PANEL')
    if not report['api_pass']:
        journal = subprocess.run(['journalctl', '--user', '--unit=blueprint-oled-shift-probe.service',
                                  f'--since=@{started}', '--no-pager', '-o', 'cat', '-n', '40'],
                                 capture_output=True, text=True, timeout=8)
        report['probe_journal'] = journal.stdout
    path = receipt_path().parent / 'native-run.json'
    atomic(path, (json.dumps(report, indent=2) + '\n').encode(), 0o600)
    print('OLED_NATIVE_API=' + ('PASS' if report['api_pass'] else 'FAIL'))
    print('REPORT=' + str(path))
    print('PRODUCTION_ACTIVATION=NOT_REQUESTED')
    if not report['api_pass']:
        raise ValueError('native probe belum lulus; lihat native-run.json, pilot tetap OFF')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('install', 'verify', 'native', 'reconstruct'))
    args = parser.parse_args()
    try:
        if args.action == 'install':
            install()
        elif args.action == 'reconstruct':
            reconstruct()
        elif args.action == 'verify':
            expected = verify()
            print(f'OLED_FILES=PASS ({len(expected)}/{len(expected)} plus independent Openbox startup)')
        else:
            native()
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(1, f'UNAVAILABLE: {error}\n')


if __name__ == '__main__':
    main()
