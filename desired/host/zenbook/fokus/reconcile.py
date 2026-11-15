#!/usr/bin/env python3
"""Build/materialize fokus without activating a compositor or overlay."""
import ast
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
CLI = HERE.parent / 'bin/fokus'
BIN = Path.home() / 'bin'
TARGETS = [BIN/'fokus', BIN/'.fokus/overlay', BIN/'.fokus/build.json']
STATE = Path(os.environ.get('XDG_STATE_HOME', str(Path.home()/'.local/state'))) / 'arch-blueprint/fokus/deploy'
MODES = [0o755, 0o755, 0o644]


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def safe(path):
    if (any(p.is_symlink() for p in path.parents) or
            path.is_symlink() and not (path == TARGETS[0] and path.resolve() == CLI.resolve())):
        raise RuntimeError(f'symlink ditolak: {path}')
    if path.exists() and not path.is_file():
        raise RuntimeError(f'target bukan file: {path}')


def active():
    runtime = os.environ.get('XDG_RUNTIME_DIR')
    if not runtime:
        return
    for receipt in (Path(runtime)/'arch-blueprint').glob('fokus-*/owner.json'):
        r = json.loads(receipt.read_text())
        proc = Path('/proc') / str(int(r['pid']))
        try:
            stat = (proc/'stat').read_text().rsplit(')',1)[1].split()
            argv = (proc/'cmdline').read_bytes().decode().rstrip('\0').split('\0')
            if stat[0] != 'Z' and stat[19] == r['start'] and argv == r['argv']:
                raise RuntimeError('fokus masih aktif; off dahulu sebelum apply/rollback.')
        except FileNotFoundError:
            pass


def verify():
    for p, mode in zip(TARGETS, MODES):
        safe(p)
        if not p.is_file() or p.stat().st_mode & 0o777 != mode:
            raise RuntimeError(f'file/mode tidak sesuai: {p}')
    m = json.loads(TARGETS[2].read_text())
    if sha(CLI) != sha(TARGETS[0]) or m['source_sha256'] != sha(HERE/'overlay.c') or m['helper_sha256'] != sha(TARGETS[1]):
        raise RuntimeError('canonical/live/helper receipt berbeda.')
    if not shutil.which('picom'):
        raise RuntimeError('provider picom belum terpasang.')
    print('FOKUS_FILES=PASS\nFOKUS_VISUAL=REQUIRES_OPERATOR\nFOKUS_ACTIVATION=UNCHANGED')


def materialize(source, target, mode):
    target.parent.mkdir(parents=True, exist_ok=True)
    if target.is_symlink() and target.resolve() == source.resolve():
        return
    temp = target.with_name(target.name+'.deploy-tmp')
    safe(temp)
    shutil.copyfile(source, temp)
    temp.chmod(mode)
    temp.replace(target)


def restore(backup, records):
    for target, r in zip(TARGETS, records):
        if r['sha256'] is None:
            target.unlink(missing_ok=True)
        elif (target == TARGETS[0] and target.is_symlink() and target.resolve() == CLI.resolve()
              and sha(target) == r['sha256'] and target.stat().st_mode & 0o777 == r['mode']):
            continue
        else:
            materialize(backup/r['file'], target, r['mode'])


def apply():
    active()
    if not shutil.which('picom'):
        raise RuntimeError('install provider picom dari manifest sebelum apply.')
    ast.parse(CLI.read_text())
    for p in TARGETS:
        safe(p)
    latest = STATE/'latest.json'
    known = json.loads(latest.read_text()) if latest.exists() else None
    if any(p.exists() for p in TARGETS):
        if known is None:
            # The CLI has an independent canonical identity before this owner
            # builds its helper. Unreceipted generated assets remain unknown.
            if any(p.exists() and (p != TARGETS[0] or sha(p) != sha(CLI)
                                   or p.stat().st_mode & 0o777 != MODES[0]) for p in TARGETS):
                raise RuntimeError('target existing/drift belum direview; tidak menimpanya.')
        elif (len(known.get('after',[])) != len(TARGETS) or
                any(not p.exists() or (sha(p) != h and not
                    (p == TARGETS[0] and p.is_symlink() and p.resolve() == CLI.resolve()))
                    for p,h in zip(TARGETS, known['after']))):
            raise RuntimeError('target existing/drift belum direview; tidak menimpanya.')
    with tempfile.TemporaryDirectory(prefix='fokus-build-') as tempdir:
        temp = Path(tempdir)
        helper = temp/'overlay'
        subprocess.run(['cc','-O2','-std=c11','-Wall','-Wextra','-Werror',str(HERE/'overlay.c'),
                        '-lX11','-lXext','-lXrandr','-o',str(helper)],check=True)
        metadata = temp/'build.json'
        metadata.write_text(json.dumps(dict(source_sha256=sha(HERE/'overlay.c'), helper_sha256=sha(helper)))+'\n')
        backup = Path(tempfile.mkdtemp(prefix='backup.',dir=STATE))
        before=[]
        for i,p in enumerate(TARGETS):
            r=dict(file=str(i),sha256=sha(p) if p.exists() else None,mode=p.stat().st_mode & 0o777 if p.exists() else None)
            if p.exists():
                shutil.copyfile(p,backup/str(i)); (backup/str(i)).chmod(0o600)
            before.append(r)
        (backup/'before.json').write_text(json.dumps(before)+'\n')
        try:
            for src,dst,mode in zip([CLI,helper,metadata],TARGETS,MODES):
                materialize(src,dst,mode)
            verify()
        except BaseException:
            restore(backup,before)
            raise
        receipt=dict(backup=str(backup),after=[sha(p) for p in TARGETS])
        (backup/'after.json').write_text(json.dumps(receipt)+'\n')
        latest.write_text(json.dumps(receipt)+'\n')
        print(f'FOKUS_APPLY=PASS\nBACKUP={backup}')


def rollback(backup):
    active()
    backup=Path(backup)
    if backup.parent != STATE or not backup.name.startswith('backup.') or backup.is_symlink():
        raise RuntimeError('path backup tidak sah.')
    before=json.loads((backup/'before.json').read_text())
    after=json.loads((backup/'after.json').read_text())
    if len(before)!=len(TARGETS) or len(after['after'])!=len(TARGETS):
        raise RuntimeError('receipt tidak lengkap.')
    for p,h,r in zip(TARGETS,after['after'],before):
        safe(p)
        if not p.is_file() or sha(p)!=h:
            raise RuntimeError(f'drift sesudah apply: {p}')
        if r['sha256'] is not None:
            saved=backup/r['file']; safe(saved)
            if sha(saved)!=r['sha256']:
                raise RuntimeError('backup berubah.')
    restore(backup,before)
    (STATE/'latest.json').unlink(missing_ok=True)
    print('FOKUS_ROLLBACK=PASS (file saja; provider package tidak dihapus)')


if __name__=='__main__':
    try:
        args=sys.argv[1:]
        if args==['verify']:
            verify()
        elif args==['apply'] or (len(args)==2 and args[0]=='rollback'):
            if any(p.is_symlink() for p in [STATE,*STATE.parents]):
                raise RuntimeError('state directory berupa symlink.')
            STATE.mkdir(parents=True,exist_ok=True,mode=0o700)
            safe(STATE/'lock')
            with (STATE/'lock').open('w') as lock:
                fcntl.flock(lock,fcntl.LOCK_EX)
                apply() if args==['apply'] else rollback(args[1])
        else:
            raise RuntimeError('usage: reconcile.py apply | verify | rollback BACKUP')
    except (OSError, ValueError, KeyError, RuntimeError, subprocess.SubprocessError) as e:
        print(f'UNAVAILABLE: {e}',file=sys.stderr)
        sys.exit(1)
