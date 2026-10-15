#!/usr/bin/env python3
"""Opt-in root-only network namespace experiment, NOT a deployed feature.

Run explicitly: sudo python -B tests/proof-taskfirst-native.py
~135s, local synthetic traffic only; no physical network configuration writes.
The feedback algorithm here is an experiment, not an accepted runtime controller.
ifb/sch_cake modules can remain loaded after private namespaces are removed.
"""
import collections
import json
import math
import os
from pathlib import Path
import select
import socket
import statistics
import struct
import subprocess
import sys
import threading
import tempfile
import time
import uuid

HERE=Path(__file__).resolve()

def run(*args):
    return subprocess.check_output(list(args),text=True,stderr=subprocess.STDOUT,timeout=8)

def server(kind):
    if kind=='tcp':
        s=socket.socket();s.setsockopt(socket.SOL_SOCKET,socket.SO_REUSEADDR,1)
        s.bind(('192.0.2.2',18000));s.listen();print('READY',flush=True)
        while True:
            c,_=s.accept()
            try:
                while True:c.sendall(bytes(65536))
            except (BrokenPipeError,ConnectionResetError):pass
            finally:c.close()
    else:
        s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM)
        s.bind(('192.0.2.2',18001));print('READY',flush=True)
        while True:
            data,peer=s.recvfrom(2048);s.sendto(data,peer)

def client():
    duration=int(sys.argv[2])
    warmup=5 if duration>18 else 6
    start=time.monotonic();end=start+duration;bulk={};errors=[]
    def download():
        try:
            with socket.create_connection(('192.0.2.2',18000),timeout=3) as s:
                s.settimeout(1);total=measured=0
                while time.monotonic()<end:
                    try:data=s.recv(65536)
                    except socket.timeout:continue
                    if not data:break
                    total+=len(data)
                    if time.monotonic()>=start+warmup:measured+=len(data)
            bulk.update(bytes=total,measured_mbps=measured*8/(duration-warmup)/1e6)
        except Exception as e:errors.append(str(e))
    worker=threading.Thread(target=download);worker.start()
    s=socket.socket(socket.AF_INET,socket.SOCK_DGRAM);s.setblocking(False)
    s.connect(('192.0.2.2',18001));assert s.getsockopt(socket.IPPROTO_IP,socket.IP_TOS)==0
    next_send=start;sequence=0;sent=0;pending={};rtts=[];bins=collections.defaultdict(list)
    while time.monotonic()<end+1:
        now=time.monotonic()
        if now>=next_send and now<end:
            s.send(struct.pack('!I',sequence)+bytes(124))
            pending[sequence]=now
            if now>=start+warmup:sent+=1
            sequence+=1;next_send+=0.02
        ready,_,_=select.select([s],[],[],max(0,min(0.02,next_send-now)) if now<end else 0.02)
        if ready:
            data=s.recv(2048);seq=struct.unpack('!I',data[:4])[0];at=pending.pop(seq,None)
            if at is not None and at>=start+warmup:
                rtt=(time.monotonic()-at)*1000;rtts.append(rtt);bins[int(at-start)].append(rtt)
    s.close();worker.join(3)
    if worker.is_alive() or errors or not rtts:raise RuntimeError('incomplete traffic proof: '+repr(errors))
    ordered=sorted(rtts)
    print(json.dumps({'bulk':bulk,'udp_dscp':0,'udp_measured_sent':sent,'udp_received':len(rtts),
        'udp_loss':sent-len(rtts),'rtt_ms':{'avg':statistics.mean(rtts),'p95':ordered[math.ceil(.95*len(ordered))-1],
        'max':max(rtts)},'duration_seconds':duration,'warmup_seconds':warmup,
        'per_second':{k:{'avg':statistics.mean(v),'p95':sorted(v)[math.ceil(.95*len(v))-1]} for k,v in bins.items()}}),flush=True)

def controller(namespace,router,stop,records):
    def tc(*args):return run('ip','netns','exec',namespace,'tc',*args)
    def ping():
        out=run('ip','netns','exec',namespace,'ping','-n','-q','-c','1','-W','1','192.0.2.2')
        return float(out.split(' = ')[1].split('/')[0])
    baseline=min(ping() for _ in range(4))
    raw=json.loads(run('ip','-n',namespace,'-s','-j','link','show','dev','cc'))[0]['stats64']['rx']['bytes']
    last=time.monotonic();began=last;rate=None;high=0;next_change=0;stage=0
    while not stop.wait(.5):
        now=time.monotonic();elapsed=now-began
        if elapsed>=20 and stage==0:
            run('ip','netns','exec',router,'tc','qdisc','replace','dev','rc','root','tbf','rate','8mbit','burst','16kb','limit','512000');stage=1
        if elapsed>=42 and stage==1:
            run('ip','netns','exec',router,'tc','qdisc','replace','dev','rc','root','tbf','rate','28mbit','burst','32kb','limit','512000');stage=2
        new=json.loads(run('ip','-n',namespace,'-s','-j','link','show','dev','cc'))[0]['stats64']['rx']['bytes']
        load=max(0,(new-raw)*8/(now-last)/1e6);raw=new;last=now
        rtt=ping();baseline=min(baseline,rtt);extra=rtt-baseline
        high=high+1 if extra>15 else 0
        choice=rate
        if high>=2 and load>=.5 and now>=next_change:
            choice=max(.256,min(rate*.87 if rate else load*.87,load*.93));next_change=now+2;high=0
        elif rate and extra<8 and load>=rate*.8 and now>=next_change:
            choice=min(2500,rate*1.08+.05);next_change=now+1
        if choice!=rate:
            tc('qdisc','change','dev','ifbcall','root','cake','bandwidth',str(round(choice*1000))+'kbit')
            rate=choice
        records.append({'seconds':round(elapsed,2),'stage':stage,'load_mbps':round(load,3),'rate_mbps':None if rate is None else round(rate,3),'rtt_ms':rtt,'extra_ms':round(extra,3)})

def main():
    if os.getuid()!=0:raise SystemExit('UNAVAILABLE: explicit root required for private network namespaces')
    token='bptf'+uuid.uuid4().hex[:8];c,r,s=[token+x for x in ('c','r','s')]
    created=[];servers=[];results={}
    host_before=json.loads(run('ip','-j','link','show'))
    qdisc_before=run('tc','-j','qdisc','show','dev','wlp98s0')
    def ip(ns,*args):return run('ip','-n',ns,*args)
    def tc(ns,*args):return run('ip','netns','exec',ns,'tc',*args)
    try:
        run('modprobe','ifb','numifbs=0');run('modprobe','sch_cake')
        for ns in (c,r,s):run('ip','netns','add',ns);created.append(ns)
        ip(c,'link','add','cc','type','veth','peer','name','rc','netns',r)
        ip(s,'link','add','ss','type','veth','peer','name','rs','netns',r)
        for ns,dev,address in ((c,'cc','198.51.100.2/24'),(r,'rc','198.51.100.1/24'),(r,'rs','192.0.2.1/24'),(s,'ss','192.0.2.2/24')):
            ip(ns,'address','add',address,'dev',dev);ip(ns,'link','set',dev,'up')
        for ns in (c,r,s):ip(ns,'link','set','lo','up')
        ip(c,'route','add','192.0.2.0/24','via','198.51.100.1')
        ip(s,'route','add','198.51.100.0/24','via','192.0.2.1')
        run('ip','netns','exec',r,'sysctl','-qw','net.ipv4.ip_forward=1')
        for kind in ('tcp','udp'):
            p=subprocess.Popen(['ip','netns','exec',s,sys.executable,str(HERE),'server',kind],stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
            servers.append(p)
            if not select.select([p.stdout],[],[],3)[0] or p.stdout.readline().strip()!='READY':raise RuntimeError('server not ready')
        previous=False
        for variant in ('baseline','autorate','fixed_control','adaptive'):
            if previous:
                tc(c,'qdisc','del','dev','cc','ingress');ip(c,'link','del','ifbcall')
            tc(r,'qdisc','replace','dev','rc','root','tbf','rate','20mbit','burst','32kb','limit','512000')
            if variant!='baseline':
                ip(c,'link','add','ifbcall','type','ifb');ip(c,'link','set','ifbcall','up')
                option=['autorate-ingress'] if variant=='autorate' else (['bandwidth','18mbit'] if variant=='fixed_control' else ['unlimited'])
                tc(c,'qdisc','add','dev','ifbcall','root','cake','besteffort','flows','ingress','memlimit','4mb',*option)
                tc(c,'qdisc','add','dev','cc','handle','ffff:','ingress')
                tc(c,'filter','add','dev','cc','parent','ffff:','protocol','all','matchall','action','mirred','egress','redirect','dev','ifbcall')
                previous=True
            stop=threading.Event();records=[];failures=[]
            def adapt():
                try:controller(c,r,stop,records)
                except Exception as error:failures.append(str(error))
            worker=threading.Thread(target=adapt) if variant=='adaptive' else None
            if worker:worker.start();time.sleep(.5)
            try:out=subprocess.check_output(['ip','netns','exec',c,sys.executable,str(HERE),'client','72' if worker else '18'],text=True,stderr=subprocess.STDOUT,timeout=81)
            finally:
                stop.set()
                if worker:worker.join(10)
            if (worker and worker.is_alive()) or failures:raise RuntimeError('adaptive controller failed: '+repr(failures))
            results[variant]=json.loads(out)
            if variant!='baseline':results[variant]['cake']=json.loads(tc(c,'-s','-j','qdisc','show','dev','ifbcall'))
            results[variant]['controller']=records
            print(json.dumps({'variant':variant,'result':{k:v for k,v in results[variant].items() if k not in ('controller','per_second','cake')}}),flush=True)
    finally:
        for p in servers:
            p.terminate()
            try:p.wait(timeout=2)
            except subprocess.TimeoutExpired:p.kill();p.wait(timeout=2)
        # Each client has a subprocess timeout and must have exited before deletion.
        for ns in reversed(created):
            pids=run('ip','netns','pids',ns).split()
            if pids:raise RuntimeError('unexpected remaining private processes; refusing cleanup '+ns)
            run('ip','netns','del',ns)
        host_after=json.loads(run('ip','-j','link','show'))
        assert sorted(x['ifname'] for x in host_before)==sorted(x['ifname'] for x in host_after)
        assert run('tc','-j','qdisc','show','dev','wlp98s0')==qdisc_before
        results['cleanup']={'owned_namespaces_removed':created,'host_interfaces_unchanged':True,'wifi_qdisc_unchanged':True,
            'only_global_side_effect':'kernel modules may remain loaded; no physical qdisc/sysctl/firewall changes'}
        output=Path(tempfile.mkdtemp(prefix='taskfirst-native-proof.'))
        (output/'results.json').write_text(json.dumps(results,indent=2)+'\n')
        print('RESULTS='+str(output/'results.json'),flush=True)
        print('PRIVATE_FIXTURE_CLEANUP=PASS',flush=True)

if __name__=='__main__':
    if len(sys.argv)>1 and sys.argv[1]=='server':server(sys.argv[2])
    elif len(sys.argv)>1 and sys.argv[1]=='client':client()
    else:main()
