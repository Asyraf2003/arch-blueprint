"""Owned CAKE/IFB transaction; no routes, firewall or NetworkManager writes."""
import copy
import fcntl
import json
import os
from pathlib import Path
import subprocess
import uuid


class Unavailable(RuntimeError):pass


def run(*args):
    p=subprocess.run(list(args),capture_output=True,text=True,timeout=8)
    if p.returncode:raise Unavailable('native command failed: '+p.stderr.strip())
    return p.stdout


def parsed(*args):return json.loads(run(*args))


def normalize(items):
    # Kernel reference counts can vary independently of operator ownership.
    items=copy.deepcopy(items)
    for item in items:item.pop('refcnt',None)
    return items


class Owned:
    def __init__(self,directory):
        self.directory=Path(directory)
        if any(p.is_symlink() for p in (self.directory,*self.directory.parents)):
            raise Unavailable('state symlink refused')
        self.directory.mkdir(mode=0o700,parents=True,exist_ok=True)
        info=self.directory.stat()
        if info.st_uid!=os.getuid() or info.st_mode&0o077:raise Unavailable('private state owner/mode required')
        lock=self.directory/'lock'
        if lock.is_symlink():raise Unavailable('lock symlink')
        self.lock=open(lock,'a')
        os.chmod(lock,0o600)
        fcntl.flock(self.lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
        self.path=self.directory/'owner.json'
        if self.path.is_symlink():raise Unavailable('receipt symlink')
        self.record=json.loads(self.path.read_text()) if self.path.exists() else None

    def close(self):self.lock.close()

    def save(self):
        temp=self.directory/('receipt.'+uuid.uuid4().hex)
        fd=os.open(temp,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
        with os.fdopen(fd,'w') as stream:
            json.dump(self.record,stream);stream.write('\n');stream.flush();os.fsync(stream.fileno())
        temp.replace(self.path)

    @staticmethod
    def boot():return Path('/proc/sys/kernel/random/boot_id').read_text().strip()

    @staticmethod
    def namespace():return os.stat('/proc/self/ns/net').st_ino

    @staticmethod
    def link(name):
        links=parsed('/usr/bin/ip','-d','-j','link','show')
        return next((x for x in links if x['ifname']==name),None)

    @staticmethod
    def identity(link):
        # NetworkManager may legitimately change the station's privacy MAC on
        # reassociation. Kernel ifindex/netns/boot plus exact owned queues remain
        # the lifetime boundary; deleting/replacing a link loses those queues.
        return {key:link.get(key) for key in ('ifindex','ifname')}

    @staticmethod
    def qdiscs(name):
        return normalize(parsed('/usr/bin/tc','-j','qdisc','show','dev',name))

    def graph(self):
        r=self.record;iface=r['iface'];ifb=r['ifb']
        main=self.link(iface);other=self.link(ifb)
        q=self.qdiscs(iface) if main else []
        ingress=any(x['kind']=='ingress' for x in q)
        return {'main':self.identity(main) if main else None,'ifb':self.identity(other) if other else None,
                'ifb_up':('UP' in other['flags']) if other else None,
                'qdisc':q,'ifb_qdisc':self.qdiscs(ifb) if other else [],
                'filters':parsed('/usr/bin/tc','-j','filter','show','dev',iface,'parent','ffff:') if ingress else []}

    def verify(self):
        r=self.record
        if not r:raise Unavailable('no owned transaction')
        if r['boot']!=self.boot() or r['namespace']!=self.namespace():raise Unavailable('boot/netns ownership mismatch')
        actual=self.graph()
        if actual not in r['allowed']:raise Unavailable('foreign/drifted qdisc, filter or interface; refusing takeover')
        return actual

    def start(self,iface):
        if self.record:raise Unavailable('existing transaction requires recovery')
        link=self.link(iface)
        if not link:raise Unavailable('interface absent')
        before=self.qdiscs(iface)
        if len(before)!=1 or before[0]['kind']!='noqueue' or not before[0].get('root'):
            raise Unavailable('requires native noqueue root with no foreign qdisc')
        ifb='bptf'+uuid.uuid4().hex[:10]
        if self.link(ifb):raise Unavailable('IFB collision')
        self.record={'boot':self.boot(),'namespace':self.namespace(),'iface':iface,'ifb':ifb,
                     'original_qdisc':before,'allowed':[],'pending':None,'phase':'SETUP'}
        self.record['allowed']=[self.graph()];self.save()
        commands=[
            ('create_ifb',['/usr/bin/ip','link','add',ifb,'type','ifb']),
            ('enable_ifb',['/usr/bin/ip','link','set',ifb,'up']),
            ('ifb_cake',['/usr/bin/tc','qdisc','add','dev',ifb,'root','handle','b020:','cake','diffserv4','flows','memlimit','4mb','ingress','unlimited']),
            ('egress_cake',['/usr/bin/tc','qdisc','add','dev',iface,'root','handle','b010:','cake','diffserv4','flows','memlimit','4mb','unlimited']),
            ('ingress',['/usr/bin/tc','qdisc','add','dev',iface,'handle','ffff:','ingress']),
            ('redirect',['/usr/bin/tc','filter','add','dev',iface,'parent','ffff:','protocol','all','pref','49151','handle','1','matchall','action','mirred','egress','redirect','dev',ifb])]
        for label,command in commands:
            self.verify();self.record['pending']=label;self.save()
            run(*command)
            # On a kill between command and receipt, previous graph mismatch
            # deliberately refuses recovery. Setup queues are still unlimited.
            self.record['allowed']=[self.graph()];self.record['pending']=None;self.save()
        self.record['phase']='READY';self.save();self.verify()

    def rates(self,rx,tx):
        for role,rate in (('ifb_qdisc',rx),('qdisc',tx)):
            before=self.verify();after=copy.deepcopy(before)
            target=self.record['ifb'] if role=='ifb_qdisc' else self.record['iface']
            root=next(x for x in after[role] if x.get('root'))
            if root['kind']!='cake':raise Unavailable('owned CAKE absent')
            kbps=None if rate is None else round(rate*1000)
            root['options']['bandwidth']='unlimited' if rate is None else kbps*125
            if before==after:continue
            self.record['pending']='rate_'+role;self.record['allowed']=[before,after];self.save()
            options=['unlimited'] if kbps is None else ['bandwidth',str(kbps)+'kbit']
            run('/usr/bin/tc','qdisc','change','dev',target,'root','cake',*options)
            actual=self.verify()
            if actual!=after:raise Unavailable('CAKE rate readback mismatch')
            self.record['allowed']=[actual];self.record['pending']=None;self.save()

    def cleanup(self):
        if not self.record:return
        graph=self.verify();r=self.record;iface=r['iface'];ifb=r['ifb']
        operations=[]
        if any(x['kind']=='ingress' for x in graph['qdisc']):
            after=copy.deepcopy(graph);after['qdisc']=[x for x in after['qdisc'] if x['kind']!='ingress'];after['filters']=[]
            operations.append((['/usr/bin/tc','qdisc','del','dev',iface,'ingress'],after));graph=after
        if any(x.get('handle')=='b010:' for x in graph['qdisc']):
            after=copy.deepcopy(graph);after['qdisc']=r['original_qdisc']
            operations.append((['/usr/bin/tc','qdisc','del','dev',iface,'root'],after));graph=after
        if graph['ifb'] is not None:
            after=copy.deepcopy(graph);after['ifb']=None;after['ifb_up']=None;after['ifb_qdisc']=[]
            operations.append((['/usr/bin/ip','link','del',ifb],after));graph=after
        for command,after in operations:
            before=self.verify();self.record['allowed']=[before,after];self.record['pending']='cleanup';self.save()
            run(*command)
            if self.verify()!=after:raise Unavailable('cleanup readback mismatch')
            self.record['allowed']=[after];self.record['pending']=None;self.save()
        self.record['phase']='CLEANED';self.save();self.path.unlink();self.record=None
