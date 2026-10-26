#!/usr/bin/env python3
"""Guarded V2 upgrade and native shadow trial: never forces a Wi-Fi handover."""
import argparse
import contextlib
import copy
import io
import json
import os
from pathlib import Path
import sys
import tempfile
import time

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
from importlib.machinery import SourceFileLoader
from importlib.util import module_from_spec,spec_from_loader


def module(name,path):
    loader=SourceFileLoader(name,str(path));spec=spec_from_loader(name,loader)
    result=module_from_spec(spec);loader.exec_module(result);return result


class ManualIntervention(RuntimeError):pass


def inhibition_identity(path):
    if path.is_symlink() or not path.is_file():return None
    stat=path.stat()
    return stat.st_ino,stat.st_mtime_ns,path.read_bytes()


def assess(native,helper,store,state,policy,seconds,record):
    original=native.current()
    if not original or not original.get('trusted') or not native.healthy() or not native.validation_available():
        raise RuntimeError('need a trusted active connection with verified Internet; no connection was changed')
    start=helper.clock();deadline=start+seconds;next_evaluation=start;frames=[]
    while True:
        if not native.same(original):raise ManualIntervention('native/manual connection changed; no restoration attempted')
        output=io.StringIO()
        if helper.clock()>=next_evaluation:
            with contextlib.redirect_stdout(output):helper.tick(native,store,state,policy,shadow=True)
            next_evaluation=helper.clock()+60
        frame=dict(at=helper.clock(),connectivity='full' if native.healthy() else 'portal' if native.portal() else 'unknown',
                   status=output.getvalue().strip(),evaluation=copy.deepcopy(state.get('shadow_evaluation')))
        frames.append(frame);record(frames)
        remaining=deadline-helper.clock()
        if remaining<=0:break
        time.sleep(min(3,remaining))
    evaluation=state.get('shadow_evaluation',{})
    safe=(native.same(original) and native.healthy() and evaluation.get('decision')=='keep' and
          evaluation.get('healthy') is True and start<=evaluation.get('at',-1)<=helper.clock() and
          helper.clock()-evaluation['at']<=policy['scan_max_age_seconds'] and
          not any(f.get('evaluation',{}).get('decision')=='would_switch' for f in frames if f.get('evaluation')))
    return frames,bool(safe)


def main(argv):
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--upgrade',action='store_true',help='guarded eight-file upgrade, initially held')
    parser.add_argument('--seconds',type=int,default=180,help='native shadow duration, 120..600 seconds')
    parser.add_argument('--enable-if-keep',action='store_true',help='enable normal V2 only after a fresh healthy KEEP assessment')
    args=parser.parse_args(argv)
    if not 120<=args.seconds<=600:parser.error('trial must be 120..600 seconds')
    os.umask(0o077);output=Path(tempfile.mkdtemp(prefix='wifi-safe-trial-'))
    report=dict(connection_changes_requested=False,forced_handover=False,enabled=False,frames=[])
    manifest=output/'proof.json';snapshot=None;inhibition=None;flag=None
    def save(frames=None):
        if frames is not None and inhibition is not None and inhibition_identity(flag)!=inhibition:
            raise ManualIntervention('automatic Wi-Fi hold changed outside this trial; preserving operator choice')
        if frames is not None:report['frames']=frames
        temp=output/'proof.tmp';temp.write_text(json.dumps(report,indent=2)+'\n');temp.replace(manifest)
    print('WIFI_SAFE_TRIAL='+str(manifest),flush=True)
    try:
        h=module('trial_helper',ROOT/'desired/host/zenbook/wifi-smart/helper')
        d=module('trial_deployment',ROOT/'desired/host/zenbook/wifi-smart/reconcile.py')
        u=module('trial_upgrade',ROOT/'pilot/wifi-portal-upgrade.py')
        policy=json.loads(h.POLICY.read_text());native=h.Native(policy);original=native.current()
        if not original or not original.get('trusted') or not native.healthy() or not native.validation_available():
            raise RuntimeError('native readiness not satisfied; no upgrade attempted')
        report.update(original=original,initial_connectivity='full',backend_owner=native.backend_owner())
        live_store=h.Store()
        if args.upgrade:
            with live_store.lock():
                live=live_store.load()
                if live.get('handover',{}).get('phase') not in (None,'VERIFIED','RESTORED'):
                    raise RuntimeError('unfinished handover; no upgrade or forced recovery attempted')
                if not native.same(original):raise RuntimeError('connection changed before upgrade')
                snapshot=u.apply(hold=True);report['upgrade_snapshot']=str(snapshot)
        elif not (d.BIN/'disabled').is_file():
            raise RuntimeError('shadow-only trial requires automatic Wi-Fi already held; use guarded --upgrade first')
        d.verify()
        flag=d.BIN/'disabled';inhibition=inhibition_identity(flag)
        if inhibition is None:raise ManualIntervention('automatic Wi-Fi is no longer held')
        if not native.same(original):raise ManualIntervention('connection changed during file upgrade; preserving operator choice')
        report['source_files_verified']=True;save()
        shadow=h.Store(output/'shadow-state');state=shadow.load();live=live_store.load()
        for key in ('history','failed','last_switch','observed_uuid','observed_active_path','observed_backend_owner','settle_until'):
            if key in live:state[key]=copy.deepcopy(live[key])
        frames,safe=assess(native,h,shadow,state,policy,args.seconds,save)
        report.update(frames=frames,fresh_healthy_keep=safe,final= native.current(),final_connectivity=native.connectivity())
        if args.enable_if_keep and safe:
            if inhibition_identity(flag)!=inhibition:raise ManualIntervention('operator changed automatic Wi-Fi hold')
            d.enable()
            if not native.same(original):
                d.disable();raise ManualIntervention('connection changed during enablement; preserving operator choice with automation held')
            if not native.healthy():
                d.disable();raise RuntimeError('Internet validation changed during enablement; automation held')
            report['enabled']=True
        save()
        print('WIFI_SAFE_TRIAL=PASS; forced handovers=0',flush=True)
        print('AUTOMATIC_WIFI='+('ENABLED_AFTER_HEALTHY_KEEP' if report['enabled'] else 'HELD; no forced handover'))
        print('PROOF='+str(manifest))
        if snapshot:print('ROLLBACK=python3 '+str(ROOT/'pilot/wifi-portal-upgrade.py')+' rollback '+str(snapshot))
        return 0
    except BaseException as error:
        report['error']=str(error)
        if snapshot and not isinstance(error,ManualIntervention):
            try:u.rollback(snapshot);report['bundle_rollback']='restored previous owned files and activation intent'
            except BaseException as rollback:report['bundle_rollback_error']=str(rollback)
        save();print('WIFI_SAFE_TRIAL=FAILED; see '+str(manifest),file=sys.stderr)
        return 1


if __name__=='__main__':sys.exit(main(sys.argv[1:]))
