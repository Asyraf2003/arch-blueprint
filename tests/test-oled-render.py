#!/usr/bin/env python3
"""Native isolated Xvfb/Picom pixel proof; never connects to the operator display."""
import array
import json
import os
import runpy
import shutil
import sys
import tempfile
from pathlib import Path
import subprocess
import time

repo=Path(__file__).resolve().parents[1]
xvfb=os.environ.get('OLED_TEST_XVFB') or shutil.which('Xvfb')
if not xvfb or not shutil.which('picom') or not Path('/usr/include/picom/backend.h').is_file():
    print('SKIP: native Picom13 headers and Xvfb are required for isolated render proof')
    raise SystemExit(0)
if sys.argv[1:] != ['--isolated']:
    raise SystemExit(subprocess.run(['dbus-run-session','--',sys.executable,'-B',str(Path(__file__).resolve()),'--isolated'],timeout=45).returncode)
workspace=tempfile.TemporaryDirectory(prefix='oled-render-proof-')
base=Path(workspace.name)
deploy=runpy.run_path(str(repo/'pilot/oled-shift.py'))
deploy['build_plugin']()
plugin=deploy['plugin_source']()
subprocess.run(['/usr/bin/cc','-Wall','-Wextra','-Werror','-O2',str(repo/'tests/oled-render-scene.c'),'-o',str(base/'render-scene'),'-lX11','-lXcomposite'],check=True)
processes=[]
results=[]
log=(base/'picom-isolated.log').open('w')
try:
    x=subprocess.Popen([xvfb,'-displayfd','1','-nolisten','tcp','-screen','0','320x200x24','-noreset','-ac'],stdout=subprocess.PIPE,stderr=log,text=True)
    processes.append(x)
    number=x.stdout.readline().strip()
    assert number.isdigit(), 'Xvfb failed'
    offset=base/'prototype-offset'
    offset.write_text('1 0 0\n');offset.chmod(0o600)
    env=dict(os.environ,DISPLAY=':'+number, BP_OLED_OFFSET_FILE=str(offset), BP_OLED_ACK_FILE=str(base/'ack.json'))
    scene=subprocess.Popen([str(base/'render-scene')],stdout=subprocess.PIPE,stderr=log,text=True,env=env)
    processes.append(scene)
    assert scene.stdout.readline().strip()=='READY'
    picom=subprocess.Popen(['picom','--config=/dev/null','--backend=xrender','--vsync','--no-use-damage','--dbus','--plugins='+str(plugin)],env=env,stdout=log,stderr=log)
    processes.append(picom)
    service='com.github.chjj.compton._'+number
    def repaint():
        return subprocess.run(['busctl','--address='+env['DBUS_SESSION_BUS_ADDRESS'],'call',service,'/com/github/chjj/compton','com.github.chjj.compton','repaint'],capture_output=True,timeout=3)
    for _ in range(50):
        if picom.poll() is not None: raise RuntimeError('picom exited')
        if repaint().returncode==0: break
        time.sleep(.05)
    else: raise RuntimeError('picom not ready')
    time.sleep(.3)
    def capture():
        r=subprocess.run([str(base/'render-scene'),'capture'],env=env,capture_output=True,timeout=3,check=True)
        pixels=array.array('L');pixels.frombytes(r.stdout)
        assert len(pixels)==320*200
        return pixels
    baseline=capture()
    nonzero=sum(v!=0 for v in baseline)
    assert nonzero==320*200, ('scene baseline',nonzero)
    for serial,(dx,dy) in enumerate([(1,0),(1,1),(0,1),(-1,1),(-1,0),(-1,-1),(0,-1),(1,-1),(0,0)],2):
        offset.write_text(f'{serial} {dx} {dy}\n')
        assert repaint().returncode==0
        time.sleep(.16)
        actual=capture()
        ack=json.loads((base/'ack.json').read_text())
        assert ack['serial']==serial and ack['offset']==[dx,dy]
        different=0
        for y in range(200):
            for x in range(320):
                sx,sy=x-dx,y-dy
                expected=baseline[sy*320+sx] if 0<=sx<320 and 0<=sy<200 else 0
                different+=actual[y*320+x]!=expected
        results.append(dict(offset=[dx,dy],mismatched_pixels=different))
        assert different==0,results[-1]
    output=dict(pass_all=True,display=env['DISPLAY'],positions=results,host_display_touched=False,picom_api='0.1',backend_api='2.0',backend='xrender',readback='XGetImage isolated compositor overlay')
    output['plugin_sha256']=__import__('hashlib').sha256(plugin.read_bytes()).hexdigest()
    if os.environ.get('OLED_RENDER_REPORT'):
        Path(os.environ['OLED_RENDER_REPORT']).write_text(json.dumps(output,indent=2)+'\n')
    print(json.dumps(output,indent=2))
finally:
    for process in reversed(processes):
        if process.poll() is None:
            process.terminate()
            try:process.wait(timeout=3)
            except subprocess.TimeoutExpired:process.kill();process.wait(timeout=3)
    log.close()
    workspace.cleanup()
