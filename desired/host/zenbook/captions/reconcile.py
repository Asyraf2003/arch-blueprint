#!/usr/bin/env python3
"""Pinned caption assets only; native packages/CLI have their existing owners."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import urllib.request

HERE = Path(__file__).resolve().parent
TARGET = Path.home()/'bin/.teks'
STATE = Path(os.environ.get('XDG_STATE_HOME', str(Path.home()/'.local/state')))/'arch-blueprint/captions/deploy'
NAMES = ('ggml-base-q5_1.bin', 'model.json', 'LICENSE.model')


def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()


def safe(path):
    if any(p.is_symlink() for p in (path, *path.parents)):
        raise RuntimeError('symlink ditolak: '+str(path))
    if path.exists() and (not path.is_file() or path.stat().st_uid != os.getuid()):
        raise RuntimeError('file/pemilik tidak cocok: '+str(path))


def inactive():
    value = os.environ.get('XDG_RUNTIME_DIR')
    if value:
        owner = Path(value)/'arch-blueprint/ai-teks/owner.json'
        safe(owner)
        if owner.exists():
            record = json.loads(owner.read_text())
            if record.get('phase') not in (None, 'STOPPED'):
                raise RuntimeError('caption belum OFF/recovery; ai teks off dahulu.')


def metadata():
    data = json.loads((HERE/'model.json').read_text())
    if data['model'] != NAMES[0] or len(data['sha256']) != 64:
        raise RuntimeError('metadata model salah.')
    return data


def verify():
    for name in NAMES:
        path = TARGET/name; safe(path)
        if not path.is_file() or path.stat().st_mode & 0o777 != 0o600:
            raise RuntimeError('asset belum cocok: '+name)
    if sha(TARGET/NAMES[0]) != metadata()['sha256'] or (TARGET/NAMES[0]).stat().st_size != metadata()['size']:
        raise RuntimeError('checksum/ukuran model salah.')
    for name in NAMES[1:]:
        if sha(TARGET/name) != sha(HERE/name): raise RuntimeError('metadata/lisensi tidak cocok.')
    for tool in ('whisper-cli', 'pw-record'):
        subprocess.run([tool, '--version'], check=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, timeout=5)
    print('CAPTIONS_ASSETS=PASS\nCAPTIONS_ACTIVATION=UNCHANGED')


def install(source, target):
    fd, temporary = tempfile.mkstemp(prefix='.'+target.name+'.', dir=target.parent)
    try:
        os.fchmod(fd, 0o600)
        with os.fdopen(fd, 'wb') as output, source.open('rb') as input:
            shutil.copyfileobj(input, output)
        Path(temporary).replace(target)
    finally: Path(temporary).unlink(missing_ok=True)


def apply():
    inactive()
    for path in (TARGET, STATE):
        if any(p.is_symlink() for p in (path, *path.parents)): raise RuntimeError('direktori symlink ditolak.')
        path.mkdir(parents=True, exist_ok=True, mode=0o700)
    latest = STATE/'latest.json'; safe(latest)
    known = json.loads(latest.read_text()) if latest.exists() else None
    data = metadata()
    for name in NAMES:
        path = TARGET/name; safe(path)
        expected = (known['after'].get(name) if known else
                    data['sha256'] if name == NAMES[0] else sha(HERE/name))
        if path.exists() and sha(path) != expected:
            raise RuntimeError('asset existing/drift belum direview: '+name)
    with tempfile.TemporaryDirectory(prefix='caption-assets-') as directory:
        model = Path(directory)/NAMES[0]
        cache = Path.home()/'.cache/arch-blueprint/live-captions'/NAMES[0]
        if cache.is_file() and not cache.is_symlink() and sha(cache) == data['sha256']:
            shutil.copyfile(cache, model)
        else:
            with urllib.request.urlopen(data['url'], timeout=30) as source, model.open('wb') as output:
                shutil.copyfileobj(source, output)
        if sha(model) != data['sha256'] or model.stat().st_size != data['size']:
            raise RuntimeError('download model bukan asset pinned.')
        backup = Path(tempfile.mkdtemp(prefix='backup.', dir=STATE)); backup.chmod(0o700)
        before = {}
        for name in NAMES:
            path = TARGET/name
            before[name] = sha(path) if path.exists() else None
            if path.exists(): install(path, backup/name)
        (backup/'before.json').write_text(json.dumps(before))
        try:
            install(model, TARGET/NAMES[0])
            for name in NAMES[1:]: install(HERE/name, TARGET/name)
            verify()
        except BaseException:
            for name, digest in before.items():
                if digest is None: (TARGET/name).unlink(missing_ok=True)
                else: install(backup/name, TARGET/name)
            raise
        receipt = dict(backup=str(backup), before=before, after={n:sha(TARGET/n) for n in NAMES})
        (backup/'receipt.json').write_text(json.dumps(receipt))
        install(backup/'receipt.json', latest)
        print('CAPTIONS_ASSETS_APPLY=PASS\nBACKUP='+str(backup))


def rollback(path):
    inactive(); backup = Path(path)
    if backup.parent != STATE or not backup.name.startswith('backup.') or backup.is_symlink():
        raise RuntimeError('backup bukan deployment caption.')
    receipt = json.loads((backup/'receipt.json').read_text())
    if set(receipt['before']) != set(NAMES) or set(receipt['after']) != set(NAMES):
        raise RuntimeError('receipt asset tidak lengkap.')
    for name in NAMES:
        current = TARGET/name; safe(current)
        if not current.is_file() or sha(current) != receipt['after'][name]: raise RuntimeError('asset berubah sesudah apply.')
        if receipt['before'][name] is not None:
            saved = backup/name; safe(saved)
            if sha(saved) != receipt['before'][name]: raise RuntimeError('backup berubah.')
    for name in NAMES:
        if receipt['before'][name] is None: (TARGET/name).unlink()
        else: install(backup/name, TARGET/name)
    (STATE/'latest.json').unlink(missing_ok=True)
    print('CAPTIONS_ASSETS_ROLLBACK=PASS (file saja; paket native tetap)')


if __name__ == '__main__':
    try:
        if os.getuid() == 0: raise RuntimeError('jalankan sebagai operator, bukan root.')
        if sys.argv[1:] == ['apply']: apply()
        elif sys.argv[1:] == ['verify']: verify()
        elif len(sys.argv) == 3 and sys.argv[1] == 'rollback': rollback(sys.argv[2])
        else: sys.exit('Usage: reconcile.py apply | verify | rollback BACKUP')
    except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as exc:
        print('UNAVAILABLE: '+str(exc), file=sys.stderr); sys.exit(1)
