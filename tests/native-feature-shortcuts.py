#!/usr/bin/env python3
"""Native Openbox/XTest with disposable providers; never drives the host display."""
import json
import os
from pathlib import Path
import selectors
import shutil
import subprocess
import sys
import tempfile
import time
import xml.etree.ElementTree as ET

sys.dont_write_bytecode=True
REPO=Path(__file__).resolve().parents[1]
proof=Path(tempfile.mkdtemp(prefix='copilot-native-',dir=os.environ.get('SHORTCUT_PROOF_PARENT')))
proof.chmod(0o700);children=[];env=None;cases=[];owned_lock=None;server_pid=None


def wait(condition,timeout=8):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        try:
            value=condition()
            if value:return value
        except (FileNotFoundError,ValueError):pass
        time.sleep(.02)
    raise AssertionError('private condition timed out; proof='+str(proof))


def cmd(*args):
    assert env and env['DISPLAY']!=os.environ.get('DISPLAY')
    r=subprocess.run([str(a) for a in args],env=env,capture_output=True,text=True,timeout=8)
    if r.returncode:raise AssertionError((args,r.stdout,r.stderr))
    return r.stdout


def events():return (proof/'events').read_text().splitlines() if (proof/'events').exists() else []
def key(*args):cmd('xdotool',*args)
def release():key('keyup','c','Alt_L','Shift_L','Super_L','Super_R','201')
def settle():time.sleep(.15)
def expect(label,action,wanted):
    start=len(events());action();wait(lambda:len(events())>=start+len(wanted));settle()
    actual=events()[start:];assert actual==wanted,(label,actual,wanted)
    cases.append({'case':label,'events':actual,'result':'PASS'})


try:
    readfd,writefd=os.pipe()
    xvfb=os.environ.get('SHORTCUT_XVFB','Xvfb')
    p=subprocess.Popen([xvfb,'-displayfd',str(writefd),'-screen','0','800x600x24','-nolisten','tcp','-ac'],
        pass_fds=(writefd,),stdin=subprocess.DEVNULL,stdout=(proof/'xvfb.log').open('w'),stderr=subprocess.STDOUT)
    children.append(p);os.close(writefd)
    with os.fdopen(readfd) as pipe:
        sel=selectors.DefaultSelector();sel.register(pipe,selectors.EVENT_READ)
        assert sel.select(6);display=':'+pipe.readline().strip();sel.close()
    assert display!=os.environ.get('DISPLAY')
    # -displayfd Xvfb omits the PID file used by the existing wallpaper reader.
    # Create only this private server's missing lock; never replace another PID.
    lock=Path('/tmp/.X'+display[1:]+'-lock');server_pid=p.pid
    if not lock.exists():
        fd=os.open(lock,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
        with os.fdopen(fd,'w') as stream:stream.write(str(server_pid)+'\n')
        owned_lock=lock
    assert lock.read_text().strip()==str(server_pid)
    runtime=proof/'run';runtime.mkdir(mode=0o700);binpath=proof/'bin';binpath.mkdir(mode=0o700)
    env=dict(os.environ,DISPLAY=display,XAUTHORITY=str(proof/'unused'),XDG_RUNTIME_DIR=str(runtime),
             XDG_CONFIG_HOME=str(proof/'config'),XDG_STATE_HOME=str(proof/'state'),HOME=str(proof),
             PATH=str(binpath)+':'+os.environ['PATH'],FIXTURE_PROOF=str(proof))
    if os.environ.get('DISPLAY'):
        subprocess.run(['xkbcomp','-xkb',os.environ['DISPLAY'],str(proof/'live-map.xkb')],capture_output=True,check=True,timeout=6)
        cmd('xkbcomp',proof/'live-map.xkb',display)
    else:
        cmd('xmodmap','-e','keycode 201 = F23 XF86Assistant')
    shutil.copy2(REPO/'desired/host/zenbook/bin/zenbook-shortcut',binpath/'zenbook-shortcut')
    fixture=r'''#!/usr/bin/env python3
import json,os,subprocess,sys
from pathlib import Path
p=Path(os.environ['FIXTURE_PROOF']);name=Path(sys.argv[0]).name;args=sys.argv[1:]
state=p/'providers.json';data=json.loads(state.read_text())
def event(value):
 with (p/'events').open('a') as out:out.write(value+'\n')
def save():state.write_text(json.dumps(data))
if name=='notify-send':sys.exit(0)
if name=='xprop':
 if '_XROOTPMAP_ID' in args:
  print('_XROOTPMAP_ID(PIXMAP): pixmap id # 0x123\nESETROOT_PMAP_ID(PIXMAP): pixmap id # 0x123');sys.exit(0)
 os.execv('/usr/bin/xprop',['xprop',*args])
if name=='rfkill':
 print(json.dumps({'rfkilldevices':[dict(type='bluetooth',soft='unblocked' if data.get('bt') else 'blocked')]}));sys.exit(0)
if name=='systemctl':
 print('active' if data.get('ds' if '--user' in args else 'maria') else 'inactive');sys.exit(0)
if name=='alacritty':sys.exit(subprocess.run(args[1:]).returncode)
if name=='marker':event('existing:'+args[0]);sys.exit(0)
if name=='launch':
 if args==['kamera'] and (p/'delay-camera').exists():
  import time;time.sleep(.5)
 os.execv(str(p/'bin/zenbook-shortcut'),['zenbook-shortcut',*args])
if name=='pc':
 if not args:print('PC_MODE='+data.get('pc','ai'));sys.exit(0)
 assert args==['_toggle']
 data['pc']='off' if data.get('pc','ai')=='ai' else 'ai';save();event('pc:'+data['pc']);print('PC_SHORTCUT_MODE='+data['pc']);sys.exit(0)
domain=args[0] if name=='ai' else name
action=args[-1] if args and args[-1] in ('on','off') else None
if action:
 data[domain]=action=='on';save();event(domain+':'+action)
if name=='wp':
 root=Path(os.environ['XDG_RUNTIME_DIR'])/'arch-blueprint/wp';root.mkdir(parents=True,exist_ok=True)
 pid=Path('/tmp/.X'+os.environ['DISPLAY'][1:]+'-lock').read_text().strip()
 start=Path('/proc/'+pid+'/stat').read_text().rsplit(')',1)[1].split()[19]
 server=Path('/proc/sys/kernel/random/boot_id').read_text().strip()+':'+pid+':'+start
 f=root/'last.tsv';f.write_text('1\t'+('ON' if data.get(domain) else 'OFF')+'\t'+os.environ['DISPLAY']+'\t'+server+'\t0x123\n');f.chmod(0o600)
if name=='bt':print('Powered: '+('yes' if data.get(domain) else 'no'));sys.exit(0)
prefix={'kamera':'AI_CAMERA','bingkai':'AI_FRAMING','mata':'AI_EYE','mic':'AI_MIC','speaker':'AI_SPEAKER','teks':'AI_CAPTIONS','kbd':'KBD','malam':'MALAM'}.get(domain,domain.upper())
print(prefix+'='+('ON' if data.get(domain) else 'OFF'))
'''
    for name in ('ai','pc','wp','baca','hp','kbd','malam','fokus','bt','hotspot','maria','ds','notify-send','rfkill','systemctl','alacritty','xprop','marker','launch'):
        target=binpath/name;target.write_text(fixture);target.chmod(0o700)
    (proof/'providers.json').write_text('{}')
    cmd(binpath/'wp')
    tree=ET.parse(REPO/'desired/host/zenbook/openbox/rc.xml')
    ns={'o':'http://openbox.org/3.4/rc'}
    for command in tree.findall('.//o:command',ns):
        if command.text.startswith(('~/bin/zenbook-shortcut ', '/home/asyraf/bin/zenbook-shortcut ')):
            command.text=str(binpath/'launch')+' '+command.text.rsplit(' ',1)[1]
        else:
            command.text=str(binpath/'marker')+' '+('F7' if '/layar next' in command.text else 'old')
    rc=proof/'rc.xml';tree.write(rc,encoding='utf-8',xml_declaration=True)
    p=subprocess.Popen(['openbox','--sm-disable','--config-file',str(rc)],env=env,stdin=subprocess.DEVNULL,
        stdout=(proof/'openbox.log').open('w'),stderr=subprocess.STDOUT);children.append(p)
    wait(lambda:'WINDOW' in cmd('xprop','-root','_NET_SUPPORTING_WM_CHECK'))
    # The WM publishes its root window before finishing all passive key grabs.
    time.sleep(.2)
    def chord(letter):
        key('keydown','Super_L','Shift_L','201');key('key',letter);release()
    groups=[] if '--pc-only' in sys.argv else [('c',['kamera','bingkai','mata']),('a',['mic','speaker']),('t',['teks']),
                           ('w',['wp']),('b',['bt']),('r',['baca']),('g',['ds']),('h',['hp']),
                           ('j',['hotspot']),('m',['malam']),('s',['maria']),('k',['kbd']),('f',['fokus'])]
    for letter,domains in groups:
        for state in ('on','off'):
            expect('Copilot+'+letter.upper()+' '+state,lambda l=letter:chord(l),[d+':'+state for d in domains])
    def mode(right=False,hold=.08):
        superkey='Super_R' if right else 'Super_L'
        key('keydown',superkey);time.sleep(.10)
        key('keydown','Super_L','Shift_L','201');time.sleep(hold)
        key('keyup','201','Shift_L')
        if right:key('keyup','Super_L')
        wait(lambda:events() and events()[-1].startswith('pc:'));time.sleep(.20);release()
    expect('Super held FIRST + Copilot -> off',mode,['pc:off'])
    expect('Super held FIRST + Copilot -> ai',mode,['pc:ai'])
    expect('right Super held FIRST + Copilot -> off',lambda:mode(True),['pc:off'])
    expect('held Copilot repeat cannot toggle twice',lambda:mode(hold=.7),['pc:ai'])
    def alone():
        key('keydown','Super_L','Shift_L','201');time.sleep(.08);release();settle();key('key','Control_L+g')
    start=len(events());alone();assert events()[start:]==[];cases.append({'case':'Copilot alone never toggles PC','result':'PASS'})
    def consumed():
        key('keydown','Super_L');time.sleep(.10);key('keydown','Shift_L','201')
        key('key','c');key('keyup','201','Shift_L');time.sleep(.7);release()
    (proof/'delay-camera').touch()
    expect('slow feature handler + held Super cannot become late PC commit',consumed,['kamera:on','bingkai:on','mata:on'])
    (proof/'delay-camera').unlink()
    expect('existing Super+B',lambda:key('key','Super_L+b'),['existing:old'])
    if '--pc-only' not in sys.argv:
        expect('F7',lambda:key('key','F7'),['existing:F7'])
        expect('display-logo',lambda:key('key','XF86Display'),['existing:F7'])
    # Reserved V reports unavailable; the fake Tailscale provider does not exist.
    start=len(events());chord('v');time.sleep(.25);assert events()[start:]==[]
    cases.append({'case':'V reserved, no provider or Tailscale mutation','result':'PASS'})
    release();time.sleep(.2)
    result={'cases':cases,'count':len(cases),'display':'PRIVATE','real_feature_invocations':False,
            'host_input':False,'host_rc_changed':False,'limits':'synthetic XTest events; physical keyboard timing remains operator observation'}
    (proof/'result.json').write_text(json.dumps(result,indent=2)+'\n')
    print(json.dumps({'proof':str(proof),'count':len(cases),'result':'PASS'},indent=2))
finally:
    for child in reversed(children):
        if child.poll() is None:
            child.terminate()
            try:child.wait(timeout=3)
            except subprocess.TimeoutExpired:child.kill();child.wait(timeout=3)
    if owned_lock and owned_lock.exists() and owned_lock.read_text().strip()==str(server_pid):owned_lock.unlink()
