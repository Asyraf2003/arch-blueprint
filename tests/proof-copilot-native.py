#!/usr/bin/env python3
"""Real X11/Openbox routing with synthetic firmware chords on a private display."""
import argparse
import ctypes as C
import json
import os
from pathlib import Path
import runpy
import select
import shlex
import shutil
import subprocess
import tempfile
import time
import xml.etree.ElementTree as ET

ROOT=Path(__file__).resolve().parents[1]
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--output',type=Path)
args=parser.parse_args()
for name in ('Xvfb','openbox','setxkbmap','xmodmap','xprop'):
    if not shutil.which(name):raise SystemExit('Required native test provider: '+name)
temp=Path(tempfile.mkdtemp(prefix='blueprint-copilot-proof-'))
children=[];success=False;keys=None
original_env=dict(os.environ)

def spawn(command,name,env=None,**kwargs):
    log=(temp/name).open('w')
    process=subprocess.Popen(command,env=env,stderr=log,stdout=kwargs.pop('stdout',log),**kwargs)
    log.close();children.append(process);return process

def wait(check,description,timeout=6):
    end=time.monotonic()+timeout
    while time.monotonic()<end:
        if check():return
        time.sleep(.02)
    raise RuntimeError('Timed out: '+description)

try:
    x=spawn(['Xvfb','-displayfd','1','-screen','0','1024x768x24','-nolisten','tcp','-ac'],'xvfb.log',stdout=subprocess.PIPE,text=True)
    if not select.select([x.stdout],[],[],5)[0]:raise RuntimeError('private X server did not start')
    display=':'+x.stdout.readline().strip()
    home=temp/'home';binary=home/'bin';binary.mkdir(parents=True)
    runtime=temp/'runtime';runtime.mkdir(mode=0o700)
    events=temp/'events.jsonl';events.touch()
    env=dict(original_env,HOME=str(home),DISPLAY=display,XAUTHORITY=str(temp/'none'),
             XDG_RUNTIME_DIR=str(runtime),XDG_CONFIG_HOME=str(home/'.config'),
             XDG_CACHE_HOME=str(home/'.cache'),PATH=str(binary)+':'+original_env['PATH'],
             DBUS_SESSION_BUS_ADDRESS='unix:path='+str(temp/'no-bus'),COPILOT_PROOF_EVENTS=str(events))
    os.environ.update(env)
    recorder=temp/'record.py'
    recorder.write_text('import json,os,sys\nwith open(os.environ["COPILOT_PROOF_EVENTS"],"a") as f:f.write(json.dumps(sys.argv[1:])+"\\n")\n')
    (binary/'pc').write_text('#!/usr/bin/python3\nimport os\nwith open(os.environ["COPILOT_PROOF_EVENTS"],"a") as f:f.write(\'["pc"]\\n\')\nprint("PC_SHORTCUT_MODE=off")\n')
    (binary/'alacritty').write_text('#!/usr/bin/python3\nimport os,sys\nassert \'window.startup_mode="Fullscreen"\' in sys.argv, sys.argv\nwith open(os.environ["COPILOT_PROOF_EVENTS"],"a") as f:f.write(\'["launcher"]\\n\')\n')
    (binary/'zenbook-shortcut').write_text('#!/usr/bin/python3\nimport subprocess,sys\nassert sys.argv[1]=="_exec", sys.argv\nraise SystemExit(subprocess.run(sys.argv[2:]).returncode)\n')
    (binary/'notify-send').write_text('#!/bin/sh\nexit 0\n')
    (binary/'ai-launcher').write_text('#!/bin/sh\nexit 0\n')
    for p in binary.iterdir():p.chmod(0o755)
    tree=ET.parse(ROOT/'desired/host/zenbook/openbox/rc.xml');ns={'o':'http://openbox.org/3.4/rc'}
    keyboard=tree.getroot().find('o:keyboard',ns);letters=[]
    for binding in list(keyboard):
        if binding.tag.rsplit('}',1)[-1]!='keybind':continue
        key=binding.get('key','')
        if 'Mod3' in key:
            label=key.rsplit('-',1)[-1];letters.append(label)
        elif key=='W-b':label='super-b'
        else:keyboard.remove(binding);continue
        command=binding.find('o:action/o:command',ns)
        command.text=shlex.join(['/usr/bin/python3',str(recorder),label])
    ET.register_namespace('',ns['o'])
    config=temp/'rc.xml';tree.write(config,encoding='unicode')
    wm=spawn(['openbox','--sm-disable','--config-file',str(config)],'openbox.log',env)
    control=runpy.run_path(str(ROOT/'desired/host/zenbook/bin/copilot-mode-watch'))
    keys=control['XKeys']()
    watcher=spawn(['/usr/bin/python3','-B',str(ROOT/'desired/host/zenbook/bin/copilot-mode-watch')],'watcher.log',env)
    wait(lambda:keys.mapping()[0],'initial Copilot mapping')
    def wm_ready():
        result=subprocess.run(['xprop','-root','_NET_SUPPORTING_WM_CHECK'],env=env,capture_output=True,text=True)
        return 'window id #' in result.stdout
    wait(wm_ready,'Openbox key grabs')
    time.sleep(.2)
    (temp/'keymap.txt').write_text(subprocess.check_output(['xmodmap','-pm'],env=env,text=True))
    xt=C.CDLL('libXtst.so.6');xt.XTestFakeKeyEvent.argtypes=[C.c_void_p,C.c_uint,C.c_int,C.c_ulong]
    keys.lib.XKeysymToKeycode.argtypes=[C.c_void_p,C.c_ulong];keys.lib.XKeysymToKeycode.restype=C.c_ubyte
    keys.lib.XSync.argtypes=[C.c_void_p,C.c_int]
    keys.lib.XDefaultRootWindow.argtypes=[C.c_void_p];keys.lib.XDefaultRootWindow.restype=C.c_ulong
    keys.lib.XQueryPointer.argtypes=[C.c_void_p,C.c_ulong,C.POINTER(C.c_ulong),C.POINTER(C.c_ulong),C.POINTER(C.c_int),C.POINTER(C.c_int),C.POINTER(C.c_int),C.POINTER(C.c_int),C.POINTER(C.c_uint)]
    def keycode(symbol):return keys.lib.XKeysymToKeycode(keys.handle,keys.lib.XStringToKeysym(symbol.encode()))
    def event(code,down):
        xt.XTestFakeKeyEvent(keys.handle,code,int(down),0);keys.lib.XSync(keys.handle,False);time.sleep(.025)
    def rows():return [json.loads(v) for v in events.read_text().splitlines()]
    expected=[]
    def chord(letter):
        for code in (50,133,201):event(code,True)
        window=C.c_ulong();child=C.c_ulong();coordinate=C.c_int();mask=C.c_uint()
        keys.lib.XQueryPointer(keys.handle,keys.lib.XDefaultRootWindow(keys.handle),C.byref(window),C.byref(child),*[C.byref(coordinate)]*4,C.byref(mask))
        with (temp/'modifier-states.txt').open('a') as out:out.write(letter+' '+hex(mask.value)+'\n')
        assert mask.value == 0x61, ('firmware Shift/Super/Copilot modifier state',hex(mask.value))
        event(keycode(letter),True);event(keycode(letter),False)
        for code in (201,133,50):event(code,False)
    event(133,True);event(keycode('b'),True);event(keycode('b'),False);event(133,False)
    expected.append(['super-b']);wait(lambda:len(rows())>=len(expected),'baseline Super binding')
    for cycle in range(3):
        if cycle:
            if cycle==2:event(133,True)
            subprocess.run(['setxkbmap','-layout','us','-option',''],env=env,check=True,capture_output=True)
            if cycle==2:
                time.sleep(.1)
                assert not keys.mapping()[0], 'repair must wait for held modifiers'
                event(133,False)
            wait(lambda:keys.mapping()[0],'automatic repair after setxkbmap')
            time.sleep(.15)
        for letter in letters:
            chord(letter);expected.append([letter])
            wait(lambda:len(rows())>=len(expected),'Copilot + '+letter)
        event(133,True);event(keycode('b'),True);event(keycode('b'),False);event(133,False)
        expected.append(['super-b'])
        wait(lambda:len(rows())>=len(expected),'ordinary Super binding')
    assert rows()==expected,(rows(),expected)
    # A plain Copilot and Super+Copilot each produce exactly one action.
    for code in (50,133,201):event(code,True)
    for code in (201,133,50):event(code,False)
    expected.append(['launcher']);wait(lambda:len(rows())>=len(expected),'Copilot tap')
    event(133,True);time.sleep(.08);event(50,True);event(201,True)
    event(201,False);event(50,False);event(133,False)
    expected.append(['pc']);wait(lambda:len(rows())>=len(expected),'Super + Copilot')
    time.sleep(.15);assert rows()==expected,(rows(),expected)
    assert watcher.poll() is None and wm.poll() is None
    proof=dict(result='PASS',copilot_letters=letters,cycles=3,layout_resets=2,
               native_events=len(expected),super_binding_preserved=True,
               copilot_tap_once=True,super_copilot_once=True,
               held_modifier_repair_deferred=True,
               private_display=True,real_features_toggled=False)
    if args.output:args.output.write_text(json.dumps(proof,indent=2)+'\n')
    print(json.dumps(proof));success=True
finally:
    if not success:
        for name in ('watcher.log','openbox.log','xvfb.log'):
            path=temp/name
            if path.exists():print(name+':\n'+path.read_text()[-3000:],flush=True)
    if keys:keys.close()
    for process in reversed(children):
        if process.poll() is None:
            process.terminate()
            try:process.wait(timeout=3)
            except subprocess.TimeoutExpired:process.kill();process.wait()
    if success:shutil.rmtree(temp)
    else:print('Native failure logs: '+str(temp))
