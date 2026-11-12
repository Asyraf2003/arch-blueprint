#!/usr/bin/env python3
"""Owned lifecycle proof with fake providers and a private real X server.

Never enumerates a real phone. MIRROR_XVFB may point to an extracted native Xvfb.
Native adb transport isolation is separately tested by proof-android-mirror-native.py.
"""
import json
import os
from pathlib import Path
import runpy
import select
import shutil
import signal
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch

SOURCE = Path(__file__).resolve().parents[1]/'desired/host/zenbook/bin/hp'
hp = runpy.run_path(str(SOURCE))

ADB = '''#!/usr/bin/python3
import os,signal,socket,sys,time
from pathlib import Path
with open(os.environ['MIRROR_CALLS'],'a') as log:log.write('adb '+repr(sys.argv[1:])+'\\n')
assert os.environ['ADB_SERVER_SOCKET'].startswith('tcp:127.0.0.1:')
assert os.environ['ADB_MDNS_AUTO_CONNECT']=='0'
assert os.environ['ADB_LOCAL_TRANSPORT_MAX_PORT']=='0'
if sys.argv[1:2]==['-L']:
    assert sys.argv[3:]==['server','nodaemon']
    sock=socket.socket();sock.bind(('127.0.0.1',int(sys.argv[2].split(':')[-1])));sock.listen()
    while True:time.sleep(.1)
assert sys.argv[1:]==['-d','get-state']
mode=os.environ.get('MIRROR_MODE','ready')
if mode in ('unauthorized','offline','no permissions','more than one device','no devices'):
    print('error: '+mode,file=sys.stderr);sys.exit(1)
print('device')
'''

SCRCPY = '''#!/usr/bin/python3
import ctypes as C,os,signal,sys,time
signal.signal(signal.SIGUSR1,lambda *_:sys.exit(0))
with open(os.environ['MIRROR_CALLS'],'a') as log:log.write('scrcpy '+repr(sys.argv[1:])+'\\n')
assert '--select-usb' in sys.argv and '--no-audio' in sys.argv
assert '--turn-screen-off' in sys.argv
assert '--video-buffer=0' in sys.argv and '--no-clipboard-autosync' in sys.argv
assert not any(x.startswith(('--tcpip','--record','--stay-awake')) for x in sys.argv)
x=C.CDLL('libX11.so.6');x.XOpenDisplay.restype=C.c_void_p
x.XOpenDisplay.argtypes=[C.c_char_p];d=x.XOpenDisplay(None)
assert d
x.XDefaultRootWindow.argtypes=[C.c_void_p];x.XDefaultRootWindow.restype=C.c_ulong
x.XCreateSimpleWindow.argtypes=[C.c_void_p,C.c_ulong,C.c_int,C.c_int,C.c_uint,C.c_uint,C.c_uint,C.c_ulong,C.c_ulong]
x.XCreateSimpleWindow.restype=C.c_ulong
w=x.XCreateSimpleWindow(d,x.XDefaultRootWindow(d),0,0,300,600,0,0,0)
x.XStoreName.argtypes=[C.c_void_p,C.c_ulong,C.c_char_p]
mode=os.environ.get('MIRROR_MODE','ready')
x.XStoreName(d,w,b'Other window' if mode=='wrong-title' else b'HP Android')
x.XInternAtom.argtypes=[C.c_void_p,C.c_char_p,C.c_int];x.XInternAtom.restype=C.c_ulong
x.XChangeProperty.argtypes=[C.c_void_p,C.c_ulong,C.c_ulong,C.c_ulong,C.c_int,C.c_int,C.c_void_p,C.c_int]
pid=C.c_ulong(os.getppid() if mode=='wrong-pid' else os.getpid());x.XChangeProperty(d,w,x.XInternAtom(d,b'_NET_WM_PID',0),6,32,0,C.byref(pid),1)
x.XMapWindow.argtypes=[C.c_void_p,C.c_ulong];x.XFlush.argtypes=[C.c_void_p]
# Native scrcpy maps its video window only after first frame. A stale texture
# log can never substitute for the real exact-owned visible window.
if mode not in ('no-window','no-frame'):x.XMapWindow(d,w);x.XFlush(d)
if mode not in ('no-frame','no-log'):print('INFO: Texture: 720x1600',flush=True)
while True:time.sleep(.1)
'''


def wait(fn, seconds=8):
    deadline = time.monotonic()+seconds
    while time.monotonic()<deadline:
        value=fn()
        if value:return value
        time.sleep(.05)
    raise AssertionError('condition timed out')


class NativeHub(unittest.TestCase):
    def test_hub_and_sms_only_open_native_ui_without_sending_or_pairing(self):
        calls=[]
        with patch.dict(hp['run'].__globals__,shutil=type('Providers',(),{'which':staticmethod(lambda _:True)})), patch.object(subprocess,'run',side_effect=lambda args,**kw:(calls.append(args),subprocess.CompletedProcess(args,0))[1]):
            self.assertEqual(hp['run'](['hub']),0)
            self.assertEqual(hp['run'](['sms']),0)
        self.assertEqual(calls,[['kdeconnect-app'],['kdeconnect-sms']])

    def test_missing_native_hub_does_not_fall_back_to_an_unrelated_app(self):
        with patch.dict(hp['run'].__globals__,shutil=type('Providers',(),{'which':staticmethod(lambda _:None)})):
            with self.assertRaises(hp['Unavailable']):hp['run'](['hub'])


class USBState(unittest.TestCase):
    def test_unique_authorized_device(self):
        hp['usb_ready'](subprocess.CompletedProcess([],0,'device\n',''))

    def test_meaningful_unavailable_reasons(self):
        for error, expected in [('more than one device','lebih dari satu'),('unauthorized','izinkan'),
                                ('offline','offline'),('no permissions','udev'),('no devices','kabel data')]:
            with self.subTest(error=error), self.assertRaisesRegex(hp['Unavailable'],expected):
                hp['usb_ready'](subprocess.CompletedProcess([],1,'','error: '+error))


class Lifecycle(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.base=tempfile.TemporaryDirectory(prefix='mirror-proof-');root=Path(cls.base.name)
        binary=os.environ.get('MIRROR_XVFB') or shutil.which('Xvfb')
        if not binary:raise unittest.SkipTest('Xvfb required for native X-session fixture')
        cls.x=subprocess.Popen([binary,'-displayfd','1','-screen','0','800x900x24','-nolisten','tcp'],
                               stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
        if not select.select([cls.x.stdout],[],[],5)[0]:raise RuntimeError('Xvfb not ready')
        cls.display=':'+cls.x.stdout.readline().strip()
        cls.native_path=os.environ['PATH']

    @classmethod
    def tearDownClass(cls):
        cls.x.terminate();cls.x.wait(timeout=5);cls.x.stdout.close();cls.base.cleanup()

    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(dir=self.base.name);self.root=Path(self.tmp.name)
        self.bin=self.root/'bin';self.bin.mkdir()
        for name, text in [('hp',SOURCE.read_text()),('adb',ADB),('scrcpy',SCRCPY)]:
            path=self.bin/name;path.write_text(text);path.chmod(0o755)
        self.runtime=self.root/'run';self.runtime.mkdir(mode=0o700)
        self.env=dict(os.environ,DISPLAY=self.display,XDG_RUNTIME_DIR=str(self.runtime),
                      PATH=str(self.bin)+':'+self.native_path,MIRROR_CALLS=str(self.root/'calls'))
        self.state=self.runtime/'arch-blueprint/hp/owner.json'

    def tearDown(self):
        self.cmd('off',ok=False)
        self.tmp.cleanup()

    def record(self):return json.loads(self.state.read_text()) if self.state.exists() else {}

    def cmd(self,*args,ok=True,**kw):
        result=subprocess.run([str(self.bin/'hp'),*args],env=self.env,capture_output=True,text=True,timeout=30,**kw)
        if ok:self.assertEqual(result.returncode,0,result.stderr)
        return result

    def no_children(self,record):
        wait(lambda:not hp['alive'](record))
        for value in record.get('children',[]):wait(lambda:not hp['alive'](value))

    def test_off_and_status_never_start_providers_or_create_runtime(self):
        for args in [(),('off',),('--help',)]:
            result=self.cmd(*args);self.assertIn('hp',result.stdout.lower())
        self.assertFalse(self.state.parent.exists());self.assertFalse((self.root/'calls').exists())

    def test_pc_mirroring_requests_physical_screen_off(self):
        self.cmd('on')
        logs=(self.root/'calls').read_text().splitlines()
        scrcpy=[line for line in logs if line.startswith('scrcpy ')]
        self.assertEqual(len(scrcpy),1)
        self.assertIn("'--turn-screen-off'",scrcpy[0])
        self.assertIn("'--select-usb'",scrcpy[0])
        record=self.record()
        self.cmd('off')
        self.no_children(record)

    def test_on_idempotent_status_readonly_and_off_cleans_owned_children(self):
        self.cmd('on');before=self.record();self.assertEqual(before['phase'],'READY')
        calls=(self.root/'calls').read_bytes();self.cmd();self.cmd('on')
        self.assertEqual(self.record()['pid'],before['pid'])
        self.assertEqual((self.root/'calls').read_bytes(),calls)
        self.cmd('off');self.no_children(before);self.assertEqual(self.record()['phase'],'STOPPED')

    def test_unauthorized_and_ambiguous_do_not_start_capture(self):
        for mode in ['unauthorized','more than one device','no permissions','no devices','offline']:
            self.env['MIRROR_MODE']=mode
            result=self.cmd('on',ok=False);self.assertNotEqual(result.returncode,0)
            self.assertIn('UNAVAILABLE',result.stderr);self.no_children(self.record());self.cmd('off')
        self.assertNotIn('scrcpy',(self.root/'calls').read_text())

    def test_ready_does_not_require_legacy_texture_log(self):
        self.env['MIRROR_MODE']='no-log'
        self.cmd('on');record=self.record();self.assertEqual(record['phase'],'READY')
        self.assertIn('HP=ON',self.cmd().stdout)
        self.cmd('off');self.no_children(record)

    def assert_not_ready(self,modes):
        for mode in modes:
            self.env['MIRROR_MODE']=mode
            with subprocess.Popen([str(self.bin/'hp'),'on'],env=self.env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True) as client:
                record=wait(lambda:self.record() if len(self.record().get('children',[]))==2 else None)
                time.sleep(.8);self.assertEqual(self.record()['phase'],'STARTING')
                os.kill(record['pid'],signal.SIGTERM)
                _,err=client.communicate(timeout=10);self.assertNotEqual(client.returncode,0);self.assertIn('UNAVAILABLE',err)
            self.no_children(record);self.cmd('off')

    def test_hidden_first_frame_and_log_without_visible_window_are_not_ready(self):
        self.assert_not_ready(['no-frame','no-window'])

    def test_matching_title_or_pid_alone_is_not_ready(self):
        self.assert_not_ready(['wrong-pid','wrong-title'])

    def test_window_close_stops_server(self):
        self.cmd('on');record=self.record();os.kill(record['children'][1]['pid'],signal.SIGUSR1)
        self.no_children(record)
        self.assertEqual(self.record()['phase'],'STOPPED');self.assertIn('HP=OFF',self.cmd().stdout)

    def test_crashed_worker_children_die_and_explicit_off_recovers(self):
        self.cmd('on');record=self.record();os.kill(record['pid'],signal.SIGKILL);self.no_children(record)
        self.assertIn('UNAVAILABLE',self.cmd(ok=False).stderr);self.cmd('off')
        self.assertIn('HP=OFF',self.cmd().stdout)

    def test_server_crash_stops_capture_and_reports_unavailable(self):
        self.cmd('on');record=self.record();os.kill(record['children'][0]['pid'],signal.SIGKILL)
        self.no_children(record)
        self.assertIn('server USB berhenti',self.cmd(ok=False).stderr);self.cmd('off')

    def test_x_session_exit_stops_all_children(self):
        binary=os.environ.get('MIRROR_XVFB') or shutil.which('Xvfb')
        display=subprocess.Popen([binary,'-displayfd','1','-screen','0','800x900x24','-nolisten','tcp'],
                                 stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
        try:
            self.assertTrue(select.select([display.stdout],[],[],5)[0])
            self.env['DISPLAY']=':'+display.stdout.readline().strip()
            self.cmd('on');record=self.record();display.terminate();display.wait(timeout=5)
            self.no_children(record);self.assertIn('UNAVAILABLE',self.cmd(ok=False).stderr);self.cmd('off')
        finally:
            if display.poll() is None:display.terminate();display.wait(timeout=5)
            display.stdout.close()

    def test_foreign_owner_and_symlink_refused(self):
        # Wait for explicit application readiness; do not snapshot a runner's
        # coreutils launcher/exec transition as the final process identity.
        foreign=subprocess.Popen([sys.executable,'-c','import time; print("ready",flush=True); time.sleep(20)'],
                                 stdout=subprocess.PIPE,text=True)
        try:
            self.assertTrue(select.select([foreign.stdout],[],[],5)[0])
            self.assertEqual(foreign.stdout.readline().strip(),'ready')
            self.state.parent.mkdir(parents=True,mode=0o700)
            record=hp['identity'](foreign.pid);record['phase']='READY'
            self.state.write_text(json.dumps(record))
            self.assertTrue(hp['alive'](record),record)
            result=self.cmd('off',ok=False)
            self.assertIn('asing',result.stderr,dict(before=record,after=hp['identity'](foreign.pid),
                                                   stdout=result.stdout,stderr=result.stderr,code=result.returncode))
            self.assertIsNone(foreign.poll())
            self.state.unlink();self.state.symlink_to(self.root/'elsewhere')
            self.assertIn('symlink',self.cmd('on',ok=False).stderr)
            self.state.unlink()
        finally:foreign.terminate();foreign.wait();foreign.stdout.close()


if __name__=='__main__':unittest.main()
