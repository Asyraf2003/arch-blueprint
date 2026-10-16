#!/usr/bin/env python3
"""Private PipeWire/WirePlumber graph + synthetic ports; no physical devices.

Native host proof requires UM3406GA (the actual CLI's DMI guard stays enabled).
Port changes are synthetic pactl events, not hardware jack/BT continuity proof.
"""
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import shutil
import signal
import subprocess
import sys
import tempfile
import time

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('audio',str(ROOT/'desired/host/zenbook/bin/audio'))
spec=importlib.util.spec_from_loader(loader.name,loader);audio=importlib.util.module_from_spec(spec);loader.exec_module(audio)
root=Path(tempfile.mkdtemp(prefix='audio-native-policy-'));root.chmod(0o700)
children=[];env=None;cli=None

def run(*args,ok=True):
    assert env and env['PIPEWIRE_REMOTE']=='blueprint-oem-policy-proof'
    r=subprocess.run(args,env=env,text=True,capture_output=True,stdin=subprocess.DEVNULL,timeout=10)
    if ok and r.returncode:raise AssertionError((args,r.stdout,r.stderr))
    return r

def spawn(args,log):
    p=subprocess.Popen(args,env=env,stdin=subprocess.DEVNULL,stdout=(root/log).open('w'),stderr=subprocess.STDOUT)
    children.append(p);return p

def wait(fn,timeout=8):
    last=None;end=time.monotonic()+timeout
    while time.monotonic()<end:
        try:
            v=fn()
            if v:return v
        except (ValueError,FileNotFoundError,AssertionError) as e:last=e
        time.sleep(.04)
    raise AssertionError(f'timeout: {last}')

def graph():return json.loads(run('pw-dump').stdout)
def nodes():return {audio.props(n).get('node.name'):n for n in graph() if n['type'].endswith(':Node')}
def links():return [audio.props(n) for n in graph() if n['type'].endswith(':Link')]
def status():return json.loads((runtime/'arch-blueprint/audio/status.json').read_text())
def process(pid):return audio.process(pid) is not None

results=[]
try:
    runtime=root/'runtime';runtime.mkdir(mode=0o700)
    config=root/'config';config.mkdir()
    state=root/'state';state.mkdir()
    wrappers=root/'wrappers';wrappers.mkdir()
    binpath=root/'bin';binpath.mkdir();cli=binpath/'audio'
    shutil.copyfile(ROOT/'desired/host/zenbook/bin/audio',cli);cli.chmod(0o755)
    ai=binpath/'ai';shutil.copyfile(ROOT/'desired/host/zenbook/bin/ai',ai);ai.chmod(0o755)
    shutil.copytree(ROOT/'desired/host/zenbook/audio',binpath/'.audio',ignore=shutil.ignore_patterns('README.md','reconcile.py','__pycache__'))
    port=root/'port';port.write_text('analog-output-speaker')
    default_target=root/'default-target';default_target.write_text(audio.SINK)
    # Only pactl's port evidence/events are simulated. Graph, filter/plugin
    # processes, WP linking, CLI identity/recovery and gain state are native.
    wrapper=wrappers/'pactl'
    wrapper.write_text(f'''#!{sys.executable}
import json,sys,time
from pathlib import Path
p=Path({str(port)!r})
d=Path({str(default_target)!r})
if sys.argv[1:]==['subscribe']:
 last=None
 while True:
  value=(p.read_text(),d.read_text())
  if value!=last:print("Event 'change' on server #0",flush=True);last=value
  time.sleep(.03)
elif sys.argv[1:]==['-f','json','list','sinks']:
 print(json.dumps([dict(name={audio.SINK!r},active_port=p.read_text())]))
elif sys.argv[1:]==['get-default-sink']:
 print(d.read_text())
else:sys.exit('test refuses any pactl mutation')
''');wrapper.chmod(0o755)
    env=dict(os.environ,PIPEWIRE_RUNTIME_DIR=str(runtime),PIPEWIRE_REMOTE='blueprint-oem-policy-proof',
             WIREPLUMBER_CONFIG_DIR=str(config),
             XDG_RUNTIME_DIR=str(runtime),XDG_STATE_HOME=str(state),XDG_CONFIG_HOME=str(config),
             WIREPLUMBER_DEBUG='3',PATH=str(wrappers)+os.pathsep+os.environ['PATH'])
    server=json.loads(subprocess.check_output(['spa-json-dump','/usr/share/pipewire/pipewire.conf']))
    server['context.properties'].update({'core.name':env['PIPEWIRE_REMOTE'],'default.clock.rate':48000})
    server['context.exec']=[]
    (config/'server.conf').write_text('\n'.join(k+' = '+audio.spa(v) for k,v in server.items()))
    daemon=spawn(['pipewire','-c',str(config/'server.conf')],'server.log')
    wait(lambda:(runtime/env['PIPEWIRE_REMOTE']).exists())
    wp=Path('/usr/share/wireplumber/wireplumber.conf').read_text()
    wp+='\nwireplumber.profiles = { proof = { inherits = [ base ] metadata.sm-settings = required metadata.sm-objects = required policy.standard = required hardware.audio = disabled hardware.bluetooth = disabled hardware.video-capture = disabled } }\n'
    wp+='\ncontext.properties = { remote.name = blueprint-oem-policy-proof }\n'
    (config/'wireplumber.conf').write_text(wp)
    policy=spawn(['wireplumber','-c','wireplumber.conf','-p','proof'],'wireplumber.log')
    wait(lambda:any(n['type'].endswith(':Client') and audio.props(n).get('wireplumber.daemon') in (True,'true') for n in graph()))
    for name in [audio.SINK,'proof_other_output']:
        props={'factory.name':'support.null-audio-sink','node.name':name,'node.description':'Synthetic proof only',
               'media.class':'Audio/Sink','audio.position':['FL','FR'],'object.linger':True,
               'alsa.components':audio.CODEC+',00100004','priority.session':-20000}
        run('pw-cli','create-node','adapter',audio.spa(props))
    wait(lambda:audio.SINK in nodes() and 'proof_other_output' in nodes())
    run('wpctl','set-default',str(nodes()[audio.SINK]['id']))
    before=nodes()[audio.SINK]['info']['params'].get('Props')
    assert before, 'gain/mute proof requires actual bound Props'
    assert 'AUDIO=OFF' in run(str(cli)).stdout
    assert 'ACTIVE' in run(str(cli),'on').stdout
    pid=json.loads((runtime/'arch-blueprint/audio/owner.json').read_text())['pid']
    filter_pid=status()['filter_pid'];assert filter_pid and process(filter_pid)
    run(str(cli),'on');assert status()['filter_pid']==filter_pid
    results.append('native worker/filter start + repeated ON same owner PASS')
    # A silent stream targeted to the physical-fixture sink must be intercepted
    # by the smart filter. No device path exists in this private server.
    silence=root/'silence.f32';silence.write_bytes(bytes(48000*2*4*20))
    player=spawn(['pw-cat','--playback','--raw','--rate','48000','--channels','2','--format','f32',
                  '--target',audio.SINK,'--properties','{ node.name = proof_app }',str(silence)],'player.log')
    wait(lambda:'proof_app' in nodes())
    def linked(outname,inname):
        ns=nodes()
        return outname in ns and inname in ns and any(l.get('link.output.node')==ns[outname]['id'] and l.get('link.input.node')==ns[inname]['id'] for l in links())
    wait(lambda:linked('proof_app',audio.INPUT) and linked(audio.OUTPUT,audio.SINK))
    results.append('native WP app -> DSP -> exact target, no explicit default move PASS')
    # New output denoiser must precede OEM, in either activation order. Only
    # this isolated server has the synthetic player; the host graph is unused.
    default_before=run('wpctl','inspect','@DEFAULT_AUDIO_SINK@').stdout
    assert 'AI_SPEAKER=OFF' in run(str(ai),'speaker').stdout
    assert 'AI_SPEAKER=ON' in run(str(ai),'speaker','on').stdout
    speaker_record=json.loads((runtime/'arch-blueprint/ai-speaker/owner.json').read_text())
    sp_in='blueprint_speaker_ai';sp_out='blueprint_speaker_ai_output'
    wait(lambda:linked('proof_app',sp_in) and linked(sp_out,audio.INPUT) and linked(audio.OUTPUT,audio.SINK))
    run(str(ai),'speaker','on')
    assert json.loads((runtime/'arch-blueprint/ai-speaker/owner.json').read_text())['pid']==speaker_record['pid']
    run(str(cli),'off')
    wait(lambda:linked('proof_app',sp_in) and linked(sp_out,audio.SINK))
    assert 'ACTIVE' in run(str(cli),'on').stdout
    wait(lambda:linked(sp_out,audio.INPUT) and linked(audio.OUTPUT,audio.SINK))
    run(str(ai),'speaker','off')
    wait(lambda:linked('proof_app',audio.INPUT) and sp_in not in nodes())
    run(str(ai),'speaker','on')
    wait(lambda:linked('proof_app',sp_in) and linked(sp_out,audio.INPUT))
    # Default-target denoiser follows a native user output selection. The
    # laptop-only OEM correction stays off that other target.
    run('wpctl','set-default',str(nodes()['proof_other_output']['id']))
    default_target.write_text('proof_other_output')
    wait(lambda:linked(sp_out,'proof_other_output'))
    run('wpctl','set-default',str(nodes()[audio.SINK]['id']))
    default_target.write_text(audio.SINK)
    wait(lambda:linked(sp_out,audio.INPUT))
    speaker_record=json.loads((runtime/'arch-blueprint/ai-speaker/owner.json').read_text())
    os.kill(speaker_record['pid'],signal.SIGTERM)
    wait(lambda:sp_in not in nodes() and linked('proof_app',audio.INPUT))
    assert run(str(ai),'speaker',ok=False).returncode!=0
    run(str(ai),'speaker','off')
    run(str(ai),'speaker','on')
    speaker_record=json.loads((runtime/'arch-blueprint/ai-speaker/owner.json').read_text())
    os.kill(speaker_record['worker_pid'],signal.SIGKILL)
    wait(lambda:sp_in not in nodes() and linked('proof_app',audio.INPUT))
    assert not process(speaker_record['pid'])
    assert run(str(ai),'speaker',ok=False).returncode!=0
    run(str(ai),'speaker','off')
    assert run('wpctl','inspect','@DEFAULT_AUDIO_SINK@').stdout==default_before
    assert nodes()[audio.SINK]['info']['params'].get('Props')==before
    results.append('AI speaker chain both ON orders/default switch/OFF/filter death/worker SIGKILL, original gain/mute/default retained PASS')
    port.write_text('analog-output-headphones')
    wait(lambda:status()['phase']=='BYPASS' and audio.INPUT not in nodes())
    wait(lambda:linked('proof_app',audio.SINK))
    results.append('synthetic headphone port -> DSP gone + app native bypass PASS')
    port.write_text('analog-output-speaker')
    wait(lambda:status()['phase']=='ACTIVE' and linked('proof_app',audio.INPUT))
    assert status()['filter_pid']!=filter_pid
    results.append('speaker return -> fresh owned filter + app relink PASS')
    player.terminate();player.wait(timeout=3)
    other=spawn(['pw-cat','--playback','--raw','--rate','48000','--channels','2','--format','f32',
                '--target','proof_other_output','--properties','{ node.name = proof_other_app }',str(silence)],'other-player.log')
    wait(lambda:linked('proof_other_app','proof_other_output'))
    assert not linked('proof_other_app',audio.INPUT)
    results.append('other output bypasses speaker DSP PASS')
    other.terminate();other.wait(timeout=3)
    assert nodes()[audio.SINK]['info']['params'].get('Props')==before
    run(str(cli),'off');wait(lambda:audio.INPUT not in nodes() and not process(pid))
    results.append('OFF removes owned filter; target gain/mute Props unchanged PASS')
    run(str(cli),'on');pid=json.loads((runtime/'arch-blueprint/audio/owner.json').read_text())['pid']
    filter_pid=status()['filter_pid'];os.kill(filter_pid,signal.SIGTERM)
    wait(lambda:not process(pid))
    assert run(str(cli),ok=False).returncode!=0
    run(str(cli),'off')
    results.append('provider exit -> worker failure + honest UNAVAILABLE PASS')
    run(str(cli),'on');pid=json.loads((runtime/'arch-blueprint/audio/owner.json').read_text())['pid'];filter_pid=status()['filter_pid']
    os.kill(pid,signal.SIGKILL)
    wait(lambda:not process(pid) and not process(filter_pid) and audio.INPUT not in nodes())
    assert run(str(cli),ok=False).returncode!=0
    run(str(cli),'off')
    results.append('worker abrupt death -> filter parent-death cleanup PASS')
    port.write_text('analog-output-headphones')
    assert 'BYPASS' in run(str(cli),'on').stdout
    assert audio.INPUT not in nodes()
    run(str(cli),'off')
    results.append('initial headphones -> no DSP spawned PASS')
    (root/'proof.json').write_text(json.dumps(dict(results=results,target_props_before=before,
        scope='private native graph, synthetic ports; no hardware continuity/voice proof'),indent=2)+'\n')
    print('\n'.join(results));print('PROOF='+str(root))
except BaseException:
    if env:
        try:(root/'failed-graph.json').write_text(json.dumps(graph(),indent=2))
        except Exception:pass
    print('FAILED_PROOF='+str(root))
    raise
finally:
    if env and 'ai' in globals() and isinstance(ai,Path) and ai.exists():
        subprocess.run([str(ai),'speaker','off'],env=env,stdin=subprocess.DEVNULL,capture_output=True,timeout=7)
    if cli and cli.exists() and env:
        subprocess.run([str(cli),'off'],env=env,stdin=subprocess.DEVNULL,capture_output=True,timeout=7)
    for child in reversed(children):
        if child.poll() is None:
            child.terminate()
            try:child.wait(timeout=4)
            except subprocess.TimeoutExpired:child.kill();child.wait()
