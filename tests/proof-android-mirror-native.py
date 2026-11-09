#!/usr/bin/env python3
"""Opt-in real adb/scrcpy proof, with USB hidden in mount + network namespaces.

Run: sudo unshare --mount --net --pid --fork python3 -B THIS_FILE --isolated UID GID
Never run this against live USB or use it as an automatic CI/root hook.
"""
import json
import os
from pathlib import Path
import pwd
import runpy
import signal
import socket
import subprocess
import sys
import tempfile
import time

if len(sys.argv)!=4 or sys.argv[1]!='--isolated' or os.geteuid()!=0:
    raise SystemExit('UNAVAILABLE: requires explicit root unshare mount/net/pid isolation; see docstring')
for namespace in ('mnt','net','pid'):
    if os.readlink('/proc/self/ns/'+namespace)==os.readlink('/proc/1/ns/'+namespace):
        raise SystemExit('UNAVAILABLE: namespace '+namespace+' is not private')
subprocess.run(['mount','--make-rprivate','/'],check=True)
subprocess.run(['mount','-t','proc','proc','/proc'],check=True)
for target in ('/dev/bus/usb','/sys/bus/usb'):
    if Path(target).exists():subprocess.run(['mount','-t','tmpfs','-o','size=4k,mode=0555','none',target],check=True)
subprocess.run(['ip','link','set','lo','up'],check=True)
uid,gid=map(int,sys.argv[2:]);account=pwd.getpwuid(uid)
os.setgroups([]);os.setgid(gid);os.setuid(uid)
source=Path(__file__).resolve().parents[1]/'desired/host/zenbook/bin/hp'
hp=runpy.run_path(str(source));results=[]
with tempfile.TemporaryDirectory(prefix='mirror-native-') as temporary:
    root=Path(temporary);(root/'home').mkdir(mode=0o700)
    env=dict(os.environ,HOME=str(root/'home'),ADB_MDNS_AUTO_CONNECT='0',
             ADB_LOCAL_TRANSPORT_MAX_PORT='0',ADB_LIBUSB='0')
    with socket.socket() as reservation:
        reservation.bind(('127.0.0.1',0));port=reservation.getsockname()[1]
    env['ADB_SERVER_SOCKET']=f'tcp:127.0.0.1:{port}'
    with (root/'server.log').open('w') as log:
        server=subprocess.Popen(['/usr/bin/adb','-L',f'tcp:localhost:{port}','server','nodaemon'],
                                env=env,stdout=log,stderr=log)
        try:
            deadline=time.monotonic()+5
            while not hp['owned_port'](server.pid,port):
                assert server.poll() is None and time.monotonic()<deadline,'native owned listener missing'
                time.sleep(.05)
            results.append('native foreground server owns loopback listener')
            devices=subprocess.run(['/usr/bin/adb','devices','-l'],env=env,capture_output=True,text=True,timeout=5)
            assert devices.returncode==0 and devices.stdout.strip()=='List of devices attached',devices.stderr
            results.append('masked USB: no physical device enumerated')
            result=subprocess.run(['/usr/bin/adb','-d','get-state'],env=env,capture_output=True,text=True,timeout=5)
            try:hp['usb_ready'](result)
            except hp['Unavailable'] as exc:assert 'kabel data' in str(exc)
            else:raise AssertionError('no phone falsely ready')
            results.append('native unique USB selection: absent device unavailable')
            result=subprocess.run(['/usr/bin/scrcpy','--select-usb','--no-audio','--no-clipboard-autosync',
                                   '--max-size=1600','--max-fps=30','--video-buffer=0','--window-title=HP Android'],
                                  env=env,capture_output=True,text=True,timeout=10)
            assert result.returncode!=0 and 'Could not find' in result.stderr,result.stderr
            results.append('native scrcpy rejects absent USB without capture')
        finally:
            server.terminate();server.wait(timeout=5)
    # Explicit IP is considered remote by this native adb version: it must NOT
    # launch a replacement daemon or fall back to the shared default port.
    result=subprocess.run(['/usr/bin/adb','-d','get-state'],env=env,capture_output=True,text=True,timeout=5)
    assert result.returncode!=0 and 'cannot start server on remote host' in result.stderr,result.stderr
    with socket.socket() as probe:
        probe.settimeout(.2);assert probe.connect_ex(('127.0.0.1',port))!=0
    results.append('server death: native client cannot auto-spawn replacement')
    assert not list((root/'home').rglob('*.mp4'))
    print(json.dumps(dict(result='PASS',physical_usb_access=False,checks=results),indent=2))
