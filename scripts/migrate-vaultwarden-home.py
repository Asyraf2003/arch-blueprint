#!/usr/bin/env python3
"""Move existing Vaultwarden data with stopped writers, health verification and rollback."""
import argparse
from pathlib import Path
import os
import shutil
import subprocess
import tempfile
import time

HOME=Path.home()
REPO=Path(__file__).resolve().parents[1]
OLD=HOME/'vaultwarden-data'
NEW=HOME/'projects/infrastructure/vaultwarden/data'
CONFIG=HOME/'.config/arch-blueprint/vaultwarden'
UNITS=('vaultwarden-backup.path','vaultwarden-backup.service','vaultwarden-backup-check.timer')
CONTAINER='arch-vaultwarden-vaultwarden-1'

def run(*args,check=True):
    return subprocess.run(list(map(str,args)),check=check,capture_output=True,text=True,timeout=120)

def alive():
    return run('curl','--fail','--silent','--max-time','8','http://127.0.0.1:8222/alive',check=False).returncode==0

def envpath(path,key,value):
    lines=path.read_text().splitlines()
    matches=[i for i,line in enumerate(lines) if line.startswith(key+'=')]
    if len(matches)!=1: raise RuntimeError('Expected one '+key+' in '+str(path))
    lines[matches[0]]=key+'='+str(value)
    fd,name=tempfile.mkstemp(prefix='.migration-',dir=path.parent)
    try:
        os.fchmod(fd,0o600)
        with os.fdopen(fd,'w') as stream:stream.write('\n'.join(lines)+'\n')
        os.replace(name,path)
    finally:Path(name).unlink(missing_ok=True)

def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.parse_args()
    if os.geteuid()==0 or HOME!=Path('/home/asyraf'):raise RuntimeError('Run as asyraf')
    if not OLD.exists():
        if not (NEW/'db.sqlite3').is_file() or not alive():raise RuntimeError('New path is not healthy')
        print('VAULTWARDEN_MIGRATION=ALREADY_DONE');return
    if OLD.is_symlink() or NEW.exists() or not (OLD/'db.sqlite3').is_file():raise RuntimeError('Ambiguous Vault data paths')
    for name in ('vaultwarden-backup.path','vaultwarden-backup.service'):
        source=(REPO/'desired/host/zenbook/vaultwarden'/name).read_text()
        if str(NEW) not in source or str(OLD) in source:
            raise RuntimeError('Canonical backup units no longer match the reviewed new data path; left unchanged')
    for parent in (NEW.parent,NEW.parent.parent,NEW.parent.parent.parent):
        if parent.is_symlink():raise RuntimeError('Symlink destination parent refused')
    engine=['docker'] if run('docker','info',check=False).returncode==0 else ['sudo','-n','docker']
    mounted=run(*engine,'inspect','-f','{{range .Mounts}}{{if eq .Destination "/data"}}{{.Source}}{{end}}{{end}}',CONTAINER).stdout.strip()
    if mounted!=str(OLD) or not alive():raise RuntimeError('Existing Vault source/health differs; left unchanged')
    subnet=run(*engine,'network','inspect','-f','{{range .IPAM.Config}}{{.Subnet}}{{end}}','arch-vaultwarden_default').stdout.strip()
    if subnet!='10.253.240.0/24':raise RuntimeError('Existing Docker network differs from the reviewed subnet; left unchanged')
    compose=['compose','-p','arch-vaultwarden','--env-file',str(CONFIG/'tailscale.env'),'-f',str(REPO/'desired/host/zenbook/vaultwarden/compose.yaml')]
    image=run(*engine,'inspect','-f','{{.Config.Image}}',CONTAINER).stdout.strip()
    intended=run(*engine,*compose,'config','--images').stdout.strip()
    if image!=intended:raise RuntimeError('Existing image differs from canonical intent; review image policy before moving data')
    if run('sudo','-n','systemctl','is-active','vaultwarden-backup.service',check=False).stdout.strip()=='active':
        raise RuntimeError('Backup is active; let it finish and retry')
    envs=((CONFIG/'tailscale.env','VAULTWARDEN_DATA_DIR'),(CONFIG/'backup.env','VAULT_DATA_DIR'))
    for file,key in envs:
        if file.is_symlink() or file.stat().st_uid!=os.getuid() or file.stat().st_mode&0o077:raise RuntimeError('Private env ownership/mode differs')
        if sum(line.startswith(key+'=') for line in file.read_text().splitlines())!=1:raise RuntimeError('Private env key is ambiguous')
    active=[unit for unit in UNITS if unit!='vaultwarden-backup.service' and run('sudo','-n','systemctl','is-active',unit,check=False).stdout.strip()=='active']
    backup=Path(tempfile.mkdtemp(prefix='vault-move-',dir=HOME/'.local/state/arch-blueprint/maintenance'))
    backup.chmod(0o700)
    for file,key in envs:shutil.copy2(file,backup/file.name)
    for unit in UNITS:shutil.copy2(Path('/etc/systemd/system')/unit,backup/unit)
    compose=['compose','-p','arch-vaultwarden','--env-file',str(CONFIG/'tailscale.env'),'-f',str(REPO/'desired/host/zenbook/vaultwarden/compose.yaml')]
    stopped=moved=False
    try:
        run('sudo','-n','systemctl','stop','vaultwarden-backup.path','vaultwarden-backup-check.timer')
        if run('sudo','-n','systemctl','is-active','vaultwarden-backup.service',check=False).stdout.strip()=='active':raise RuntimeError('Backup started during pause')
        run(*engine,'stop',CONTAINER);stopped=True
        NEW.parent.mkdir(parents=True,exist_ok=True,mode=0o700)
        if OLD.stat().st_dev!=NEW.parent.stat().st_dev:raise RuntimeError('Cross-filesystem move refused')
        OLD.rename(NEW);moved=True
        for file,key in envs:envpath(file,key,NEW)
        for unit in UNITS:run('sudo','-n','install','-m0644',REPO/'desired/host/zenbook/vaultwarden'/unit,Path('/etc/systemd/system')/unit)
        run('sudo','-n','systemctl','daemon-reload')
        run(*engine,*compose,'up','-d','--wait')
        newmount=run(*engine,'inspect','-f','{{range .Mounts}}{{if eq .Destination "/data"}}{{.Source}}{{end}}{{end}}',CONTAINER).stdout.strip()
        if newmount!=str(NEW) or not alive():raise RuntimeError('New mount/health verification failed')
        for unit in active:run('sudo','-n','systemctl','start',unit)
    except Exception:
        if stopped:run(*engine,'stop',CONTAINER,check=False)
        if moved:
            if OLD.exists():raise RuntimeError('Rollback blocked by unexpected old path; private backup: '+str(backup))
            NEW.rename(OLD)
        for file,key in envs:shutil.copy2(backup/file.name,file)
        for unit in UNITS:run('sudo','-n','install','-m0644',backup/unit,Path('/etc/systemd/system')/unit,check=False)
        run('sudo','-n','systemctl','daemon-reload',check=False)
        if stopped:run(*engine,*compose,'up','-d','--wait',check=False)
        for unit in active:run('sudo','-n','systemctl','start',unit,check=False)
        raise RuntimeError('Migration failed; rollback attempted. Private backup retained: '+str(backup)) from None
    shutil.rmtree(backup)
    print('VAULTWARDEN_MIGRATION=PASS; consistent data moved, bind mount/health verified, temporary backup removed')

if __name__=='__main__':
    try:main()
    except (RuntimeError,OSError,subprocess.SubprocessError) as exc:
        # Do not print Compose/environment contents or a subprocess stdout/stderr.
        print('VAULTWARDEN_MIGRATION=REFUSED: '+str(exc));raise SystemExit(1)
