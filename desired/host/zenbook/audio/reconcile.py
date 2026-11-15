#!/usr/bin/env python3
"""Materialize OEM speaker DSP assets and CLI; never enables the audio filter."""
import ast
import fcntl
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

HERE=Path(__file__).resolve().parent
BIN=Path.home()/'bin'
NAMES=['graph.json','speaker.irs','LICENSE.converter','tuning.json']
SOURCES=[HERE.parent/'bin/audio',*[HERE/n for n in NAMES]]
TARGETS=[BIN/'audio',*[BIN/'.audio'/n for n in NAMES]]
MODES=[0o755,0o644,0o644,0o644,0o644]
for source in sorted((HERE/'presets').rglob('*.json')):
    SOURCES.append(source);TARGETS.append(Path.home()/'.local/share/easyeffects'/source.relative_to(HERE/'presets'));MODES.append(0o644)
for source in sorted((HERE/'irs').glob('*.irs')):
    SOURCES.append(source);TARGETS.append(Path.home()/'.local/share/easyeffects/irs'/source.name);MODES.append(0o644)
SOURCES.append(HERE/'blueprint-easyeffects.service')
TARGETS.append(Path.home()/'.config/systemd/user/blueprint-easyeffects.service');MODES.append(0o644)
LINKS={TARGETS[0]:SOURCES[0],**{dst:src for src,dst in zip(SOURCES[5:],TARGETS[5:]) if src.suffix!='.irs'}}
STATE=Path(os.environ.get('XDG_STATE_HOME',str(Path.home()/'.local/state')))/'arch-blueprint/audio/deploy'


def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()


def safe(p):
    if (any(x.is_symlink() for x in p.parents) or p.is_symlink() and not
            (p in LINKS and p.resolve() == LINKS[p].resolve())):
        raise RuntimeError(f'symlink ditolak: {p}')
    if p.exists() and not p.is_file():raise RuntimeError(f'bukan file regular: {p}')


def active():
    root=Path(os.environ.get('XDG_RUNTIME_DIR','/nonexistent'))/'arch-blueprint/audio'
    owner=root/'owner.json'
    if not owner.exists():return
    r=json.loads(owner.read_text());p=Path('/proc')/str(int(r['pid']))
    try:
        s=(p/'stat').read_text().rsplit(')',1)[1].split()
        argv=(p/'cmdline').read_bytes().decode().rstrip('\0').split('\0')
        if s[0]!='Z' and s[19]==r['start'] and argv==r['argv']:
            raise RuntimeError('audio masih ON; off dahulu sebelum mengganti file.')
    except FileNotFoundError:pass


def verify():
    for src,dst,mode in zip(SOURCES,TARGETS,MODES):
        safe(src);safe(dst)
        if not dst.is_file() or sha(src)!=sha(dst) or dst.stat().st_mode&0o777!=mode:
            raise RuntimeError(f'canonical/live/mode berbeda: {dst}')
    meta=json.loads((HERE/'tuning.json').read_text())
    for name,digest in meta['files'].items():
        if name not in NAMES or sha(HERE/name)!=digest:raise RuntimeError('canonical tuning hash berbeda.')
    print('AUDIO_FILES=PASS\nAUDIO_PROVIDER=EasyEffects+PipeWire\nAUDIO_LISTENING=REQUIRES_OPERATOR')


def put(src,dst,mode):
    dst.parent.mkdir(parents=True,exist_ok=True)
    if dst.is_symlink() and dst.resolve() == src.resolve():return
    tmp=dst.with_name(dst.name+'.deploy-tmp');safe(tmp)
    shutil.copyfile(src,tmp);tmp.chmod(mode);tmp.replace(dst)


def restore(backup,before):
    for dst,r in zip(TARGETS,before):
        if r['sha256'] is None:dst.unlink(missing_ok=True)
        elif (dst in LINKS and dst.is_symlink() and dst.resolve()==LINKS[dst].resolve()
              and sha(dst)==r['sha256'] and dst.stat().st_mode&0o777==r['mode']):continue
        else:put(backup/r['file'],dst,r['mode'])


def apply():
    active();ast.parse(SOURCES[0].read_text())
    for p in SOURCES+TARGETS:safe(p)
    latest=STATE/'latest.json';known=json.loads(latest.read_text()) if latest.exists() else None
    if known and len(known.get('after',[]))==5 and len(TARGETS)>5:
        # Adopt the reviewed provider extension only when every new file is
        # already exact canonical content; unrelated assets cannot be adopted.
        if all(dst.is_file() and sha(dst)==sha(src) for src,dst in zip(SOURCES[5:],TARGETS[5:])):
            known['after'].extend(sha(p) for p in TARGETS[5:])
    if any(p.exists() for p in TARGETS):
        if known is None:
            # Bootstrap may already supply canonical CLI/preset links. Missing
            # assets are fresh installation work; different existing files stay protected.
            if any(dst.exists() and (sha(dst)!=sha(src) or dst.stat().st_mode&0o777!=mode)
                   for src,dst,mode in zip(SOURCES,TARGETS,MODES)):
                raise RuntimeError('target existing/drift belum direview; tidak menimpanya.')
        elif (len(known.get('after',[]))!=len(TARGETS) or
                any(not p.is_file() or (sha(p)!=h and not
                    (p==TARGETS[0] and p.is_symlink() and p.resolve()==SOURCES[0].resolve()))
                    for p,h in zip(TARGETS,known['after']))):
            raise RuntimeError('target existing/drift belum direview; tidak menimpanya.')
    backup=Path(tempfile.mkdtemp(prefix='backup.',dir=STATE));before=[]
    for i,p in enumerate(TARGETS):
        r=dict(file=str(i),sha256=sha(p) if p.exists() else None,mode=p.stat().st_mode&0o777 if p.exists() else None)
        if p.exists():shutil.copyfile(p,backup/str(i));(backup/str(i)).chmod(0o600)
        before.append(r)
    (backup/'before.json').write_text(json.dumps(before)+'\n')
    try:
        for src,dst,mode in zip(SOURCES,TARGETS,MODES):put(src,dst,mode)
        verify()
    except BaseException:
        restore(backup,before);raise
    receipt=dict(backup=str(backup),after=[sha(p) for p in TARGETS])
    (backup/'after.json').write_text(json.dumps(receipt)+'\n');latest.write_text(json.dumps(receipt)+'\n')
    print(f'AUDIO_APPLY=PASS\nBACKUP={backup}')


def rollback(backup):
    active();backup=Path(backup)
    if backup.parent!=STATE or not backup.name.startswith('backup.') or backup.is_symlink():raise RuntimeError('backup tidak sah.')
    before=json.loads((backup/'before.json').read_text());after=json.loads((backup/'after.json').read_text())
    if len(before)!=len(TARGETS) or len(after['after'])!=len(TARGETS):raise RuntimeError('receipt tidak lengkap.')
    for dst,digest,r in zip(TARGETS,after['after'],before):
        safe(dst)
        if not dst.is_file() or sha(dst)!=digest:raise RuntimeError(f'drift sesudah apply: {dst}')
        if r['sha256'] is not None:
            if r['file'] not in [str(i) for i in range(len(TARGETS))]:raise RuntimeError('backup filename invalid.')
            safe(backup/r['file'])
            if sha(backup/r['file'])!=r['sha256']:raise RuntimeError('backup berubah.')
    restore(backup,before);(STATE/'latest.json').unlink(missing_ok=True)
    print('AUDIO_ROLLBACK=PASS (file saja; tidak mengubah output/gain/mute)')


if __name__=='__main__':
    try:
        args=sys.argv[1:]
        if args==['verify']:verify()
        elif args==['apply'] or (len(args)==2 and args[0]=='rollback'):
            if any(p.is_symlink() for p in [STATE,*STATE.parents]):raise RuntimeError('state directory symlink.')
            STATE.mkdir(parents=True,exist_ok=True,mode=0o700);safe(STATE/'lock')
            with (STATE/'lock').open('w') as lock:
                fcntl.flock(lock,fcntl.LOCK_EX)
                apply() if args==['apply'] else rollback(args[1])
        else:raise RuntimeError('usage: reconcile.py apply | verify | rollback BACKUP')
    except (OSError,ValueError,KeyError,RuntimeError) as e:
        print(f'UNAVAILABLE: {e}',file=sys.stderr);sys.exit(1)
