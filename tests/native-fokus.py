#!/usr/bin/env python3
"""Synthetic private Xvfb/Openbox proof; NEVER drives the operator's display.

Requires Xvfb, openbox, picom, xdotool, wmctrl, ImageMagick and native headers.
FOKUS_XVFB may point at an extracted native test binary (not an installed pkg).
"""
import importlib.util
import hashlib
import json
import os
from pathlib import Path
import selectors
import shutil
import signal
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
proof=Path(tempfile.mkdtemp(prefix='fokus-native-'))
proof.chmod(0o700)
children=[]
env=None

def wait_for(fn,timeout=6):
    end=time.monotonic()+timeout
    last=None
    while time.monotonic()<end:
        try:
            value=fn()
            if value: return value
        except (AssertionError,ValueError,FileNotFoundError,KeyError) as e: last=e
        time.sleep(.03)
    raise AssertionError(f'condition timed out: {last}')

def spawn(argv,**kw):
    p=subprocess.Popen(argv,env=env,stdin=subprocess.DEVNULL,**kw);children.append(p);return p

def cmd(*argv,ok=True):
    assert env and env['DISPLAY'] != os.environ.get('DISPLAY'), 'refuse operator display'
    r=subprocess.run(argv,env=env,stdin=subprocess.DEVNULL,capture_output=True,text=True,timeout=10)
    if ok and r.returncode: raise AssertionError((argv,r.stdout,r.stderr))
    return r

def snap():
    provider=['magick','import'] if shutil.which('magick') else ['import']
    r=subprocess.run(provider+['-silent','-window','root','-depth','8','rgb:-'],env=env,
                     stdin=subprocess.DEVNULL,capture_output=True,timeout=10)
    assert r.returncode==0,r.stderr
    assert len(r.stdout)==800*600*3,len(r.stdout)
    return r.stdout

def pixel(data,x,y): return tuple(data[(y*800+x)*3:(y*800+x)*3+3])

def process(pid):
    try:
        s=Path(f'/proc/{pid}/stat').read_text().rsplit(')',1)[1].split()
        return s[0] != 'Z'
    except FileNotFoundError:return False

def status(): return json.loads((state/'status.json').read_text())

def geometry(w):
    data=cmd('xdotool','getwindowgeometry','--shell',str(w)).stdout
    return {k:int(v) for k,v in (line.split('=',1) for line in data.splitlines())}

def activate(w):
    cmd('xdotool','windowactivate','--sync',str(w))
    wait_for(lambda: status()['active']==w)

results=[]
try:
    cc=['cc','-O2','-std=c11','-Wall','-Wextra','-Werror']
    fixture=proof/'fixture'
    subprocess.run(cc+[str(ROOT/'tests/fokus-fixture.c'),'-lX11','-o',str(fixture)],check=True)
    # Xvfb picks a free display; no TCP listener, no access to the live server.
    readfd,writefd=os.pipe()
    xvfb_log=(proof/'xvfb.log').open('w')
    xvfb=subprocess.Popen([os.environ.get('FOKUS_XVFB','Xvfb'),'-displayfd',str(writefd),
                           '-screen','0','800x600x24','-nolisten','tcp','-ac'],pass_fds=(writefd,),
                          stdin=subprocess.DEVNULL,stdout=xvfb_log,stderr=subprocess.STDOUT)
    children.append(xvfb);os.close(writefd)
    with os.fdopen(readfd) as pipe:
        select=selectors.DefaultSelector();select.register(pipe,selectors.EVENT_READ)
        assert select.select(8),'Xvfb did not allocate display'
        display=':'+pipe.readline().strip();select.close()
    assert display != os.environ.get('DISPLAY'), 'refuse operator display'
    runtime=proof/'runtime';runtime.mkdir(mode=0o700)
    config=proof/'config';config.mkdir()
    env=dict(os.environ,DISPLAY=display,XDG_RUNTIME_DIR=str(runtime),XDG_CONFIG_HOME=str(config),
             XAUTHORITY=str(proof/'unused-authority'))
    rc=proof/'rc.xml'
    rc.write_text('<openbox_config xmlns="http://openbox.org/3.4/rc"><focus><focusNew>yes</focusNew></focus></openbox_config>')
    ob=spawn(['openbox','--sm-disable','--config-file',str(rc)],stdout=(proof/'openbox.log').open('w'),stderr=subprocess.STDOUT)
    wait_for(lambda: 'WINDOW' in cmd('xprop','-root','_NET_SUPPORTING_WM_CHECK').stdout)
    client=spawn([str(fixture)],stdout=(proof/'fixture.log').open('w'),stderr=subprocess.STDOUT)
    wait_for(lambda: len((proof/'fixture.log').read_text().splitlines())>0)
    a,b=map(int,(proof/'fixture.log').read_text().splitlines()[0].split())
    # Materialize to a disposable bin; no canonical or live user payload writes.
    spec=importlib.util.spec_from_file_location('reconcile',ROOT/'desired/host/zenbook/fokus/reconcile.py')
    deploy=importlib.util.module_from_spec(spec);spec.loader.exec_module(deploy)
    deploy.BIN=proof/'bin';deploy.TARGETS=[deploy.BIN/'fokus',deploy.BIN/'.fokus/overlay',deploy.BIN/'.fokus/build.json']
    deploy.STATE=proof/'deploy';deploy.STATE.mkdir(mode=0o700)
    # Deployment's active-owner guard must inspect only the synthetic runtime.
    patcher=patch.dict(os.environ,XDG_RUNTIME_DIR=str(runtime));patcher.start()
    deploy.apply();deploy.verify()
    cli=str(deploy.BIN/'fokus')
    key=hashlib.sha256(display.encode()).hexdigest()[:12]
    state=runtime/'arch-blueprint'/f'fokus-{key}'
    assert 'FOKUS=OFF' in cmd(cli).stdout and not state.exists()
    cmd('xdotool','windowactivate','--sync',str(a))
    cmd('xdotool','windowmove',str(a),'40','60')
    baseline=snap()
    assert pixel(baseline,10,10)==(255,255,255)
    assert 'FOKUS=ON' in cmd(cli,'on').stdout
    wait_for(lambda: status()['active']==a)
    owner=json.loads((state/'owner.json').read_text());comp=status()['compositor_pid']
    assert comp>0
    def colors():
        data=snap();g=geometry(a)
        (proof/'debug-status.json').write_text(json.dumps(status())+'\n')
        (proof/'debug-geometry.json').write_text(json.dumps(g)+'\n')
        (proof/'debug.rgb').write_bytes(data)
        assert pixel(data,g['X']+40,g['Y']+50)==(255,255,255),pixel(data,g['X']+40,g['Y']+50)
        assert all(111<=v<=118 for v in pixel(data,10,10)),pixel(data,10,10)
        return data
    wait_for(colors)
    results.append('active pixel unchanged / outside 55% dim PASS')
    cmd(cli,'on');assert json.loads((state/'owner.json').read_text())['pid']==owner['pid']
    results.append('idempotent ON / one worker-compositor PASS')
    g=geometry(b)
    cmd('xdotool','mousemove',str(g['X']+70),str(g['Y']+80),'click','1')
    wait_for(lambda: status()['active']==b)
    wait_for(lambda: f'CLICK {b}' in (proof/'fixture.log').read_text())
    results.append('click passes through dim overlay / focus follows PASS')
    activate(a)
    cmd('xdotool','windowmove',str(a),'110','90');cmd('xdotool','windowsize',str(a),'320','210')
    def moved():
        data=snap();g=geometry(a)
        assert pixel(data,g['X']+40,g['Y']+60)==(255,255,255)
        assert all(111<=v<=118 for v in pixel(data,50,80)),pixel(data,50,80)
        return True
    wait_for(moved);results.append('move/resize old area dims, new active area clear PASS')
    cmd('wmctrl','-ir',str(a),'-b','add,fullscreen')
    wait_for(lambda: status()['active']==a and status()['rects']==[])
    results.append('fullscreen no dim over active window PASS')
    cmd('wmctrl','-ir',str(a),'-b','remove,fullscreen')
    wait_for(lambda: len(status()['rects'])>0)
    cmd(cli,'off');wait_for(lambda: not process(owner['pid']) and not process(comp))
    wait_for(lambda: pixel(snap(),10,10)==(255,255,255))
    results.append('OFF removes overlay and owned compositor / pixels restore PASS')
    # A compositor owned by another process must survive OFF.
    foreign_config=proof/'foreign-picom.conf'
    shutil.copyfile(state/'picom.conf',foreign_config)
    foreign=spawn(['picom','--config',str(foreign_config)],stdout=(proof/'foreign-picom.log').open('w'),stderr=subprocess.STDOUT)
    wait_for(lambda: int(cmd(str(fixture),'cm').stdout)>0)
    time.sleep(.1);assert foreign.poll() is None
    cmd(cli,'on');assert status()['compositor_pid']==0
    cmd(cli,'off');assert foreign.poll() is None
    results.append('foreign compositor survives ON/OFF PASS')
    # Loss of that compositor must remove overlays and report UNAVAILABLE.
    cmd(cli,'on');worker=json.loads((state/'owner.json').read_text())['pid']
    foreign.terminate();foreign.wait(timeout=4)
    wait_for(lambda: not process(worker))
    assert cmd(cli,ok=False).returncode!=0
    assert status()['phase']=='FAILED'
    cmd(cli,'off');wait_for(lambda: pixel(snap(),10,10)==(255,255,255))
    results.append('compositor loss -> overlay cleanup + UNAVAILABLE PASS')
    # Abrupt helper death must not orphan its own compositor.
    cmd(cli,'on');worker=json.loads((state/'owner.json').read_text())['pid'];comp=status()['compositor_pid']
    os.kill(worker,signal.SIGKILL)
    wait_for(lambda: not process(worker) and not process(comp))
    assert cmd(cli,ok=False).returncode!=0
    cmd(cli,'off');results.append('killed worker -> compositor parent-death cleanup PASS')
    # Verify deployment rollback preserves drift before touching any file.
    receipt=json.loads((deploy.STATE/'latest.json').read_text())
    deploy.TARGETS[0].write_text(deploy.TARGETS[0].read_text()+'\n# drift\n')
    try: deploy.rollback(receipt['backup'])
    except RuntimeError: pass
    else: raise AssertionError('rollback accepted live drift')
    shutil.copyfile(deploy.CLI,deploy.TARGETS[0]);deploy.TARGETS[0].chmod(0o755)
    deploy.rollback(receipt['backup']);assert not any(p.exists() for p in deploy.TARGETS)
    results.append('file apply/verify/rollback / drift refusal PASS')
    (proof/'proof.json').write_text(json.dumps(dict(results=results,display=display,xvfb_pid=xvfb.pid),indent=2)+'\n')
    print('\n'.join(results));print(f'PROOF={proof}')
finally:
    if env:
        cli=proof/'bin/fokus'
        if cli.exists():
            subprocess.run([str(cli),'off'],env=env,stdin=subprocess.DEVNULL,capture_output=True,timeout=5)
    for p in reversed(children):
        if p.poll() is None:
            p.terminate()
            try:p.wait(timeout=4)
            except subprocess.TimeoutExpired:p.kill();p.wait()
    if 'patcher' in globals(): patcher.stop()
