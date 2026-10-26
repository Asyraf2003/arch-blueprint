#!/usr/bin/env python3
"""Record native Wi-Fi evidence without activation, deployment or speedtests."""
import argparse
import hashlib
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
BUNDLE=ROOT/'desired/host/zenbook/wifi-smart'


def module(name,path):
    loader=importlib.machinery.SourceFileLoader(name,str(path))
    spec=importlib.util.spec_from_loader(name,loader)
    result=importlib.util.module_from_spec(spec);loader.exec_module(result);return result


def deployment(reconciler):
    receipt_path=reconciler.STATE/'latest.json'
    if receipt_path.is_symlink():raise RuntimeError('unsafe receipt')
    receipt=json.loads(receipt_path.read_text()) if receipt_path.is_file() else {}
    rows=[]
    for path,source,mode in reconciler.payloads():
        reconciler.safe(path)
        data=path.read_bytes() if path.is_file() else None
        rows.append(dict(path=str(path),source_matches=data==source and path.stat().st_mode&0o777==mode,
                         receipt_matches=data is not None and hashlib.sha256(data).hexdigest()==receipt.get('after',{}).get(str(path))))
    return rows


def worker_journal(path):
    if path.is_symlink():raise RuntimeError('unsafe worker journal')
    data=json.loads(path.read_text()) if path.is_file() else {}
    if data.get('boot')!=Path('/proc/sys/kernel/random/boot_id').read_text().strip():return {}
    return data.get('handover',{})


def transitions(frames):
    """Require actual native activations plus a matching in-window owned journal."""
    evidence=[];seen=set()
    for index,frame in enumerate(frames):
        after=frame.get('current') or {};journal=frame.get('handover',{})
        phase=journal.get('phase');started=journal.get('started',-1)
        token=(started,phase,after.get('active_path'))
        if phase not in ('VERIFIED','RESTORED') or token in seen:continue
        if not all(journal.get(k) for k in ('old_uuid','target_uuid','old_active_path','target_active_path')):continue
        if journal['old_uuid']==journal['target_uuid'] or journal['old_active_path']==journal['target_active_path']:continue
        before=[f for f in frames[:index] if f['at']<=started<=frame['at'] and
                (f.get('current') or {}).get('uuid')==journal.get('old_uuid') and
                (f.get('current') or {}).get('active_path')==journal.get('old_active_path')]
        if not before:continue
        if phase=='VERIFIED':
            matches=(after.get('uuid')==journal.get('target_uuid') and
                     after.get('active_path')==journal.get('target_active_path'))
        else:
            target_seen=any((f.get('current') or {}).get('uuid')==journal.get('target_uuid') and
                            (f.get('current') or {}).get('active_path')==journal.get('target_active_path') and
                            started<=f['at']<=frame['at'] for f in frames[:index])
            restored_path=journal.get('rescue_active_path') or journal.get('recovery_active_path')
            matches=(target_seen and bool(restored_path) and after.get('uuid')==journal.get('old_uuid') and
                     after.get('active_path')==restored_path)
        if matches:
            seen.add(token)
            evidence.append(dict(phase=phase,at=frame['at'],internet_before=before[-1]['connectivity'],
                                 internet_after=frame['connectivity']))
    return evidence


def observe(native,helper,state_path,seconds):
    frames=[];deadline=helper.clock()+seconds
    while True:
        current=native.current()
        frames.append(dict(at=helper.clock(),current=current,
                           connectivity=native.connectivity() if current else 'no_wifi',
                           handover=worker_journal(state_path)))
        remaining=deadline-helper.clock()
        if remaining<=0:break
        time.sleep(min(3,remaining))
    return frames


def main(argv):
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--refresh',action='store_true',help='request one native Internet validation; never reconnect')
    parser.add_argument('--observe-seconds',type=int,default=0,help='passively observe 0..600 seconds')
    args=parser.parse_args(argv)
    if not 0<=args.observe_seconds<=600:parser.error('observation must be 0..600 seconds')
    os.umask(0o077)
    output=Path(tempfile.mkdtemp(prefix='wifi-native-proof-'))
    report=dict(native_access=False,connection_changes_requested=False)
    try:
        helper=module('proof_wifi_helper',BUNDLE/'helper')
        reconciler=module('proof_wifi_deployment',BUNDLE/'reconcile.py')
        report['deployment']=deployment(reconciler)
        policy=json.loads((BUNDLE/'policy.json').read_text());native=helper.Native(policy)
        report.update(native_access=True,nm_version=native.client.get_version(),
                      checker_available=bool(native.client.connectivity_check_get_available()),
                      checker_enabled=bool(native.client.connectivity_check_get_enabled()))
        current=native.current()
        if args.refresh and current:
            native.refresh_connectivity()
            if not native.same(current):raise RuntimeError('connection changed during validation; no restoration attempted')
        report['refresh_requested']=args.refresh
        scan=native.freshness();fresh=scan>=0 and 0<=helper.clock()-scan/1000<=policy['scan_max_age_seconds']
        peers=native.candidates(current,failover=not native.healthy()) if current and fresh else []
        report.update(scan_cache_fresh=fresh,cached_eligible_alternatives=len({p['uuid'] for p in peers if p['uuid']!=current['uuid']}))
        state_path=Path(os.environ.get('XDG_STATE_HOME',str(Path.home()/'.local/state')))/'arch-blueprint/wifi-smart/state.json'
        report['frames']=observe(native,helper,state_path,args.observe_seconds)
        report['observed_transitions']=transitions(report['frames'])
        report['deployment_after']=deployment(reconciler)
        report['source_identity_verified']=all(row['source_matches'] and row['receipt_matches'] for row in report['deployment']+report['deployment_after'])
        timer=subprocess.run(['systemctl','--user','show','blueprint-wifi-smart.timer','-p','ActiveState','--value'],capture_output=True,text=True,timeout=5,check=False)
        report['timer_state']=timer.stdout.strip() if timer.returncode==0 else 'unavailable'
    except Exception as error:
        report['error']=str(error)
    (output/'proof.json').write_text(json.dumps(report,indent=2)+'\n')
    print('WIFI_NATIVE_PROOF='+str(output/'proof.json'))
    print('NATIVE_ACCESS='+('PASS' if report['native_access'] else 'UNAVAILABLE'))
    print('SOURCE_MATCHES='+str(sum(row['source_matches'] for row in report.get('deployment',[])))+'/8')
    print('OBSERVED_OWNED_TRANSITIONS='+str(len(report.get('observed_transitions',[]))))
    if report.get('error'):
        print('PROOF_ERROR='+report['error']);return 1
    print('CURRENT_CONNECTIVITY='+report['frames'][-1]['connectivity'])
    print('CACHED_ALTERNATIVES='+str(report['cached_eligible_alternatives']) if report['scan_cache_fresh'] else 'CACHED_ALTERNATIVES=UNKNOWN_STALE_SCAN')
    return 0


if __name__=='__main__':sys.exit(main(sys.argv[1:]))
