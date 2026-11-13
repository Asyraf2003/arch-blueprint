#!/usr/bin/env python3
"""Private Xvfb/PipeWire proof with public synthetic speech, NEVER live devices.

CAPTIONS_MODEL points to pinned model; CAPTIONS_SAMPLE to public JFK sample.
CAPTIONS_XVFB optionally selects a verified extracted native test binary.
Requires native whisper-cli, GTK3 introspection, PipeWire/Pulse/WirePlumber,
Xvfb/Openbox, xdotool, pactl and optional ImageMagick for private UI screenshot.
Run under dbus-run-session. No sample transcripts/audio are written by runtime.
"""
import hashlib
import json
import os
from pathlib import Path
import selectors
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import wave

sys.dont_write_bytecode=True
REPO=Path(__file__).resolve().parents[1]
SOURCE=REPO/'desired/host/zenbook/bin/zenbook-captions'
model=Path(os.environ['CAPTIONS_MODEL']).resolve()
sample=Path(os.environ['CAPTIONS_SAMPLE']).resolve()
proof=Path(tempfile.mkdtemp(prefix='captions-native-',dir='/var/tmp'));proof.chmod(0o700)
children=[];env=None;logs=[];results=[]

def wait(fn, timeout=10):
    deadline=time.monotonic()+timeout;last=None
    while time.monotonic()<deadline:
        try:
            result=fn()
            if result:return result
        except (AssertionError,FileNotFoundError,ValueError,KeyError,subprocess.SubprocessError) as exc:last=str(exc)
        time.sleep(.08)
    raise AssertionError('native condition timed out: '+str(last))

def spawn(argv,**kw):
    log=(proof/('process-'+str(len(children))+'.log')).open('w');logs.append(log)
    value=subprocess.Popen(argv,env=env,stdin=subprocess.DEVNULL,stdout=log,stderr=log,**kw)
    children.append(value);return value

def cmd(*argv,ok=True):
    assert env and env['DISPLAY']!=os.environ.get('DISPLAY'),'refuse live display'
    result=subprocess.run(argv,env=env,stdin=subprocess.DEVNULL,capture_output=True,text=True,timeout=20)
    if ok and result.returncode:
        snapshot=subprocess.run(['pw-dump'],env=env,capture_output=True,text=True,timeout=5)
        (proof/'failed-graph.json').write_text(snapshot.stdout)
        raise AssertionError((argv,result.stdout,result.stderr))
    return result

def record():return json.loads((runtime/'arch-blueprint/ai-teks/owner.json').read_text())
def graph():return json.loads(cmd('pw-dump').stdout)
def capture_present():return any(n.get('info',{}).get('props',{}).get('node.name')=='blueprint_live_captions' for n in graph())
def running(pid):
    try:return Path(f'/proc/{pid}/stat').read_text().rsplit(')',1)[1].split()[0]!='Z'
    except FileNotFoundError:return False

def defaults():
    return [cmd('pactl','get-default-sink').stdout,cmd('pactl','get-default-source').stdout,
            [{k:s[k] for k in ('name','volume','mute')} for s in json.loads(cmd('pactl','-f','json','list','sources').stdout)]]

try:
    r,w=os.pipe();log=(proof/'xvfb.log').open('w');logs.append(log)
    xvfb=subprocess.Popen([os.environ.get('CAPTIONS_XVFB','Xvfb'),'-displayfd',str(w),'-screen','0','1280x800x24','-nolisten','tcp','-ac'],pass_fds=(w,),stdin=subprocess.DEVNULL,stdout=log,stderr=log)
    children.append(xvfb);os.close(w)
    with os.fdopen(r) as pipe:
        poll=selectors.DefaultSelector();poll.register(pipe,selectors.EVENT_READ)
        assert poll.select(8),'private Xvfb startup';display=':'+pipe.readline().strip();poll.close()
    assert display!=os.environ.get('DISPLAY')
    runtime=proof/'runtime';runtime.mkdir(mode=0o700);config=proof/'config';config.mkdir()
    wp=config/'wireplumber/wireplumber.conf.d';wp.mkdir(parents=True)
    (wp/'10-isolated.conf').write_text('wireplumber.profiles = { main = { monitor.alsa = disabled monitor.bluez = disabled monitor.libcamera = disabled monitor.v4l2 = disabled monitor.bluez-midi = disabled } }')
    env=dict(os.environ,HOME=str(proof),DISPLAY=display,XDG_RUNTIME_DIR=str(runtime),PIPEWIRE_RUNTIME_DIR=str(runtime),
             XDG_CONFIG_HOME=str(config),XDG_STATE_HOME=str(proof/'state'),XDG_CACHE_HOME=str(proof/'cache'),
             PULSE_SERVER='unix:'+str(runtime/'pulse/native'),XAUTHORITY=str(proof/'unused-authority'),GSETTINGS_BACKEND='memory',NO_AT_BRIDGE='1',
             GIO_USE_VFS='local',DBUS_SYSTEM_BUS_ADDRESS='unix:path='+str(proof/'no-system-bus'))
    cmd('dbus-update-activation-environment','DISPLAY','XAUTHORITY','HOME','XDG_RUNTIME_DIR',
        'XDG_CONFIG_HOME','XDG_STATE_HOME','XDG_CACHE_HOME','DBUS_SYSTEM_BUS_ADDRESS','GIO_USE_VFS')
    for name in ('pipewire','pipewire-pulse','wireplumber'):spawn([name])
    wait(lambda:cmd('pactl','info',ok=False).returncode==0)
    for name in ('caption-a','caption-b','unrelated-mic'):
        cmd('pactl','load-module','module-null-sink','sink_name='+name)
    cmd('pactl','set-default-sink','caption-a');cmd('pactl','set-default-source','unrelated-mic.monitor')
    rc=proof/'rc.xml';rc.write_text('<openbox_config xmlns="http://openbox.org/3.4/rc"/>')
    spawn(['openbox','--sm-disable','--config-file',str(rc)])
    wait(lambda:'WINDOW' in cmd('xprop','-root','_NET_SUPPORTING_WM_CHECK').stdout)
    bindir=proof/'bin';bindir.mkdir();cli=bindir/'zenbook-captions';shutil.copyfile(SOURCE,cli);cli.chmod(0o755)
    assets=bindir/'.teks';assets.mkdir();shutil.copyfile(model,assets/model.name)
    initial=defaults()
    assert 'AI_CAPTIONS=OFF' in cmd(str(cli)).stdout and not capture_present()
    assert not (runtime/'arch-blueprint/ai-teks').exists();results.append('query OFF has no capture/state')
    assert 'AI_CAPTIONS=ON' in cmd(str(cli),'on').stdout
    first=record();pid=first['pid'];assert first['phase']=='READY';assert first['source'][0][0]=='caption-a'
    assert 'AI_CAPTIONS=ON' in cmd(str(cli),'on').stdout and record()['pid']==pid
    results.append('ON ready/native output monitor and idempotent')
    wait(lambda:cmd('xdotool','search','--name','^Live Captions$').stdout.strip())
    window=cmd('xdotool','search','--name','^Live Captions$').stdout.strip().splitlines()[0]
    cmd('magick','import','-silent','-window',window,str(proof/'caption-window.png'))
    # An ASR process must not appear after >4s silent capture.
    time.sleep(4.5)
    def asr_children():
        values=[]
        for item in Path('/proc').glob('[0-9]*'):
            try:
                fields=(item/'stat').read_text().rsplit(')',1)[1].split()
                if fields[1]==str(pid) and (item/'comm').read_text().strip()=='whisper-cli':values.append(int(item.name))
            except (FileNotFoundError,PermissionError):pass
        return values
    assert not asr_children();results.append('silent monitor skips ASR')
    playback=spawn(['ffmpeg','-nostdin','-v','error','-re','-stream_loop','-1','-i',str(sample),'-f','pulse','-device','caption-a','public-caption-fixture'])
    assert wait(asr_children,timeout=14);results.append('public speech starts bounded ASR child')
    time.sleep(2.5)
    cmd('magick','import','-silent','-window',window,str(proof/'speech-window.png'))
    assert defaults()==initial,'caption mutated defaults/gain/mute'
    cmd('pactl','set-default-sink','caption-b')
    wait(lambda:record().get('source',[['']])[0][0]=='caption-b',timeout=8)
    assert cmd('pactl','get-default-source').stdout==initial[1];results.append('output change follows sink; input unchanged')
    assert 'AI_CAPTIONS=OFF' in cmd(str(cli),'off').stdout
    assert not capture_present() and not running(pid)
    assert not cmd('xdotool','search','--name','^Live Captions$',ok=False).stdout.strip()
    assert not asr_children();results.append('OFF removes capture/ASR/window')
    assert 'AI_CAPTIONS=OFF' in cmd(str(cli),'off').stdout;results.append('repeated OFF')
    # Worker death cannot leave a capture or inference child behind.
    cmd(str(cli),'on');pid=record()['pid']
    spawn(['ffmpeg','-nostdin','-v','error','-re','-stream_loop','-1','-i',str(sample),'-f','pulse','-device','caption-b','public-crash-fixture'])
    inference=wait(asr_children,timeout=14)
    os.kill(pid,signal.SIGKILL)
    wait(lambda:all(not running(child) for child in inference))
    wait(lambda:not capture_present())
    assert cmd(str(cli),ok=False).returncode!=0
    assert cmd(str(cli),'on',ok=False).returncode!=0
    cmd(str(cli),'off');results.append('SIGKILL child cleanup; stale owner refused until OFF')
    # Close button/window manager path invokes normal cleanup.
    cmd(str(cli),'on');pid=record()['pid']
    window=cmd('xdotool','search','--name','^Live Captions$').stdout.strip().splitlines()[0]
    cmd('wmctrl','-ic',window)
    wait(lambda:not running(pid) and not capture_present())
    assert 'AI_CAPTIONS=OFF' in cmd(str(cli)).stdout;results.append('window close stops media')
    cmd(str(cli),'on','en');translation=record()
    assert translation['translate'] is True
    assert 'terjemahan Inggris' in cmd(str(cli)).stdout
    assert cmd(str(cli),'on',ok=False).returncode!=0
    assert record()['pid']==translation['pid']
    cmd(str(cli),'off');assert not capture_present()
    results.append('explicit English translation; mode conflict preserves worker; OFF cleanup')
    # Dictation shares the real ASR while selecting an input explicitly.
    # This remapped test source contains only the public speech fixture.
    cmd('pactl','load-module','module-remap-source','master=caption-b.monitor','source_name=voice-fixture')
    cmd('pactl','set-default-source','voice-fixture')
    voice_before=defaults()
    subprocess.run(['xclip','-selection','clipboard'],input=b'previous public fixture',env=env,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,check=True,timeout=5)
    spoken=subprocess.run([str(cli),'dikte','on'],env=env,capture_output=True,text=True,timeout=35)
    if spoken.returncode:
        (proof/'voice-failed-graph.json').write_text(cmd('pw-dump').stdout)
    assert spoken.returncode==0 and 'AI_DICTATION=COPIED' in spoken.stdout,(spoken.stdout,spoken.stderr)
    words=cmd('xclip','-selection','clipboard','-o').stdout.lower()
    assert any(w in words for w in ('fellow','country','americans','ask')),words
    assert defaults()==voice_before,'dictation changed native defaults/gain/mute'
    assert not any(n.get('info',{}).get('props',{}).get('node.name')=='blueprint_voice_typing' for n in graph())
    results.append('dictation real selected-source capture/ASR/clipboard; defaults and source levels unchanged')
    # Explicit cancellation cannot overwrite the previous clipboard.
    previous=words
    cancelled=subprocess.Popen([str(cli),'dikte','on'],env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
    try:
        assert select.select([cancelled.stdout],[],[],8)[0]
        assert 'LISTENING' in cancelled.stdout.readline()
        cancelled.send_signal(signal.SIGINT)
        out,err=cancelled.communicate(timeout=8)
        assert cancelled.returncode==130 and 'CANCELLED' in err,(out,err)
        assert cmd('xclip','-selection','clipboard','-o').stdout.lower()==previous
        assert not any(n.get('info',{}).get('props',{}).get('node.name')=='blueprint_voice_typing' for n in graph())
        results.append('dictation cancellation cleans capture and preserves clipboard')
    finally:
        if cancelled.poll() is None:cancelled.terminate();cancelled.wait(timeout=5)
        cancelled.stdout.close();cancelled.stderr.close()
    # The global shortcut must reach the real AI dispatcher and native ASR,
    # without taking focus or retaining the transcript in clipboard history.
    ai=bindir/'ai';shutil.copyfile(SOURCE.with_name('ai'),ai);ai.chmod(0o755)
    rc.write_text('<openbox_config xmlns="http://openbox.org/3.4/rc"><keyboard><keybind key="W-h"><action name="Execute"><command>'+str(ai)+' dikte toggle</command></action></keybind></keyboard></openbox_config>')
    cmd('openbox','--reconfigure');copyq=spawn(['copyq'])
    wait(lambda:cmd('copyq','eval','print(version())',ok=False).returncode==0)
    app=proof/'entry.py'
    app.write_text('''import gi,sys
gi.require_version('Gtk','3.0')
from gi.repository import Gtk,GLib
from pathlib import Path
w=Gtk.Window(title='Public dictation '+sys.argv[1]);e=Gtk.Entry();w.add(e);w.show_all();e.grab_focus()
GLib.timeout_add(50,lambda:(Path(sys.argv[2]).write_text(e.get_text()),True)[1]);Gtk.main()
''')
    typed=proof/'typed.txt';entry=spawn([sys.executable,str(app),'first',str(typed)])
    target=wait(lambda:cmd('xdotool','search','--onlyvisible','--name','^Public dictation first$').stdout.strip())
    cmd('xdotool','windowactivate','--sync',target)
    cmd('copyq','eval',"copy('text/plain','ORIGINAL PUBLIC','application/x-public-fixture',ByteArray('BINARY PUBLIC'))")
    history=cmd('copyq','size').stdout
    # Stationary public noise previously made Whisper hallucinate words.
    # Test the real speech gate before accepting keyboard delivery.
    import random,array
    noise=proof/'public-noise.wav';rng=random.Random(1934)
    with wave.open(str(noise),'wb') as out:
        out.setnchannels(1);out.setsampwidth(2);out.setframerate(16000)
        out.writeframes(array.array('h',(rng.randint(-420,420) for _ in range(16000*16))).tobytes())
    paused=[p for p in children if getattr(p,'args',[])[:1]==['ffmpeg'] and p.poll() is None]
    for p in paused:p.send_signal(signal.SIGSTOP)
    time.sleep(2.5)  # Drain buffered public speech after default-sink stream moves.
    voice_path=runtime/'arch-blueprint/ai-voice/owner.json'
    voice=lambda:json.loads(voice_path.read_text())
    cmd('xdotool','key','super+h');wait(lambda:voice().get('phase')=='READY')
    player=spawn(['pw-play','--target','caption-b',str(noise)])
    assert player.wait(timeout=20)==0
    cmd('xdotool','key','super+h');wait(lambda:voice().get('phase')=='STOPPED',timeout=10)
    assert typed.read_text()=='','stationary noise typed hallucinated words'
    assert voice().get('utterances',0)==0
    for p in paused:p.send_signal(signal.SIGCONT)
    results.append('native stationary noise produces no typed words; real speech gate blocks Whisper hallucination')
    voice_path=runtime/'arch-blueprint/ai-voice/owner.json'
    voice=lambda:json.loads(voice_path.read_text())
    voice_nodes=lambda:any(n.get('info',{}).get('props',{}).get('node.name')=='blueprint_voice_typing' for n in graph())
    cmd('xdotool','key','super+h');wait(lambda:voice().get('phase')=='READY')
    assert cmd('xdotool','getactivewindow').stdout.strip()==target,'voice UI stole focus'
    def recognized():
        if voice().get('phase')=='UNAVAILABLE':raise RuntimeError(voice())
        return typed.is_file() and any(w in typed.read_text().lower() for w in ('fellow','country','americans','ask'))
    wait(recognized,timeout=32)
    cmd('xdotool','key','super+h');wait(lambda:voice().get('phase')=='STOPPED',timeout=20)
    wait(lambda:not voice_nodes())
    assert defaults()==voice_before
    assert cmd('copyq','clipboard').stdout.strip()=='ORIGINAL PUBLIC'
    assert cmd('copyq','clipboard','application/x-public-fixture').stdout.strip()=='BINARY PUBLIC'
    assert cmd('copyq','size').stdout==history,'dictation leaked into clipboard history'
    results.append('real Win+H dispatcher/ASR types into focused GTK entry; focus/defaults/MIME clipboard/history preserved')
    before=typed.read_text();cmd('xdotool','key','super+h');wait(lambda:voice().get('phase')=='READY')
    cmd('xdotool','key','Escape');wait(lambda:voice().get('phase')=='STOPPED')
    wait(lambda:not voice_nodes());assert typed.read_text()==before
    from Xlib import X,XK,display,error
    connection=display.Display(env['DISPLAY']);catch=error.CatchError(error.BadAccess)
    key=connection.keysym_to_keycode(XK.string_to_keysym('Escape'))
    connection.screen().root.grab_key(key,X.AnyModifier,False,X.GrabModeAsync,X.GrabModeAsync,onerror=catch);connection.sync()
    assert not catch.get_error(),'Escape remains grabbed after dictation OFF'
    connection.close();results.append('global Escape cancels without typing; native keyboard grab released')
    cmd('xdotool','key','super+h');wait(lambda:voice().get('phase')=='READY')
    other_text=proof/'other.txt';other=spawn([sys.executable,str(app),'other',str(other_text)])
    other_window=wait(lambda:cmd('xdotool','search','--onlyvisible','--name','^Public dictation other$').stdout.strip())
    cmd('xdotool','windowactivate','--sync',other_window)
    wait(lambda:voice().get('phase')=='UNAVAILABLE',timeout=10);wait(lambda:not voice_nodes())
    assert other_text.read_text()=='';cmd(str(cli),'dikte','off')
    results.append('focus change cancels capture/ASR and never types into another application')
    other.terminate();other.wait(timeout=5);cmd('xdotool','windowactivate','--sync',target)
    cmd('xdotool','key','super+h');wait(lambda:voice().get('phase')=='READY');voice_pid=voice()['pid']
    os.kill(voice_pid,signal.SIGKILL);wait(lambda:not voice_nodes());cmd(str(cli),'dikte','off')
    assert cmd('copyq','clipboard').stdout.strip()=='ORIGINAL PUBLIC'
    assert cmd('copyq','clipboard','application/x-public-fixture').stdout.strip()=='BINARY PUBLIC'
    results.append('dictation worker SIGKILL leaves no microphone capture; clipboard retained')
    entry.terminate();entry.wait(timeout=5)
    cmd('pactl','set-default-source',initial[1].strip())
    # X-server loss must also close capture, even if GTK exits before saving state.
    cmd(str(cli),'on');pid=record()['pid'];inference=wait(asr_children,timeout=14)
    xvfb.terminate();xvfb.wait(timeout=5)
    wait(lambda:not running(pid) and not capture_present())
    wait(lambda:all(not running(child) for child in inference))
    assert cmd(str(cli),ok=False).returncode!=0
    cmd(str(cli),'off');results.append('X-session exit leaves no media child; stale state recoverable')
    (proof/'summary.json').write_text(json.dumps({'results':results,'passed':True},indent=2))
    print(json.dumps({'proof':str(proof),'passed':True,'results':results},indent=2))
finally:
    print('PRIVATE_CAPTION_PROOF='+str(proof))
    for p in reversed(children):
        if p.poll() is None:p.terminate()
    for p in reversed(children):
        try:p.wait(timeout=3)
        except subprocess.TimeoutExpired:p.kill();p.wait()
    for log in logs:log.close()
