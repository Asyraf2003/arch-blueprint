#!/usr/bin/env python3
"""Isolated native EasyEffects/PipeWire proof with synthetic audio; no hardware."""
import importlib.util,json,math,os,shutil,subprocess,sys,tempfile,time,array
from pathlib import Path
if os.environ.get('BLUEPRINT_AUDIO_PROOF')!='1':
 bus=Path(tempfile.mkdtemp(prefix='blueprint-audio-bus-'))/'bus.conf'
 bus.write_text('<busconfig><type>session</type><listen>unix:tmpdir=/tmp</listen><policy context="default"><allow own="*"/><allow send_destination="*"/><allow receive_sender="*"/></policy></busconfig>')
 os.execvp('dbus-run-session',['dbus-run-session','--config-file='+str(bus),'--','env','BLUEPRINT_AUDIO_PROOF=1',sys.executable,'-B',str(Path(__file__).resolve())])
ROOT=Path(__file__).resolve().parents[1];HOST=ROOT/'desired/host/zenbook/audio'
root=Path(tempfile.mkdtemp(prefix='blueprint-ee-proof-'));runtime=root/'runtime';runtime.mkdir(mode=0o700)
config=root/'config';config.mkdir();data=root/'data/easyeffects';children=[]
env=dict(os.environ,HOME=str(root),XDG_RUNTIME_DIR=str(runtime),PIPEWIRE_RUNTIME_DIR=str(runtime),
 PIPEWIRE_REMOTE='blueprint-ee-proof',PULSE_SERVER='unix:'+str(runtime/'private-pulse'),
 XDG_CONFIG_HOME=str(config),XDG_DATA_HOME=str(root/'data'),XDG_STATE_HOME=str(root/'state'),
 WIREPLUMBER_CONFIG_DIR=str(config),QT_QPA_PLATFORM='offscreen')
os.environ.update(env)
s=importlib.util.spec_from_file_location('eeproof',HOST/'control.py');a=importlib.util.module_from_spec(s);s.loader.exec_module(a)
def run(*args):
 r=subprocess.run(args,env=env,text=True,capture_output=True,timeout=10)
 if r.returncode:raise RuntimeError(str(args)+': '+r.stderr[-800:])
 return r.stdout
def spawn(args,name):
 log=(root/name).open('w');p=subprocess.Popen(args,env=env,stdin=subprocess.DEVNULL,stdout=log,stderr=subprocess.STDOUT);log.close();children.append(p);return p
def wait(fn):
 end=time.monotonic()+12;last=None
 while time.monotonic()<end:
  try:
   value=fn()
   if value:return value
  except (OSError,ValueError,RuntimeError) as e:last=e
  time.sleep(.05)
 raise RuntimeError('timeout: '+str(last))
def graph():return json.loads(run('pw-dump'))
def spa(value):
 if isinstance(value,dict):return '{ '+' '.join(json.dumps(k)+' = '+spa(v) for k,v in value.items())+' }'
 if isinstance(value,list):return '[ '+' '.join(spa(v) for v in value)+' ]'
 return json.dumps(value)
def props(n):return n.get('info',{}).get('props',{})
def named():return {props(n).get('node.name'):n for n in graph() if n['type'].endswith(':Node')}
def reachable(source,target):
 ns=named()
 if source not in ns or target not in ns:return False
 edges={}
 for n in graph():
  if n['type'].endswith(':Link'):
   p=props(n);edges.setdefault(p.get('link.output.node'),set()).add(p.get('link.input.node'))
 seen=set();todo=[ns[source]['id']]
 while todo:
  node=todo.pop()
  if node==ns[target]['id']:return True
  if node in seen:continue
  seen.add(node);todo.extend(edges.get(node,[]))
 return False
try:
 server=json.loads(run('spa-json-dump','/usr/share/pipewire/pipewire.conf'))
 server['context.properties'].update({'core.name':'blueprint-ee-proof','default.clock.rate':48000})
 server['context.exec']=[]
 # spa-json accepts JSON values after top-level assignment.
 (config/'server.conf').write_text('\n'.join(k+' = '+spa(v) for k,v in server.items()))
 daemon=spawn(['pipewire','-c',str(config/'server.conf')],'server.log')
 wait(lambda:(runtime/'blueprint-ee-proof').exists())
 wp=Path('/usr/share/wireplumber/wireplumber.conf').read_text()
 wp+='\nwireplumber.profiles = { proof = { inherits = [ base ] metadata.sm-settings = required metadata.sm-objects = required policy.standard = required hardware.audio = disabled hardware.bluetooth = disabled hardware.video-capture = disabled } }\ncontext.properties = { remote.name = blueprint-ee-proof }\n'
 (config/'wireplumber.conf').write_text(wp)
 spawn(['wireplumber','-c','wireplumber.conf','-p','proof'],'wireplumber.log')
 wait(lambda:any(n['type'].endswith(':Client') and props(n).get('wireplumber.daemon') in (True,'true') for n in graph()))
 for name,kind in ((a.SINK,'Audio/Sink'),('proof_input','Audio/Source')):
  run('pw-cli','create-node','adapter',spa({'factory.name':'support.null-audio-sink','node.name':name,
   'media.class':kind,'audio.position':['FL','FR'],'object.linger':True,'priority.session':1000}))
 wait(lambda:a.SINK in named() and 'proof_input' in named())
 for area in ('input','output'):shutil.copytree(HOST/'presets'/area,data/area)
 shutil.copytree(HOST/'irs',data/'irs')
 cfg=config/'easyeffects/db/easyeffectsrc';cfg.parent.mkdir(parents=True)
 cfg.write_text('[Window]\nenableServiceMode=true\nnoWindowAfterStarting=true\noutputAutoloadingUsesFallback=true\noutputAutoloadingFallbackPreset=Blueprint Speaker\ninputAutoloadingUsesFallback=true\ninputAutoloadingFallbackPreset=Blueprint Mic Flat\n[EffectsPipelines]\nprocessAllOutputs=true\nprocessAllInputs=true\noutputInactivityTimerEnable=false\ninputInactivityTimerEnable=false\n')
 ee=spawn(['easyeffects','--service-mode','--hide-window'],'easyeffects.log')
 wait(lambda:(runtime/'EasyEffectsServer').exists())
 for pipeline,preset in [('input','Blueprint Mic ANC'),('output','Blueprint Headphones Spatial')]:
  a.request('load_preset:'+pipeline+':'+preset,False)
  wait(lambda:a.request('get_last_loaded_preset:'+pipeline)==preset)
 wait(lambda:a.request('get_property:output:convolver:0:kernelName')=='Blueprint-KEMAR30')
 assert a.request('get_property:input:rnnoise:0:enableVad')=='false'
 assert abs(float(a.request('get_property:input:rnnoise:0:wet'))-20*math.log10(.65))<1e-4
 samples=array.array('f',(0.003*math.sin(2*math.pi*(440 if c==0 else 880)*i/48000) for i in range(48000*8) for c in (0,1)))
 tone=root/'tone.f32';tone.write_bytes(samples.tobytes())
 rendered=root/'rendered.f32'
 capture=spawn(['pw-cat','--record','--raw','--rate','48000','--channels','2','--format','f32','--target',a.SINK,
  '--properties','{ stream.capture.sink = true node.name = proof_capture }',str(rendered)],'capture.log')
 player=spawn(['pw-cat','--playback','--raw','--rate','48000','--channels','2','--format','f32','--target',a.SINK,
  '--properties','{ node.name = proof_app }',str(tone)],'player.log')
 wait(lambda:reachable('proof_app','easyeffects_sink') and reachable('easyeffects_sink',a.SINK))
 wait(lambda:rendered.exists() and rendered.stat().st_size>=48000*2*4)
 capture.terminate();capture.wait(timeout=3)
 output=array.array('f');output.frombytes(rendered.read_bytes()[:rendered.stat().st_size//4*4])
 assert output and all(math.isfinite(v) for v in output)
 peak=max(map(abs,output));rms=math.sqrt(sum(v*v for v in output)/len(output))
 assert 0<rms<.1 and peak<.892,(rms,peak)
 # The kernel was loaded into the actual provider; no adapter mock or physical device.
 assert ee.poll() is None
 report={'provider':'EasyEffects 8.3.2 + private PipeWire/WirePlumber','headphones_kernel':'Blueprint-KEMAR30',
  'input_vad':False,'input_wet':.65,'native_app_to_ee_to_synthetic_sink':True,'personal_audio':False,
  'rendered_samples':len(output),'finite':True,'rms':rms,'peak':peak,
  'scope':'synthetic signal and native graph only; listening, real jack/BT continuity and call quality separate'}
 (root/'proof.json').write_text(json.dumps(report,indent=2)+'\n')
 print('NATIVE_AUDIO=PASS; true-stereo HRTF loaded; RNNoise settings read back; real EE routing verified')
 print('PROOF='+str(root/'proof.json'))
finally:
 for p in reversed(children):
  if p.poll() is None:
   p.terminate()
   try:p.wait(timeout=4)
   except subprocess.TimeoutExpired:p.kill();p.wait()
