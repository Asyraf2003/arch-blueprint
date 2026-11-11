#!/usr/bin/env python3
"""Opt-in native GND lifecycle proof. MUST enter fresh root mount/net/PID namespaces.

sudo unshare --mount --net --pid --fork python3 -B tests/native-wireless-display.py --isolated
CAST_XVFB may point to an extracted native Xvfb. Never runs on the host bus/display.
Only private fixture copy adds upstream NETWORK_DISPLAYS_DUMMY=1; public CLI strips it.
"""
import json
import os
from pathlib import Path
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time

SCRIPT=Path(__file__).resolve()
SOURCE=SCRIPT.parents[1]/'desired/host/zenbook/bin/cast'

def wait(fn,seconds=12):
    deadline=time.monotonic()+seconds
    while time.monotonic()<deadline:
        value=fn()
        if value:return value
        time.sleep(.1)
    raise AssertionError('condition timed out')

def cmd(*args,ok=True):
    result=subprocess.run(args,capture_output=True,text=True,timeout=35)
    if ok:assert result.returncode==0,(args,result.stdout,result.stderr)
    return result

if sys.argv[1:]==['--isolated']:
    assert os.geteuid()==0
    for name in ('mnt','net','pid'):assert os.readlink('/proc/self/ns/'+name)!=os.readlink('/proc/1/ns/'+name)
    uid=int(os.environ['SUDO_UID']);gid=int(os.environ['SUDO_GID'])
    cmd('mount','--make-rprivate','/');cmd('mount','-t','proc','proc','/proc')
    # Network/PID namespaces alone do not isolate filesystem X11 sockets/locks.
    # A private /tmp prevents Xvfb from unlinking the running host's socket.
    cmd('mount','-t','tmpfs','-o','mode=1777,size=128m','none','/tmp')
    cmd('ip','link','set','lo','up')
    os.setgroups([]);os.setgid(gid);os.setuid(uid)
    proof=Path(tempfile.mkdtemp(prefix='cast-native-',dir='/var/tmp'));proof.chmod(0o700)
    runtime=proof/'run';runtime.mkdir(mode=0o700);config=proof/'config';config.mkdir()
    wp=config/'wireplumber/wireplumber.conf.d';wp.mkdir(parents=True)
    (wp/'10-isolated.conf').write_text('wireplumber.profiles = { main = { monitor.alsa = disabled monitor.bluez = disabled monitor.libcamera = disabled monitor.v4l2 = disabled monitor.bluez-midi = disabled } }')
    env=dict(os.environ,HOME=str(proof),XDG_RUNTIME_DIR=str(runtime),PIPEWIRE_RUNTIME_DIR=str(runtime),
             XDG_CONFIG_HOME=str(config),XDG_STATE_HOME=str(proof/'state'),XDG_CACHE_HOME=str(proof/'cache'),
             PULSE_SERVER='unix:'+str(runtime/'pulse/native'),DBUS_SYSTEM_BUS_ADDRESS='unix:path='+str(proof/'no-system-bus'),
             GSETTINGS_BACKEND='memory',NO_AT_BRIDGE='1',GIO_USE_VFS='local')
    env.pop('DBUS_SESSION_BUS_ADDRESS',None)
    xvfb=os.environ.get('CAST_XVFB') or shutil.which('Xvfb')
    assert xvfb,'CAST_XVFB or Xvfb required'
    x=subprocess.Popen([xvfb,'-displayfd','1','-screen','0','1280x800x24','-nolisten','tcp'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True,env=env)
    try:
        assert select.select([x.stdout],[],[],5)[0];env['DISPLAY']=':'+x.stdout.readline().strip()
        result=subprocess.run(['dbus-run-session','--',sys.executable,'-B',str(SCRIPT),'--body',str(proof)],env=env)
        print('PRIVATE_PROOF='+str(proof));sys.exit(result.returncode)
    finally:x.terminate();x.wait(timeout=5)

assert sys.argv[1]=='--body'
proof=Path(sys.argv[2]);children=[];logs=[];checks=[]
def spawn(args):
    log=(proof/(Path(args[0]).name+str(len(children))+'.log')).open('w');logs.append(log)
    process=subprocess.Popen(args,stdin=subprocess.DEVNULL,stdout=log,stderr=log);children.append(process);return process

try:
    for name in ('pipewire','pipewire-pulse','wireplumber'):spawn([name])
    wait(lambda:cmd('pactl','info',ok=False).returncode==0)
    cmd('pactl','load-module','module-null-sink','sink_name=public-fixture')
    wait(lambda:cmd('pactl','set-default-sink','public-fixture',ok=False).returncode==0)
    wait(lambda:cmd('pactl','set-default-source','public-fixture.monitor',ok=False).returncode==0)
    (proof/'rc.xml').write_text('<openbox_config xmlns="http://openbox.org/3.4/rc"/>')
    spawn(['openbox','--sm-disable','--config-file',str(proof/'rc.xml')])
    wait(lambda:'WINDOW' in cmd('xprop','-root','_NET_SUPPORTING_WM_CHECK').stdout)
    bindir=proof/'bin';bindir.mkdir()
    text=SOURCE.read_text();old="env.update(G_MESSAGES_DEBUG='Gnd')"
    assert text.count(old)==1
    text=text.replace(old,"env.update(G_MESSAGES_DEBUG='Gnd', NETWORK_DISPLAYS_DUMMY='1')")
    cli=bindir/'cast';cli.write_text(text);cli.chmod(0o755)
    # Fake only system-bus/NM availability, never audio/user D-Bus/provider.
    for name,body in [('busctl',"if [ \"$1\" = --system ]; then printf 'as 0\\n'; else exec /usr/bin/busctl \"$@\"; fi"),
                      ('nmcli',"case \"$*\" in '-g WIFI general') printf 'enabled\\n';; *) printf 'wifi-p2p:disconnected\\n';; esac")]:
        path=bindir/name;path.write_text('#!/bin/sh\n'+body+'\n');path.chmod(0o755)
    os.environ['PATH']=str(bindir)+':'+os.environ['PATH']
    state=Path(os.environ['XDG_RUNTIME_DIR'])/'arch-blueprint/cast/owner.json'
    read=lambda:json.loads(state.read_text())
    def defaults():return [cmd('pactl','get-default-sink').stdout,cmd('pactl','get-default-source').stdout]
    before=defaults()
    cmd(str(cli));cmd(str(cli),'off');assert not state.parent.exists();checks.append('query_OFF_no_runtime')
    cmd(str(cli),'on');record=read();assert record['phase']=='READY'
    assert defaults()==before;assert 'PILIH_PENERIMA' in cmd(str(cli)).stdout
    cmd(str(cli),'on');assert read()['pid']==record['pid'];checks.append('native_picker_ready_idempotent_defaults_unchanged')
    window=cmd('xdotool','search','--onlyvisible','--pid',str(record['child']['pid']),'--class','org.gnome.NetworkDisplays').stdout.strip().splitlines()[0]
    cmd('wmctrl','-ic',window);wait(lambda:read()['phase']=='STOPPED')
    assert 'gnome_network_displays' not in cmd('pactl','list','short','modules').stdout
    cmd(str(cli));checks.append('native_WM_close_exit0_module_removed')
    cmd(str(cli),'on');record=read();os.kill(record['child']['pid'],signal.SIGKILL)
    wait(lambda:read()['phase']=='UNAVAILABLE')
    assert cmd(str(cli),ok=False).returncode!=0
    assert 'gnome_network_displays' not in cmd('pactl','list','short','modules').stdout
    cmd(str(cli),'off');checks.append('native_provider_SIGKILL_guarded_module_cleanup')
    cmd(str(cli),'on');record=read();os.kill(record['pid'],signal.SIGKILL)
    wait(lambda:cmd('busctl','--user','--auto-start=no','call','org.freedesktop.DBus','/org/freedesktop/DBus','org.freedesktop.DBus','NameHasOwner','s','org.gnome.NetworkDisplays').stdout.strip()=='b false')
    cmd(str(cli),'off');assert 'gnome_network_displays' not in cmd('pactl','list','short','modules').stdout
    checks.append('native_worker_SIGKILL_parentdeath_then_explicit_recovery')
    cmd(str(cli),'on');record=read();cmd(str(cli),'off')
    assert defaults()==before;assert 'gnome_network_displays' not in cmd('pactl','list','short','modules').stdout
    checks.append('native_explicit_OFF_defaults_unchanged')
    summary=dict(checks=checks,result='PASS',receiver_proof=False,host_capture=False,host_network_changes=False,defaults='UNCHANGED')
    (proof/'summary.json').write_text(json.dumps(summary,indent=2));print(json.dumps(summary,indent=2))
finally:
    if 'cli' in locals():cmd(str(cli),'off',ok=False)
    for process in reversed(children):
        if process.poll() is None:process.terminate()
    for process in reversed(children):
        try:process.wait(timeout=3)
        except subprocess.TimeoutExpired:process.kill();process.wait()
    for log in logs:log.close()
