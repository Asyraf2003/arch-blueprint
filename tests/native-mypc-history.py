#!/usr/bin/env python3
"""Opt-in real Drive proof with synthetic data, isolated local/state and cloud paths."""
import importlib.machinery
import importlib.util
import json
import os
import re
from pathlib import Path
import subprocess
import sys
import uuid

assert sys.argv[1:] in (['--isolated-drive-fixture'],['--resume-after-local-delete']) and os.geteuid()!=0
resume=sys.argv[1:]==['--resume-after-local-delete']
os.umask(0o077)
source=Path(__file__).resolve().parents[1]/'desired/host/zenbook/drive-sync/mypc-sync'
loader=importlib.machinery.SourceFileLoader('mypc_fixture',str(source))
spec=importlib.util.spec_from_loader(loader.name,loader)
mypc=importlib.util.module_from_spec(spec);loader.exec_module(mypc)
config=Path(os.environ.get('XDG_CONFIG_HOME',Path.home()/'.config'))/'rclone/rclone.conf'
mypc.remote_ready(config)
os.environ['RCLONE_CONFIG']=str(config)
base=Path(os.environ.get('XDG_STATE_HOME',Path.home()/'.local/state'))/'arch-blueprint/mypc-fixtures'
mypc.private_dir(base)
if resume:
    previous=json.loads((base/'latest-proof.json').read_text())
    case=Path(previous['proof_path']).parent
    assert case.parent==base and re.fullmatch('history-[0-9a-f]{32}',case.name) and not case.is_symlink()
    report=json.loads((case/'proof.json').read_text())
    assert 'local_recovery_copy_exists_before_delete_propagation' in report['checks']
    assert 'drive_delete_stays_in_trash_and_deletes_local_counterpart' not in report['checks']
    label=case.name;report['result']='PENDING'
else:
    label='history-'+uuid.uuid4().hex;case=base/label;mypc.private_dir(case)
    report=dict(result='PENDING',root_id=mypc.ROOT_ID,production_pairs_touched=False,checks=[])
home,state=case/'home',case/'state'
for path in (home,state,home/'documents'):mypc.private_dir(path)
prefix='.history/.domain2-fixtures/'+label
def save():
    p=case/'proof.json';p.write_text(json.dumps(report,indent=2)+'\n');p.chmod(0o600)
    latest=base/'latest-proof.json';latest.write_text(json.dumps(report|{'proof_path':str(p)},indent=2)+'\n');latest.chmod(0o600)
def command(args):
    result=subprocess.run(args,capture_output=True,text=True,timeout=240)
    if result.returncode:
        labels={'NETWORK':r'lookup .*no such host|could not resolve|network is unreachable|timeout',
                'REAUTH':r'invalid_grant|invalid_client|reauth|token.*(?:expired|revoked)',
                'ACCESS':r'permission|forbidden|403|401'}
        report.update(result='FAIL',failed_command=args[1],returncode=result.returncode,
                      error_labels=[k for k,v in labels.items() if re.search(v,result.stderr,re.I)]);save()
        raise RuntimeError('isolated rclone command failed; private proof records its stage, no credentials printed')
    return result.stdout
def remote(path='documents'):
    return 'MYPC:'+prefix+'/'+path
expect_archive=False
def isolated_run(args,**kwargs):
    assert args[0]=='rclone' and args[1] in ('copyto','copy','bisync')
    if args[1]=='bisync':
        assert args[2]==str(home/'documents') and args[args.index('--workdir')+1]==str(state/'documents')
        if expect_archive:
            copies=list((home/'.history/mypc/documents').glob('*/drive/local-renamed'))
            assert any(p.read_text()=='local edit' for p in copies)
            report['checks'].append('local_recovery_copy_exists_before_delete_propagation')
    mapped=[('MYPC:'+prefix+'/'+a[5:]) if a.startswith('MYPC:') else a for a in args]
    return command(mapped)
mypc.FOLDERS=('documents',);mypc.run=isolated_run
def sync(initial=False):mypc.synchronize(home,state,initial=initial)
def upload(name,content):
    payload=case/'upload';payload.write_text(content)
    command(['rclone','copyto',str(payload),remote('documents/'+name)])
def names(trashed=False):
    if trashed:
        # Root only this synthetic child for the read; runtime config is untouched.
        entries=json.loads(command(['rclone','lsjson',remote(''),'--dirs-only']))
        folders=[row['ID'] for row in entries if row.get('Name')=='documents' and row.get('ID')]
        assert len(folders)==1, 'synthetic fixture child must have exactly one Drive directory ID'
        folder=folders[0]
        rows=json.loads(command(['rclone','lsjson','MYPC:','--drive-root-folder-id',folder,
                                 '--drive-trashed-only','--files-only']))
    else:rows=json.loads(command(['rclone','lsjson',remote(),'--files-only']))
    return {row['Name'] for row in rows}
save()
try:
    if not resume:
        print('DRIVE_FIXTURE_CREATE_AND_BIDIRECTIONAL=RUNNING',flush=True)
        for name,content in (('local','local initial'),('stable1','stable1'),('stable2','stable2')):
            (home/'documents'/name).write_text(content)
        upload('drive','drive initial');sync(initial=True)
        assert (home/'documents/drive').read_text()=='drive initial'
        assert command(['rclone','cat',remote('documents/local')])=='local initial'
        (home/'documents/local').write_text('local edit');upload('drive','drive edit');sync()
        assert (home/'documents/drive').read_text()=='drive edit'
        assert command(['rclone','cat',remote('documents/local')])=='local edit'
        report['checks'].append('new_and_edited_files_both_directions')
        (home/'documents/local').rename(home/'documents/local-renamed');sync()
        command(['rclone','moveto',remote('documents/drive'),remote('documents/drive-renamed')]);sync()
        assert 'local-renamed' in names() and 'local' not in names()
        assert (home/'documents/drive-renamed').read_text()=='drive edit' and not (home/'documents/drive').exists()
        report['checks'].append('renames_both_directions')
    print('DRIVE_FIXTURE_DELETE_RECOVERY_AND_TRASH=RUNNING',flush=True)
    if not resume:
        (home/'documents/local-renamed').unlink();expect_archive=True;sync();expect_archive=False
    assert 'local-renamed' not in names() and 'local-renamed' in names(trashed=True)
    report['checks'].append('local_delete_propagates_to_actual_drive_trash')
    command(['rclone','deletefile',remote('documents/drive-renamed'),'--drive-use-trash=true'])
    assert 'drive-renamed' in names(trashed=True)
    sync()
    assert not (home/'documents/drive-renamed').exists() and 'drive-renamed' in names(trashed=True)
    assert any(p.read_text()=='drive edit' for p in (home/'.history/mypc/documents').glob('*/local/drive-renamed'))
    report['checks'].append('drive_delete_stays_in_trash_and_deletes_local_counterpart')
    # All user files may be removed in one pass; the hidden access marker stays.
    # Only isolated synthetic cloud paths under .history/.domain2-fixtures are used.
    bulk = tuple(f'bulk-{number}' for number in range(7))
    for number, item in enumerate(bulk):
        (home/'documents'/item).write_text(f'local-bulk-{number}')
    sync()
    for item in bulk:
        (home/'documents'/item).unlink()
    expect_archive = False
    sync()
    assert not (set(bulk) & names())
    for number, item in enumerate(bulk):
        copies=list((home/'.history/mypc/documents').glob(f'*/drive/{item}'))
        assert any(p.read_text()==f'local-bulk-{number}' for p in copies)
    report['checks'].append('full_local_delete_archived_before_drive_propagation')
    for number, item in enumerate(bulk):
        (home/'documents'/item).write_text(f'drive-bulk-{number}')
    sync()
    for item in bulk:
        command(['rclone','deletefile',remote('documents/'+item),'--drive-use-trash=true'])
    sync()
    for number,item in enumerate(bulk):
        assert not (home/'documents'/item).exists()
        copies=list((home/'.history/mypc/documents').glob(f'*/local/{item}'))
        assert any(p.read_text()==f'drive-bulk-{number}' for p in copies)
    report['checks'].append('full_drive_delete_archived_before_local_propagation')
    assert '.history' not in names()
    report['checks'].append('local_history_outside_synced_folder')
    mypc.remote_ready(config)
    report.update(result='PASS',remote_fixture=remote(),retained_fixture=True);save()
    print('DRIVE_HISTORY_AND_TRASH_FIXTURE=PASS; PRODUCTION_PAIRS_TOUCHED=NO; ROOT_ID_UNCHANGED=True',flush=True)
    print('PRIVATE_PROOF='+str(case/'proof.json'),flush=True)
except Exception:
    report['result']='FAIL';save();raise
