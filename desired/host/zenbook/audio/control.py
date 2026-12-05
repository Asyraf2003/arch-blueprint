#!/usr/bin/env python3
"""Native EasyEffects adapter: presets, routing and AI conversation features."""
import configparser
import copy
import fcntl
import json
import os
from pathlib import Path
import re
import signal
import socket
import stat
import struct
import subprocess
import sys
import tempfile
import time

HERE=Path(__file__).resolve().parent
HOME=Path.home()
CONFIG=Path(os.environ.get('XDG_CONFIG_HOME',HOME/'.config'))
DATA=Path(os.environ.get('XDG_DATA_HOME',HOME/'.local/share'))/'easyeffects'
RUNTIME=Path(os.environ.get('XDG_RUNTIME_DIR','/nonexistent'))
POLICY=CONFIG/'arch-blueprint/audio-settings.json'
UNIT='blueprint-easyeffects.service'
EXECUTABLE=Path('/usr/bin/easyeffects')
SINK='alsa_output.pci-0000_63_00.6.analog-stereo'
DEFAULT={'mode':'on','spatial':True,'mic':False,'received':False}

class Unavailable(RuntimeError):pass

def command(*args):
    r=subprocess.run(list(map(str,args)),text=True,capture_output=True,timeout=15)
    if r.returncode:raise Unavailable((r.stderr or r.stdout or 'provider failed').strip()[-700:])
    return r.stdout.strip()

def safe(path,canonical=None):
    if any(p.is_symlink() for p in path.parents):raise Unavailable('parent link refused: '+str(path))
    if path.is_symlink() and (canonical is None or path.resolve()!=canonical.resolve()):
        raise Unavailable('foreign link refused: '+str(path))
    if path.exists() and path.stat().st_uid!=os.getuid():raise Unavailable('foreign owner: '+str(path))
    if path.exists() and not path.is_file():raise Unavailable('non-regular configuration: '+str(path))

def atomic(path,text):
    safe(path)
    path.parent.mkdir(parents=True,exist_ok=True)
    fd,tmp=tempfile.mkstemp(prefix='.'+path.name+'.',dir=path.parent)
    try:
        with os.fdopen(fd,'w') as out:out.write(text)
        os.chmod(tmp,0o600);os.replace(tmp,path)
    finally:Path(tmp).unlink(missing_ok=True)

def policy():
    safe(POLICY,HERE/'audio-settings.json')
    value=json.loads(POLICY.read_text()) if POLICY.exists() else dict(DEFAULT)
    if set(value)!=set(DEFAULT) or value['mode'] not in ('on','flat') or any(
            type(value[k]) is not bool for k in ('spatial','mic','received')):
        raise Unavailable('audio settings invalid; configuration left unchanged')
    return value

def save(value):
    safe(POLICY,HERE/'audio-settings.json')
    path=POLICY.resolve() if POLICY.is_symlink() else POLICY
    atomic(path,json.dumps(value,indent=2)+'\n')
    if path==HERE/'audio-settings.json':path.chmod(0o644)

def service_active():
    return subprocess.run(['systemctl','--user','is-active','--quiet',UNIT],
                          capture_output=True,timeout=5).returncode==0

def running_previous_binary():
    pid=command('systemctl','--user','show',UNIT,'--property=MainPID','--value')
    if not pid.isdecimal() or int(pid)==0:
        return False
    try:
        executable=Path('/proc',pid,'exe')
        return os.readlink(executable)==str(EXECUTABLE)+' (deleted)'
    except FileNotFoundError:
        return False

def request(message,reply=True):
    path=RUNTIME/'EasyEffectsServer'
    if not path.exists() or not stat.S_ISSOCK(path.stat().st_mode) or path.stat().st_uid!=os.getuid():
        raise Unavailable('EasyEffects local server is not available')
    with socket.socket(socket.AF_UNIX,socket.SOCK_STREAM) as conn:
        conn.settimeout(3);conn.connect(str(path))
        pid,uid,gid=struct.unpack('3i',conn.getsockopt(socket.SOL_SOCKET,socket.SO_PEERCRED,12))
        if uid!=os.getuid() or Path('/proc',str(pid),'exe').resolve()!=EXECUTABLE.resolve():
            raise Unavailable('EasyEffects socket owner/executable differs')
        conn.sendall((message+'\n').encode())
        if not reply:return ''
        result=conn.recv(8192).decode().strip()
        if result.startswith('error_'):raise Unavailable(result)
        return result

def names(value):
    suffix=' ANC' if value['received'] else ''
    speaker=('Blueprint Speaker' if value['mode']=='on' else 'Blueprint Flat')+suffix
    headphones=('Blueprint Headphones Spatial' if value['mode']=='on' and value['spatial']
                else 'Blueprint Flat')+suffix
    mic='Blueprint Mic ANC' if value['mic'] else 'Blueprint Mic Flat'
    return speaker,headphones,mic

def endpoint():
    name=command('pactl','get-default-sink')
    sinks=json.loads(command('pactl','-f','json','list','sinks'))
    target=next((s for s in sinks if s['name']==name),None)
    if not target or name.startswith(('blueprint_','easyeffects')):
        raise Unavailable('select a native output device before audio activation')
    speaker=name==SINK and target.get('active_port')=='analog-output-speaker'
    channels=target.get('channel_map','').split(',')
    return target,speaker,len(channels)==2

def autoload(value):
    speaker,headphones,mic=names(value)
    directory=DATA/'autoload/output';directory.mkdir(parents=True,exist_ok=True)
    sinks=json.loads(command('pactl','-f','json','list','sinks'))
    # One analog endpoint serves speaker and jack; use the actual route name.
    records=[]
    for sink in sinks:
        if sink['name'].startswith(('blueprint_','easyeffects')):continue
        p=sink.get('properties',{});form=p.get('device.form_factor','')
        stereo=len(sink.get('channel_map','').split(','))==2
        preset=headphones if stereo and (sink['name'].startswith('bluez_output.') or form in ('headset','headphone')) else 'Blueprint Flat'+(' ANC' if value['received'] else '')
        if sink['name']==SINK:
            for port in sink.get('ports',[]):
                if port['name'] in ('analog-output-speaker','analog-output-headphones'):
                    records.append((SINK,port['description'],speaker if port['name']=='analog-output-speaker' else headphones))
        else:
            route=next((p['description'] for p in sink.get('ports',[]) if p['name']==sink.get('active_port')),'')
            records.append((sink['name'],route,preset))
    for name,route,preset in records:
        file=directory/(name.replace('/','_')+':'+route.replace('/','_')+'.json')
        data={'device':name,'device-description':'Blueprint native endpoint','device-profile':route,'preset-name':preset}
        safe(file)
        if file.exists() and not json.loads(file.read_text()).get('preset-name','').startswith('Blueprint '):
            raise Unavailable('existing user autoload profile requires review: '+str(file))
        atomic(file,json.dumps(data,indent=2)+'\n')
    for source in json.loads(command('pactl','-f','json','list','sources')):
        name=source['name']
        if name.endswith('.monitor') or name.startswith(('blueprint_','easyeffects')):continue
        route=next((p['description'] for p in source.get('ports',[]) if p['name']==source.get('active_port')),'')
        file=DATA/'autoload/input'/(name.replace('/','_')+':'+route.replace('/','_')+'.json')
        atomic(file,json.dumps({'device':name,'device-description':'Blueprint native input',
            'device-profile':route,'preset-name':mic},indent=2)+'\n')
    # Fixed native fallback names keep feature choices across newly added
    # devices without a custom routing daemon or a service restart in calls.
    for pipeline,name,source in (('input','Blueprint Input Fallback',mic),
            ('output','Blueprint Output Fallback','Blueprint Flat'+(' ANC' if value['received'] else ''))):
        atomic(DATA/pipeline/(name+'.json'),(HERE/'presets'/pipeline/(source+'.json')).read_text())
    return speaker,headphones,mic

def configure(value):
    path=CONFIG/'easyeffects/db/easyeffectsrc';safe(path,HERE/'easyeffectsrc')
    # KConfig keeps plugin state in separate files; these are ordinary provider flags.
    parser=configparser.ConfigParser(interpolation=None);parser.optionxform=str
    if path.exists():parser.read(path)
    for group in ('Window','EffectsPipelines'): 
        if group not in parser:parser[group]={}
    parser['Window'].update({'enableServiceMode':'true','noWindowAfterStarting':'true',
        'outputAutoloadingUsesFallback':'true','outputAutoloadingFallbackPreset':'Blueprint Output Fallback',
        'inputAutoloadingUsesFallback':'true','inputAutoloadingFallbackPreset':'Blueprint Input Fallback'})
    parser['EffectsPipelines'].update({'bypass':'false','resetBypassOnDeviceChange':'false',
        'processAllInputs':'true','processAllOutputs':'true'})
    import io
    output=io.StringIO();parser.write(output,space_around_delimiters=False)
    target=path.resolve() if path.is_symlink() else path
    atomic(target,output.getvalue())

def ensure():
    if not service_active():
        command('systemctl','--user','start',UNIT)
    elif running_previous_binary():
        command('systemctl','--user','restart',UNIT)
    deadline=time.monotonic()+4
    while True:
        try:request('get_global_bypass');return
        except (Unavailable,OSError) as exc:
            if time.monotonic()>=deadline:
                raise Unavailable(f'EasyEffects did not become ready: {exc}; journalctl --user -u {UNIT}') from exc
            time.sleep(.05)

def apply(value):
    speaker,headphones,mic=autoload(value)
    configure(value)
    ensure()
    target,is_speaker,stereo=endpoint()
    selected=speaker if is_speaker else headphones if stereo and (
        target['name']==SINK or target['name'].startswith('bluez_output.') or
        target.get('properties',{}).get('device.form_factor') in ('headset','headphone')) else 'Blueprint Flat'+(' ANC' if value['received'] else '')
    for pipeline,preset in (('input',mic),('output',selected)):
        request('load_preset:'+pipeline+':'+preset,False)
        for _ in range(80):
            if request('get_last_loaded_preset:'+pipeline)==preset:break
            time.sleep(.025)
        else:raise Unavailable('EasyEffects preset readback differs: '+preset)
    request('global_bypass:0',False)
    if request('get_global_bypass')!='2':raise Unavailable('EasyEffects is still bypassed')

def voice(domain,action):
    value=policy();key='mic' if domain=='mic' else 'received'
    prefix='AI_MIC' if key=='mic' else 'AI_SPEAKER'
    if action in ('mute','unmute'):
        if domain!='mic':raise Unavailable('mute applies to the microphone only')
        sources=json.loads(command('pactl','-f','json','list','sources'))
        # The default stays hardware-native. Mute its processed source too.
        for source in sources:
            if source['name']=='easyeffects_source':
                request('get_global_bypass')
                command('pactl','set-source-mute',source['name'],'1' if action=='mute' else '0')
    elif action in ('on','off'):
        before=copy.deepcopy(value);value[key]=action=='on'
        try:apply(value);save(value)
        except Exception:
            try:apply(before)
            except Exception as recovery:raise Unavailable('audio transition failed; RECOVERY_FAILED: '+str(recovery))
            raise
    elif action=='refresh':
        if service_active():apply(value)
    elif action is not None:raise Unavailable('use on/off/status')
    if value[key]:
        if not service_active():raise Unavailable('ANC selected but EasyEffects is not running')
        loaded=request('get_last_loaded_preset:'+('input' if key=='mic' else 'output'))
        if ' ANC' not in loaded:raise Unavailable('ANC selected but current preset differs: '+loaded)
    print(prefix+'='+('ON' if value[key] else 'OFF')+' (EasyEffects RNNoise; VAD OFF; wet 65%)')
    return 0

def status():
    value=policy();running=service_active()
    if running:
        loaded=request('get_last_loaded_preset:output');bypass=request('get_global_bypass')
        print('AUDIO='+('ON' if value['mode']=='on' and bypass=='2' else 'OFF')+' / '+loaded)
    else:print('AUDIO=OFF / EasyEffects stopped')
    effective=running and 'Headphones Spatial' in loaded and bypass=='2'
    print('SPATIAL='+('ON' if effective else 'OFF')+'; selected='+('ON' if value['spatial'] else 'OFF')+' (stereo headphones; generic KEMAR HRTF)')
    print('AI_AUDIO=ai audio on/off; F9=mute; F10=unmute')
    return 0

def main(args):
    if args in (['help'],['--help'],['-h']):print((HERE/'help.txt').read_text());return 0
    if not args or args==['status']:return status()
    if args[0]=='_voice' and len(args) in (2,3) and args[1] in ('mic','speaker'):
        return voice(args[1],args[2] if len(args)==3 and args[2]!='status' else None)
    value=policy();before=copy.deepcopy(value)
    if args in (['on'],['ai']):value['mode']='on'
    elif args in (['off'],['flat']):value['mode']='flat'
    elif len(args)==2 and args[0]=='spatial' and args[1] in ('on','off'):value['spatial']=args[1]=='on'
    elif args==['refresh']:
        if not service_active():return status()
    elif args==['_session']:pass
    elif args==['gui']:ensure();request('show_window',False);return 0
    else:raise Unavailable('use audio help')
    try:apply(value);save(value)
    except Exception as original:
        try:apply(before)
        except Exception as recovery:raise Unavailable(str(original)+'; RECOVERY_FAILED: '+str(recovery)) from original
        raise
    return status()

if __name__=='__main__':
    try:
        if sys.argv[1:] in (['help'],['--help'],['-h']):
            print((HERE/'help.txt').read_text());sys.exit(0)
        if any(p.is_symlink() for p in (RUNTIME,RUNTIME/'arch-blueprint')):raise Unavailable('foreign runtime link')
        root=RUNTIME/'arch-blueprint';root.mkdir(parents=True,exist_ok=True,mode=0o700)
        path=root/'audio-control.lock';safe(path)
        with path.open('a') as lock:
            fcntl.flock(lock,fcntl.LOCK_EX)
            sys.exit(main(sys.argv[1:]))
    except (Unavailable,OSError,ValueError,subprocess.SubprocessError) as exc:
        print('AUDIO=UNAVAILABLE: '+str(exc),file=sys.stderr);sys.exit(1)
