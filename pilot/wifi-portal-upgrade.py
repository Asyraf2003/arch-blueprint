#!/usr/bin/env python3
"""Guarded upgrade of the existing eight-file Wi-Fi portal deployment.

Never restarts NetworkManager, changes Wi-Fi profiles or intentionally
disconnects the active Wi-Fi. Preserves independent rollback to the previous
live bundle and previous Openbox/CLI bytes.
"""
import ast
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile

ROOT=Path(__file__).resolve().parents[1]
BUNDLE=ROOT/'desired/host/zenbook/wifi-smart'
SRC_WIFI=ROOT/'desired/host/zenbook/bin/wifi'
SRC_OPENBOX=ROOT/'desired/host/zenbook/openbox/autostart'
LIVE_WIFI=Path.home()/'bin/wifi'
LIVE_OPENBOX=Path.home()/'.config/openbox/autostart'
STATE_HOME=Path(os.environ.get('XDG_STATE_HOME',str(Path.home()/'.local/state')))
LATEST=STATE_HOME/'arch-blueprint/wifi-smart/deploy/latest.json'
ROLL=STATE_HOME/'arch-blueprint/wifi-portal-upgrade'
GATE='blueprint-wifi-smart-gate.service'
ANCHOR='dbus-update-activation-environment --systemd --all\n'
MARKER='# BEGIN arch-blueprint Zenbook NumberPad lifecycle\n'


def run(*args):
    subprocess.run(args,check=True)


def read(path):
    if path.is_symlink() or not path.is_file():
        raise RuntimeError('missing or unsafe file: '+str(path))
    return path.read_bytes()


def checksum(value):
    return hashlib.sha256(value).hexdigest()


def old_wifi_source():
    new=SRC_WIFI.read_text()
    if new.count('link|open|skip)')!=1:
        raise RuntimeError('unexpected portal command definition')
    # The provider-independent help banner adds one copy to the original
    # portal-branch error and fallback usage. Keep body drift checks strict.
    banner, separator, _ = new.partition('\nBLUEPRINT_HELP\n')
    banner_copies = banner.count('wifi portal [open|skip]') if separator else 0
    if banner_copies not in (0, 1) or new.count('wifi portal [open|skip]')!=2+banner_copies:
        raise RuntimeError('unexpected portal help definition')
    return (new.replace('link|open|skip)','link|open)',1)
               .replace('wifi portal [open|skip]','wifi portal [open]'))


def openbox_addition():
    src=SRC_OPENBOX.read_text()
    if not src.startswith(ANCHOR) or src.count(MARKER)!=1:
        raise RuntimeError('unexpected canonical Openbox startup')
    addition=src[len(ANCHOR):src.index(MARKER)]
    if 'blueprint-wifi-portal.service' not in addition:
        raise RuntimeError('canonical startup portal hook missing')
    return addition


def desired_openbox(old):
    addition=openbox_addition()
    if old.count(ANCHOR)!=1:
        raise RuntimeError('Openbox session environment anchor missing/ambiguous')
    before,after=old.split(ANCHOR,1)
    if 'blueprint-wifi-portal.service' in old:
        if after.count(addition)!=1 or old.count('blueprint-wifi-portal.service')!=addition.count('blueprint-wifi-portal.service'):
            raise RuntimeError('Openbox already contains unknown portal hook')
        return old
    return before+ANCHOR+addition+after


def owned_paths():
    binhome=Path.home()/'bin/.wifi-smart'
    unithome=Path.home()/'.config/systemd/user'
    names=('blueprint-wifi-smart.service','blueprint-wifi-smart.timer',
           'blueprint-wifi-smart-gate.service','blueprint-wifi-portal.service')
    return {str(binhome/name) for name in ('helper','portal','policy.json')} | {
        str(unithome/name) for name in names} | {
        '/etc/NetworkManager/dispatcher.d/80-blueprint-wifi-smart'}


def receipt_check():
    old=read(LATEST)
    data=json.loads(old)
    after=data['after']
    if set(after)!=owned_paths():
        raise RuntimeError('installed file ownership does not match expected eight assets')
    for filename,expected in after.items():
        if checksum(read(Path(filename)))!=expected:
            raise RuntimeError('existing deployment drift: '+filename)
    return old


def active_units_idle():
    for unit in ('blueprint-wifi-smart.service',
                 'blueprint-wifi-portal.service'):
        result=subprocess.run(
            ['systemctl','--user','show',unit,'-p','ActiveState','--value'],
            check=True,capture_output=True,text=True).stdout.strip()
        if result not in ('inactive','failed'):
            raise RuntimeError('worker is running: '+unit+' '+result)


def preflight():
    snapshot_wifi=read(LIVE_WIFI)
    if snapshot_wifi.decode()!=old_wifi_source() and snapshot_wifi!=read(SRC_WIFI):
        raise RuntimeError('WiFi CLI differs from known previous deployment')
    previous_receipt=receipt_check()
    if subprocess.run(['systemctl','--user','is-enabled',GATE],
                      check=False,capture_output=True).returncode:
        raise RuntimeError('WiFi Smart gate unexpectedly disabled')
    if (Path.home()/'bin/.wifi-smart/disabled').exists():
        raise RuntimeError('WiFi Smart is inhibited; preserve the existing manual/recovery hold')
    active_units_idle()
    snapshot_openbox=read(LIVE_OPENBOX)
    planned_openbox=desired_openbox(snapshot_openbox.decode()).encode()
    run('bash','-n',str(SRC_WIFI))
    for name in ('helper','portal','reconcile.py'):
        ast.parse((BUNDLE/name).read_text())
    return snapshot_wifi,previous_receipt,snapshot_openbox,planned_openbox


def write(path,content,mode):
    if path.is_symlink() or not path.parent.is_dir():
        raise RuntimeError('unsafe update target: '+str(path))
    with tempfile.NamedTemporaryFile(dir=path.parent,prefix='.wifi-upgrade-',
                                     delete=False) as file:
        temp=Path(file.name)
        try:
            file.write(content);file.flush()
            os.fchmod(file.fileno(),mode)
        except BaseException:
            temp.unlink(missing_ok=True)
            raise
    try:temp.replace(path)
    except BaseException:
        temp.unlink(missing_ok=True)
        raise


def rollback(snapshot):
    metadata=json.loads(read(snapshot/'manifest.json'))
    flag=Path.home()/'bin/.wifi-smart/disabled'
    if flag.is_symlink() or (flag.exists() and not flag.is_file()):raise RuntimeError('unsafe rollback inhibition flag')
    previous_wifi=read(snapshot/'wifi.before')
    previous_openbox=read(snapshot/'openbox.before')
    if read(LIVE_WIFI) not in (previous_wifi,read(SRC_WIFI)):
        raise RuntimeError('WiFi CLI changed after upgrade; refusing overwrite')
    if read(LIVE_OPENBOX) not in (previous_openbox,metadata['openbox_new'].encode()):
        raise RuntimeError('Openbox changed after upgrade; refusing overwrite')
    current=json.loads(read(LATEST))
    target_backup=metadata['reconcile_backup']
    if target_backup is not None and current['backup']==target_backup:
        run(sys.executable,str(BUNDLE/'reconcile.py'),'rollback',target_backup)
    elif read(LATEST)!=read(snapshot/'receipt.before'):
        raise RuntimeError('deployment receipt no longer matches this upgrade')
    write(LATEST,read(snapshot/'receipt.before'),0o600)
    write(LIVE_WIFI,previous_wifi,metadata['wifi_mode'])
    write(LIVE_OPENBOX,previous_openbox,metadata['openbox_mode'])
    flag.unlink(missing_ok=True)
    run('systemctl','--user','enable',GATE)
    run('systemctl','--user','start',GATE)
    print('WIFI_PORTAL_UPGRADE_ROLLBACK=PASS')


def apply(hold=False):
    old_wifi,old_receipt,old_openbox,next_openbox=preflight()
    if ROLL.is_symlink():raise RuntimeError('rollout snapshot directory symlink')
    ROLL.mkdir(parents=True,exist_ok=True,mode=0o700)
    if ROLL.stat().st_uid!=os.getuid() or ROLL.stat().st_mode&0o077:
        raise RuntimeError('snapshot directory not private')
    snapshot=Path(tempfile.mkdtemp(prefix='backup-',dir=ROLL))
    (snapshot/'wifi.before').write_bytes(old_wifi)
    (snapshot/'openbox.before').write_bytes(old_openbox)
    (snapshot/'receipt.before').write_bytes(old_receipt)
    metadata=dict(wifi_mode=stat.S_IMODE(LIVE_WIFI.stat().st_mode),
                  openbox_mode=stat.S_IMODE(LIVE_OPENBOX.stat().st_mode),
                  openbox_new=next_openbox.decode(),reconcile_backup=None)
    manifest=snapshot/'manifest.json'
    manifest.write_text(json.dumps(metadata)+'\n')
    print('UPGRADE_SNAPSHOT='+str(snapshot),flush=True)
    try:
        run(sys.executable,str(BUNDLE/'reconcile.py'),'disable')
        run(sys.executable,str(BUNDLE/'reconcile.py'),'apply')
        current=json.loads(read(LATEST))
        if set(current['after'])!=owned_paths():
            raise RuntimeError('unexpected upgraded deployment assets')
        metadata['reconcile_backup']=current['backup']
        manifest.write_text(json.dumps(metadata)+'\n')
        if old_wifi!=read(SRC_WIFI):write(LIVE_WIFI,read(SRC_WIFI),metadata['wifi_mode'])
        if old_openbox!=next_openbox:write(LIVE_OPENBOX,next_openbox,metadata['openbox_mode'])
        if not hold:run(sys.executable,str(BUNDLE/'reconcile.py'),'enable')
        run(sys.executable,str(BUNDLE/'reconcile.py'),'verify')
        run('bash','-n',str(LIVE_WIFI))
        run('bash','-n',str(LIVE_OPENBOX))
    except BaseException:
        print('UPGRADE_FAILED=attempting safe rollback',file=sys.stderr)
        try:rollback(snapshot)
        except BaseException as exc:
            print('ROLLBACK_FAILED='+str(exc),file=sys.stderr)
            print('SNAPSHOT='+str(snapshot),file=sys.stderr)
        raise
    print('WIFI_PORTAL_UPGRADE=PASS')
    if hold:print('WIFI_SMART=HELD; no automatic handover during native trial')
    print('ROLLBACK=python3 '+str(Path(__file__).resolve())+' rollback '+str(snapshot))
    return snapshot


if __name__=='__main__':
    try:
        args=sys.argv[1:]
        if args==['preflight']:
            preflight();print('WIFI_PORTAL_UPGRADE_PREFLIGHT=PASS')
        elif args==['apply']:apply()
        elif args==['apply-hold']:apply(hold=True)
        elif len(args)==2 and args[0]=='rollback':
            rollback(Path(args[1]).resolve())
        else:raise RuntimeError('usage: preflight | apply | apply-hold | rollback SNAPSHOT')
    except (OSError,ValueError,KeyError,UnicodeError,RuntimeError,
            subprocess.SubprocessError) as exc:
        print('WIFI_PORTAL_UPGRADE_ERROR='+str(exc),file=sys.stderr)
        sys.exit(1)
