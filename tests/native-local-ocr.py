#!/usr/bin/env python3
"""Real OCR/clipboard + region-cancel proof on private Xvfb and D-Bus only.

Requires native text2image/font, Tesseract eng+ind, xclip, screenshots, xdotool.
OCR_XVFB can point to an extracted native test binary. No operator screen read.
"""
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tempfile
import time

SOURCE=Path(__file__).resolve().parents[1]/'desired/host/zenbook/bin/ocr'
if sys.argv[1:]!=['--private']:
    with tempfile.TemporaryDirectory(prefix='ocr-native-') as temporary:
        root=Path(temporary)
        env=dict(os.environ,HOME=str(root/'home'),XDG_CONFIG_HOME=str(root/'config'),
                 XDG_CACHE_HOME=str(root/'cache'),XDG_RUNTIME_DIR=str(root/'run'),OCR_NATIVE_ROOT=str(root),
                 GIO_USE_VFS='local',NO_AT_BRIDGE='1')
        for name in ('home','config','cache','run'):(root/name).mkdir(mode=0o700)
        sys.exit(subprocess.run(['dbus-run-session','--',sys.executable,'-B',__file__,'--private'],env=env).returncode)

root=Path(os.environ['OCR_NATIVE_ROOT']);env=dict(os.environ);checks=[]
binary=os.environ.get('OCR_XVFB') or shutil.which('Xvfb')
if not binary:raise SystemExit('UNAVAILABLE: private Xvfb test provider missing')
x=subprocess.Popen([binary,'-displayfd','1','-screen','0','1200x800x24','-noreset','-nolisten','tcp'],
                   stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,env=env)
def command(*argv,**kw):
    value=subprocess.run(argv,env=env,cwd=root,capture_output=True,timeout=15,**kw)
    assert value.returncode==0,(argv,value.stderr.decode(errors='replace'))
    return value.stdout
def clip(text=None):
    if text is None:return command('xclip','-selection','clipboard','-out').decode()
    result=subprocess.run(['xclip','-selection','clipboard','-in'],input=text.encode(),env=env,
                          stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,timeout=3)
    assert result.returncode==0
def ocr(*args):
    return subprocess.run([sys.executable,'-B',str(SOURCE),*map(str,args)],env=env,
                          capture_output=True,text=True,timeout=40)
try:
    assert select.select([x.stdout],[],[],5)[0],'Xvfb not ready'
    env['DISPLAY']=':'+x.stdout.readline().strip()
    if os.environ.get('OCR_ABSTRACT_ONLY')=='1':
        owned_socket=Path('/tmp/.X11-unix/X'+env['DISPLAY'][1:])
        assert owned_socket.is_socket()
        owned_socket.unlink()  # Only the new private fixture, never the host socket.
        command('xset','q')
        checks.append('native private X remains reachable with only abstract socket')
    command(sys.executable,'-B',str(SOURCE.parent.parent/'ocr/reconcile.py'),'apply')
    clip('previous selection')
    result=ocr();assert result.returncode==0 and 'OCR=READY' in result.stdout,result.stderr
    assert clip()=='previous selection';checks.append('native query does not change clipboard')
    expected='Selamat pagi Indonesia\nArch Linux 12345'
    text=root/'public.txt';text.write_text(expected+'\n')
    command('text2image','--text='+str(text),'--outputbase='+str(root/'public'),
            '--font=DejaVu Sans','--ptsize=28','--resolution=150','--xsize=1100','--ysize=400','--margin=40')
    image=root/'public.tif';before=image.read_bytes()
    started=time.monotonic();result=ocr(image);elapsed=time.monotonic()-started
    assert result.returncode==0 and 'OCR=COPIED' in result.stdout,result.stderr
    actual=clip();assert ' '.join(actual.split())==' '.join(expected.split()),repr(actual)
    assert image.read_bytes()==before;checks.append('native bilingual text copied exactly; input unchanged')
    clip('previous selection')
    blank=root/'blank.pgm';blank.write_bytes(b'P5\n600 200\n255\n'+b'\xff'*120000)
    result=ocr(blank);assert result.returncode!=0 and 'tidak ada tulisan' in result.stderr,result.stderr
    assert clip()=='previous selection';checks.append('native blank image preserves clipboard')
    bad=root/'bad.png';bad.write_bytes(b'not an image')
    result=ocr(bad);assert result.returncode!=0 and 'UNAVAILABLE' in result.stderr,result.stderr
    assert clip()=='previous selection';checks.append('native invalid image preserves clipboard')
    process=subprocess.Popen([sys.executable,'-B',str(SOURCE),'layar'],env=env,
                             stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    try:
        time.sleep(1)
        command('xdotool','key','Escape')
        out,err=process.communicate(timeout=8)
        assert process.returncode==130 and 'OCR=CANCELLED' in out,(process.returncode,out,err)
        assert clip()=='previous selection'
        assert not list(Path(env['XDG_RUNTIME_DIR']).glob('blueprint-ocr-*'))
        checks.append('native region Escape cancels/cleans without clipboard changes')
    finally:
        if process.poll() is None:process.terminate();process.wait(timeout=5)
    # Real region path captures only our explicit public fixture window.
    ui='''import gi,sys
gi.require_version('Gtk','3.0')
from gi.repository import Gtk
w=Gtk.Window(title='Public OCR fixture');w.set_decorated(False);w.move(0,0)
w.add(Gtk.Image.new_from_file(sys.argv[1]));w.show_all();Gtk.main()
'''
    fixture=subprocess.Popen([sys.executable,'-c',ui,str(image)],env=env,
                             stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
    try:
        deadline=time.monotonic()+5
        while True:
            found=subprocess.run(['xdotool','search','--onlyvisible','--name','^Public OCR fixture$'],
                                 env=env,capture_output=True,text=True,timeout=2)
            if found.returncode==0:break
            assert fixture.poll() is None and time.monotonic()<deadline,'public fixture not visible'
            time.sleep(.1)
        process=subprocess.Popen([sys.executable,'-B',str(SOURCE),'layar'],env=env,
                                 stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        try:
            time.sleep(.7)
            command('xdotool','mousemove','5','5','mousedown','1','mousemove','1100','390','mouseup','1')
            out,err=process.communicate(timeout=35)
            assert process.returncode==0 and 'OCR=COPIED' in out,(process.returncode,out,err)
            assert ' '.join(clip().split())==' '.join(expected.split()),repr(clip())
            assert not list(Path(env['XDG_RUNTIME_DIR']).glob('blueprint-ocr-*'))
            checks.append('native selected public-screen region copied exactly and image cleaned')
        finally:
            if process.poll() is None:process.terminate();process.wait(timeout=5)
    finally:fixture.terminate();fixture.wait(timeout=5)
    print(json.dumps(dict(result='PASS',operator_screen_access=False,checks=checks,
                          public_sample_seconds=round(elapsed,3)),indent=2))
finally:
    x.terminate();x.wait(timeout=5);x.stdout.close()
