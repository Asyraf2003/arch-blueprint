#!/usr/bin/env python3
"""Files-only deployment plus explicit native enable/disable/rollback."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

HERE=Path(__file__).resolve().parent
STATE=Path.home()/'.local/state/arch-blueprint/taskfirst/deploy'
UNIT='blueprint-taskfirst.service'
LIB=Path('/usr/local/libexec/arch-blueprint-taskfirst')


def run(*args,check=True):
    return subprocess.run(list(args),capture_output=True,text=True,check=check,timeout=25)


def ctl(*args,check=True):return run('sudo','-n','systemctl',*args,check=check)


def files():
    return [(HERE/name,LIB/name,0o755 if name=='helper' else 0o644) for name in ('helper','feedback.py','native.py')]+[(HERE/UNIT,Path('/etc/systemd/system')/UNIT,0o644)]


def digest(data):return hashlib.sha256(data).hexdigest()


def safe(path):
    if any(p.is_symlink() for p in (path,*path.parents)):raise RuntimeError('symlink refused: '+str(path))
    if path.exists() and not path.is_file():raise RuntimeError('not regular: '+str(path))


def install(data,path,mode):
    safe(path)
    with tempfile.NamedTemporaryFile() as source:
        source.write(data);source.flush()
        run('sudo','-n','install','-D','-o','root','-g','root','-m',oct(mode)[2:],source.name,str(path))


def quiet():
    state=ctl('show','--value','-p','ActiveState',UNIT,check=False).stdout.strip()
    if state in ('active','activating','deactivating'):raise RuntimeError('disable/finish current worker before deployment changes')
    if run('sudo','-n','test','-e','/run/arch-blueprint-taskfirst/owner.json',check=False).returncode==0:
        raise RuntimeError('unfinished runtime journal; inspect recovery before changing files')


def verify():
    for source,target,mode in files():
        safe(target)
        if not target.is_file() or target.read_bytes()!=source.read_bytes():raise RuntimeError('canonical/live mismatch: '+str(target))
        info=target.stat()
        if info.st_uid!=0 or info.st_mode&0o777!=mode:raise RuntimeError('root ownership/mode mismatch: '+str(target))
    print('TASKFIRST_FILES=PASS; activation unchanged')


def restore(receipt):
    expected={str(t) for _,t,_ in files()}
    before=receipt['before']
    if len(before)!=len(expected) or {x['path'] for x in before}!=expected:
        raise RuntimeError('foreign restore targets')
    if {x['file'] for x in before}!={str(i) for i in range(len(before))}:
        raise RuntimeError('foreign backup layout')
    for item in receipt['before']:
        target=Path(item['path']);safe(target)
        if item['mode'] is None:run('sudo','-n','rm','-f','--',str(target))
        else:install((Path(receipt['backup'])/item['file']).read_bytes(),target,item['mode'])
    ctl('daemon-reload')


def apply():
    quiet()
    if any(p.is_symlink() for p in (STATE,*STATE.parents)):raise RuntimeError('state symlink refused')
    STATE.mkdir(parents=True,exist_ok=True,mode=0o700)
    if STATE.stat().st_uid!=os.getuid():raise RuntimeError('foreign state owner')
    STATE.chmod(0o700)
    latest=STATE/'latest.json';safe(latest)
    known=json.loads(latest.read_text()) if latest.exists() else None
    for _,target,_ in files():
        safe(target)
        if target.exists() and (not known or known['after'].get(str(target))!=digest(target.read_bytes())):
            raise RuntimeError('unknown existing file or operator drift: '+str(target))
    backup=Path(tempfile.mkdtemp(prefix='backup.',dir=STATE));before=[]
    for i,(_,target,_) in enumerate(files()):
        mode=target.stat().st_mode&0o777 if target.exists() else None
        before.append({'path':str(target),'mode':mode,'file':str(i)})
        if mode is not None:(backup/str(i)).write_bytes(target.read_bytes())
    receipt={'backup':str(backup),'before':before,'after':{str(t):digest(s.read_bytes()) for s,t,_ in files()}}
    (backup/'receipt.json').write_text(json.dumps(receipt)+'\n')
    try:
        for source,target,mode in files():install(source.read_bytes(),target,mode)
        ctl('daemon-reload');verify()
    except BaseException:
        restore(receipt);raise
    latest.write_text(json.dumps(receipt)+'\n');print('BACKUP='+str(backup))


def disable():
    ctl('disable','--now',UNIT)
    quiet();print('TASKFIRST_DISABLED=PASS; owned queues removed')


def enable():
    verify();ctl('enable','--now',UNIT)
    if ctl('is-active',UNIT,check=False).returncode:raise RuntimeError('native service failed; inspect journal before proceeding')
    print('TASKFIRST_ENABLED=PASS; automatic native observer')

def pc_off():
    policy=Path(os.environ.get('XDG_CONFIG_HOME',str(Path.home()/'.config')))/'arch-blueprint/pc-mode'
    safe(policy)
    value=policy.read_text().strip() if policy.exists() else 'ai'
    if value not in ('ai','off','default'):raise RuntimeError('unknown PC policy; not changing TaskFirst activation')
    return value in ('off','default')


def reconstruct():
    # Exact canonical files on an active worker need no deployment/restart.
    # Changed files still pass through apply's quiet/drift/rollback boundary.
    off=pc_off()
    try:verify()
    except RuntimeError:apply()
    if off:ctl('disable','--now',UNIT)
    else:enable()
    verify_auto()


def verify_auto():
    verify()
    if pc_off():
        if ctl('is-enabled',UNIT,check=False).returncode==0 or ctl('show','--value','-p','ActiveState',UNIT).stdout.strip()!='inactive':
            raise RuntimeError('pc ai off requires TaskFirst disabled and inactive')
        print('TASKFIRST_AUTO=OFF (pc ai off)');return
    if ctl('is-enabled',UNIT,check=False).returncode or ctl('is-active',UNIT,check=False).returncode:
        raise RuntimeError('automatic TaskFirst is not enabled and active')
    print('TASKFIRST_AUTO=PASS')


def rollback(directory):
    receipt=json.loads((Path(directory)/'receipt.json').read_text())
    if set(receipt['after'])!={str(t) for _,t,_ in files()}:raise RuntimeError('foreign receipt')
    if {x['path'] for x in receipt['before']}!=set(receipt['after']):raise RuntimeError('foreign restore targets')
    for target,hash_value in receipt['after'].items():
        p=Path(target);safe(p)
        if digest(p.read_bytes())!=hash_value:raise RuntimeError('drift refuses rollback: '+target)
    disable();restore(receipt);print('TASKFIRST_ROLLBACK=PASS')


if __name__=='__main__':
    try:
        args=sys.argv[1:]
        if args==['apply']:apply()
        elif args==['verify']:verify()
        elif args==['enable']:enable()
        elif args==['disable']:disable()
        elif args==['reconstruct']:reconstruct()
        elif args==['verify-auto']:verify_auto()
        elif len(args)==2 and args[0]=='rollback':rollback(args[1])
        else:raise RuntimeError('apply | verify | reconstruct | verify-auto | enable | disable | rollback BACKUP')
    except (OSError,ValueError,KeyError,RuntimeError,subprocess.SubprocessError) as error:
        print('UNAVAILABLE: '+str(error),file=sys.stderr);sys.exit(1)
