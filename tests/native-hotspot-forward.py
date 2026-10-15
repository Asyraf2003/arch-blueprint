#!/usr/bin/env python3
"""Run under sudo unshare --net. Tests real forwarding with isolated veth peers."""
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys

sys.dont_write_bytecode=True
if os.geteuid()!=0 or Path('/proc/self/ns/net').readlink()==Path('/proc/1/ns/net').readlink():
    raise SystemExit('requires root in a private network namespace; refusing live namespace')
root=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('hotspot',str(root/'desired/host/zenbook/bin/hotspot'))
spec=importlib.util.spec_from_loader(loader.name,loader);h=importlib.util.module_from_spec(spec);loader.exec_module(h)
def run(*args):return subprocess.run(args,check=True,text=True,capture_output=True).stdout
peer_code='''import sys,subprocess,json,urllib.request,threading,http.server
print('READY',flush=True)
for line in sys.stdin:
 try:
  req=json.loads(line)
  if 'cmd' in req:subprocess.run(req['cmd'],check=True,capture_output=True);answer=True
  elif 'server' in req:
   class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):self.send_response(200);self.end_headers();self.wfile.write(b'fixture-pass')
    def log_message(self,*args):pass
   server=http.server.HTTPServer(('198.51.100.2',8099),Handler)
   threading.Thread(target=server.serve_forever,daemon=True).start();answer=True
  else:answer=urllib.request.build_opener(urllib.request.ProxyHandler({})).open('http://198.51.100.2:8099',timeout=1).read().decode()
 except Exception:answer=False
 print(json.dumps(answer),flush=True)
'''
children=[]
def rpc(peer,request):
 peer.stdin.write(json.dumps(request)+'\n');peer.stdin.flush();return json.loads(peer.stdout.readline())
try:
 for _ in range(2):
  peer=subprocess.Popen(['unshare','--net',sys.executable,'-u','-c',peer_code],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
  children.append(peer);assert peer.stdout.readline().strip()=='READY'
 for name,other,child,router,remote in [('bp-hotspot0','client-end',children[0],'192.0.2.1/24','192.0.2.2/24'),('wlp98s0','uplink-end',children[1],'198.51.100.1/24','198.51.100.2/24')]:
  run('ip','link','add',name,'type','veth','peer','name',other)
  run('ip','link','set',other,'netns',str(child.pid))
  run('ip','addr','add',router,'dev',name);run('ip','link','set',name,'up')
  for args in [('ip','link','set','lo','up'),('ip','addr','add',remote,'dev',other),('ip','link','set',other,'up'),('ip','route','add','default','via',router.split('/')[0])]:
   assert rpc(child,{'cmd':args})
 assert rpc(children[1],{'server':True})
 run('sysctl','-w','net.ipv4.ip_forward=1')
 run('iptables','-N','DOCKER-USER');run('iptables','-A','FORWARD','-j','DOCKER-USER');run('iptables','-P','FORWARD','DROP')
 run('iptables','-N','FOREIGN-KEEP');run('iptables','-A','FOREIGN-KEEP','-j','RETURN')
 foreign=run('iptables','-S','FOREIGN-KEEP')
 assert rpc(children[0],{'get':True}) is False
 state={'token':'a'*40};saved=[]
 class Store:
  def save(self,value):saved.append(json.loads(json.dumps(value)))
 n=h.Native.__new__(h.Native)
 n.forward_on(state,{'device':'wlp98s0'},Store())
 assert saved[0]['forward']['subnet']=='192.0.2.0/24'
 assert rpc(children[0],{'get':True})=='fixture-pass'
 before=run('iptables','-S','DOCKER-USER')
 n.forward_on(state,{'device':'wlp98s0'},Store())
 assert run('iptables','-S','DOCKER-USER')==before
 n.forward_off(state)
 assert rpc(children[0],{'get':True}) is False
 assert run('iptables','-S','FOREIGN-KEEP')==foreign
 assert '-P FORWARD DROP' in run('iptables','-S','FORWARD')
 n.forward_off(state)
 print('NATIVE_FORWARD=PASS; blocked-before/HTTP-and-reply-after/idempotent/blocked-after-OFF/foreign-chain-and-DROP-preserved')
finally:
 for peer in children:
  peer.terminate()
 for peer in children:
  peer.wait(timeout=5)
