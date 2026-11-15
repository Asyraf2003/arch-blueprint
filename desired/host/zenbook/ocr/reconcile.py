#!/usr/bin/env python3
"""Pinned local OCR assets only; native packages/CLI have their existing owners."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
TARGET = Path.home()/'bin/.ocr'
STATE = Path(os.environ.get('XDG_STATE_HOME', str(Path.home()/'.local/state')))/'arch-blueprint/ocr/deploy'
NAMES = ('text_detection_en_ppocrv3_2023may.onnx','model.json','LICENSE.model','latin_PP-OCRv5_rec_mobile.onnx','latin-characters.json','LICENSE.rec','LICENSE.exporter')


def sha(path): return hashlib.sha256(path.read_bytes()).hexdigest()


def safe(path):
    if any(p.is_symlink() for p in (path, *path.parents)):
        raise RuntimeError('symlink ditolak: '+str(path))
    if path.exists() and (not path.is_file() or path.stat().st_uid != os.getuid()):
        raise RuntimeError('file/pemilik tidak cocok: '+str(path))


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
        if sha(TARGET/name) != sha(HERE/name): raise RuntimeError('asset/metadata/lisensi tidak cocok.')
    rec=metadata()['recognizer']
    if sha(TARGET/rec['model'])!=rec['sha256'] or sha(TARGET/rec['characters'])!=rec['character_sha256']:raise RuntimeError('pembaca/karakter tidak cocok.')
    subprocess.run([sys.executable,'-B','-c','import cv2 as cv,sys; cv.dnn_TextDetectionModel_DB(cv.dnn.readNet(sys.argv[1])); cv.dnn.readNet(sys.argv[2])',str(TARGET/NAMES[0]),str(TARGET/metadata()['recognizer']['model'])],check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=8)
    print('OCR_ASSETS=PASS\nOCR_ACTIVATION=UNCHANGED')


def install(source, target):
    fd, temporary = tempfile.mkstemp(prefix='.'+target.name+'.', dir=target.parent)
    try:
        os.fchmod(fd, 0o600)
        with os.fdopen(fd, 'wb') as output, source.open('rb') as input:
            shutil.copyfileobj(input, output)
        Path(temporary).replace(target)
    finally: Path(temporary).unlink(missing_ok=True)


def apply():
    for path in (TARGET, STATE):
        if any(p.is_symlink() for p in (path, *path.parents)): raise RuntimeError('direktori symlink ditolak.')
        path.mkdir(parents=True, exist_ok=True, mode=0o700)
    latest = STATE/'latest.json'; safe(latest)
    known = json.loads(latest.read_text()) if latest.exists() else None
    for name in NAMES:
        path = TARGET/name; safe(path)
        expected = known['after'].get(name) if known else sha(HERE/name)
        if path.exists() and sha(path) != expected:
            raise RuntimeError('asset existing/drift belum direview: '+name)
    data = metadata()
    model=HERE/NAMES[0];safe(model)
    if sha(model)!=data['sha256'] or model.stat().st_size!=data['size']:
        raise RuntimeError('model canonical bukan asset pinned.')
    backup = Path(tempfile.mkdtemp(prefix='backup.', dir=STATE)); backup.chmod(0o700)
    before = {}
    for name in NAMES:
        path = TARGET/name
        before[name] = sha(path) if path.exists() else None
        if path.exists(): install(path, backup/name)
    previous=sha(latest) if latest.exists() else None
    if previous:install(latest,backup/'previous.json')
    after={name:sha(HERE/name) for name in NAMES}
    touched=[]
    try:
        for name in NAMES:
            install(HERE/name,TARGET/name);touched.append(name)
        verify()
    except BaseException:
        for name in reversed(touched):
            if sha(TARGET/name)!=after[name]:raise RuntimeError('RECOVERY_FAILED: asset berubah; tidak menimpa drift.')
            if before[name] is None:(TARGET/name).unlink()
            else:install(backup/name,TARGET/name)
        raise
    receipt = dict(backup=str(backup),before=before,after=after,previous=previous)
    (backup/'receipt.json').write_text(json.dumps(receipt));(backup/'receipt.json').chmod(0o600)
    install(backup/'receipt.json', latest)
    print('OCR_ASSETS_APPLY=PASS\nBACKUP='+str(backup))


def rollback(path):
    backup = Path(path)
    if backup.parent != STATE or not backup.name.startswith('backup.') or backup.is_symlink():
        raise RuntimeError('backup bukan deployment OCR.')
    saved_receipt=backup/'receipt.json';safe(saved_receipt)
    receipt=json.loads(saved_receipt.read_text())
    latest=STATE/'latest.json';safe(latest)
    if not latest.is_file() or sha(latest)!=sha(saved_receipt):raise RuntimeError('bukan deployment aktif.')
    previous=backup/'previous.json';safe(previous)
    if receipt.get('previous') is not None and sha(previous)!=receipt['previous']:raise RuntimeError('receipt sebelumnya berubah.')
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
    if receipt.get('previous') is None:latest.unlink()
    else:install(previous,latest)
    print('OCR_ASSETS_ROLLBACK=PASS (file saja; paket native tetap)')


if __name__ == '__main__':
    try:
        if os.getuid() == 0: raise RuntimeError('jalankan sebagai operator, bukan root.')
        if sys.argv[1:] == ['apply']: apply()
        elif sys.argv[1:] == ['verify']: verify()
        elif len(sys.argv) == 3 and sys.argv[1] == 'rollback': rollback(sys.argv[2])
        else: sys.exit('Usage: reconcile.py apply | verify | rollback BACKUP')
    except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as exc:
        print('UNAVAILABLE: '+str(exc), file=sys.stderr); sys.exit(1)
