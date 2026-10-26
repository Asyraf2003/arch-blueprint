#!/usr/bin/env python3
"""Explicit files/enable/disable/rollback for the bounded Wi-Fi specialization."""
import ast
import hashlib
import json
import os
from pathlib import Path
import pwd
import subprocess
import sys
import tempfile

HERE=Path(__file__).resolve().parent
USER=pwd.getpwuid(os.getuid()).pw_name
UID=os.getuid()
UNIT=Path.home()/'.config/systemd/user'
BIN=Path.home()/'bin/.wifi-smart'
DISPATCH=Path('/etc/NetworkManager/dispatcher.d/80-blueprint-wifi-smart')
STATE=Path(os.environ.get('XDG_STATE_HOME',str(Path.home()/'.local/state')))/'arch-blueprint/wifi-smart/deploy'


def sha(data):return hashlib.sha256(data).hexdigest()


def safe(path):
    if any(p.is_symlink() for p in [path,*path.parents]):raise RuntimeError('symlink refused: '+str(path))
    if path.exists() and not path.is_file():raise RuntimeError('not a regular file: '+str(path))


def payloads():
    mapping=[('helper',BIN/'helper',0o755),('portal',BIN/'portal',0o755),('policy.json',BIN/'policy.json',0o644)]
    mapping += [(name,UNIT/name,0o644) for name in ('blueprint-wifi-smart.service','blueprint-wifi-smart.timer','blueprint-wifi-smart-gate.service','blueprint-wifi-portal.service')]
    result=[(target,(HERE/source).read_bytes(),mode) for source,target,mode in mapping]
    dispatcher=(HERE/'dispatcher.in').read_text().replace('@UID@',str(UID)).replace('@USER@',USER).encode()
    result.append((DISPATCH,dispatcher,0o755));return result


def unit(*args,check=True):
    return subprocess.run(['systemctl','--user',*args],capture_output=True,text=True,check=check,timeout=15)


def quiet():
    for name in ('blueprint-wifi-smart.service', 'blueprint-wifi-portal.service'):
        status=unit('show','-p','ActiveState','--value',name,check=False).stdout.strip()
        if status in ('activating','active','deactivating'):
            raise RuntimeError('worker running: '+name)


def write(path,data,mode):
    safe(path)
    if path==DISPATCH:
        if path.is_file() and path.read_bytes()==data and path.stat().st_uid==0 and path.stat().st_mode&0o777==mode:
            return
        with tempfile.NamedTemporaryFile() as temp:
            temp.write(data);temp.flush()
            subprocess.run(['sudo','-n','install','-o','root','-g','root','-m',oct(mode)[2:],temp.name,str(path)],check=True)
    else:
        path.parent.mkdir(parents=True,exist_ok=True)
        temp=path.with_name(path.name+'.deploy-tmp');safe(temp)
        temp.write_bytes(data);temp.chmod(mode);temp.replace(path)


def verify():
    for path,data,mode in payloads():
        safe(path)
        if not path.is_file() or path.read_bytes()!=data or path.stat().st_mode&0o777!=mode:
            raise RuntimeError('canonical/live mismatch: '+str(path))
        if path==DISPATCH and path.stat().st_uid!=0:raise RuntimeError('dispatcher must be root owned')
    print('WIFI_SMART_FILES=PASS; activation unchanged')


def enabled():return unit('is-enabled','blueprint-wifi-smart-gate.service',check=False).returncode==0


def apply():
    quiet()
    if enabled():raise RuntimeError('disable specialization before replacing its files')
    private=STATE.parent
    if any(p.is_symlink() for p in [private,*private.parents]):raise RuntimeError('state directory symlink')
    private.mkdir(parents=True,exist_ok=True,mode=0o700)
    if private.stat().st_uid!=os.getuid():raise RuntimeError('foreign state owner')
    private.chmod(0o700)
    STATE.mkdir(parents=True,exist_ok=True,mode=0o700)
    latest=STATE/'latest.json';known=json.loads(latest.read_text()) if latest.exists() else None
    files=payloads()
    for path,data,mode in files:
        safe(path)
        if path.exists() and (not known or known['after'].get(str(path))!=sha(path.read_bytes())):
            raise RuntimeError('existing file/drift not owned: '+str(path))
    for name in ('helper','portal'):ast.parse((HERE/name).read_text())
    json.loads((HERE/'policy.json').read_text())
    backup=Path(tempfile.mkdtemp(prefix='backup.',dir=STATE));before=[]
    for index,(path,data,mode) in enumerate(files):
        record=dict(path=str(path),file=str(index),mode=path.stat().st_mode&0o777 if path.exists() else None)
        if path.exists():(backup/str(index)).write_bytes(path.read_bytes())
        before.append(record)
    receipt=dict(before=before,enabled=enabled(),after={str(p):sha(data) for p,data,_ in files},backup=str(backup))
    (backup/'receipt.json').write_text(json.dumps(receipt)+'\n')
    try:
        BIN.mkdir(parents=True,exist_ok=True);safe(BIN/'disabled');(BIN/'disabled').touch(mode=0o600)
        for path,data,mode in files:write(path,data,mode)
        unit('daemon-reload');verify()
    except BaseException:
        restore(receipt);raise
    latest.write_text(json.dumps(receipt)+'\n');print('BACKUP='+str(backup))


def restore(receipt):
    backup=Path(receipt['backup'])
    for record in receipt['before']:
        path=Path(record['path']);safe(path)
        if record['mode'] is None:
            if path==DISPATCH:subprocess.run(['sudo','-n','rm','-f','--',str(path)],check=True)
            else:path.unlink(missing_ok=True)
        else:write(path,(backup/record['file']).read_bytes(),record['mode'])
    unit('daemon-reload')


def disable():
    # Persist the gate before stopping; dispatcher cannot restart the timer.
    flag=BIN/'disabled';safe(flag);flag.touch(mode=0o600)
    unit('stop','blueprint-wifi-smart.timer');quiet()
    unit('disable','blueprint-wifi-smart-gate.service')
    print('WIFI_SMART_DISABLED=PASS; current Wi-Fi/hotspot unchanged')


def enable():
    verify();safe(BIN/'disabled');(BIN/'disabled').unlink(missing_ok=True)
    unit('enable','blueprint-wifi-smart-gate.service');unit('start','blueprint-wifi-smart-gate.service')
    print('WIFI_SMART_ENABLED=PASS; no immediate forced handover')


def reconstruct():
    # First reconstruction applies approved default automatic intent. Later
    # maintenance must preserve an explicit disable and an ongoing handover.
    files=payloads()
    for path,_,_ in files:safe(path)
    if any(path.exists() for path,_,_ in files) or (STATE/'latest.json').exists():
        verify()
        print('WIFI_SMART_RECONSTRUCT=PASS; existing activation preserved')
        return
    apply();enable()
    print('WIFI_SMART_RECONSTRUCT=PASS; fresh automatic default enabled')


def rollback(path):
    quiet();receipt=json.loads((Path(path)/'receipt.json').read_text())
    expected={str(p) for p,_,_ in payloads()}
    if set(receipt['after'])!=expected:raise RuntimeError('foreign deployment receipt')
    for file,digest in receipt['after'].items():
        safe(Path(file))
        if sha(Path(file).read_bytes())!=digest:raise RuntimeError('deployment drift; refusing rollback')
    disable();restore(receipt)
    if receipt['enabled']:unit('enable','blueprint-wifi-smart-gate.service')
    print('WIFI_SMART_ROLLBACK=PASS; no Wi-Fi profile or password removed')


if __name__=='__main__':
    try:
        args=sys.argv[1:]
        if args==['apply']:apply()
        elif args==['reconstruct']:reconstruct()
        elif args==['verify']:verify()
        elif args==['enable']:enable()
        elif args==['disable']:disable()
        elif len(args)==2 and args[0]=='rollback':rollback(args[1])
        else:raise RuntimeError('apply | reconstruct | verify | enable | disable | rollback BACKUP')
    except (OSError,ValueError,KeyError,RuntimeError,subprocess.SubprocessError) as error:
        print('UNAVAILABLE: '+str(error),file=sys.stderr);sys.exit(1)
