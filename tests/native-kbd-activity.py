#!/usr/bin/env python3
"""Native XInput2 keyboard-only idle proof on a private synthetic X server."""
import importlib.machinery
import importlib.util
import os
from pathlib import Path
import selectors
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch

sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
loader=importlib.machinery.SourceFileLoader('kbd',str(ROOT/'desired/host/zenbook/bin/kbd'))
spec=importlib.util.spec_from_loader(loader.name,loader);kbd=importlib.util.module_from_spec(spec);loader.exec_module(kbd)
with tempfile.TemporaryDirectory(prefix='kbd-xi2-proof-') as tmp:
    readfd,writefd=os.pipe()
    log=(Path(tmp)/'xvfb.log').open('w')
    child=subprocess.Popen([os.environ.get('FOKUS_XVFB','Xvfb'),'-displayfd',str(writefd),
                            '-screen','0','800x600x24','-nolisten','tcp','-ac'],
                           pass_fds=(writefd,),stdin=subprocess.DEVNULL,stdout=log,stderr=subprocess.STDOUT)
    os.close(writefd);activity=None
    try:
        with os.fdopen(readfd) as pipe:
            selector=selectors.DefaultSelector();selector.register(pipe,selectors.EVENT_READ)
            assert selector.select(8),'Xvfb startup timeout'
            display=':'+pipe.readline().strip();selector.close()
        assert display!=os.environ.get('DISPLAY'),'refuse operator display'
        env=dict(os.environ,DISPLAY=display,XAUTHORITY=str(Path(tmp)/'unused-authority'))
        def run(*args):
            subprocess.run(args,env=env,check=True,stdin=subprocess.DEVNULL,capture_output=True,timeout=5)
        with patch.dict(os.environ,env):
            activity=kbd.KeyboardActivity()
        activity.last=time.monotonic()-31
        assert activity.idle()>=31
        run('xdotool','mousemove','100','100','click','1')
        time.sleep(.1)
        assert activity.idle()>=31,'pointer reset keyboard timer'
        print('native XI2 mouse movement/button does not reset typing timeout PASS')
        run('xdotool','key','a')
        time.sleep(.1)
        assert activity.idle()<.3,'typing did not reset timeout'
        print('native XI2 keypress/release resets timeout without fetching key payload PASS')
        activity.last=time.monotonic()-31
        run('xdotool','keydown','Shift_L')
        time.sleep(.1);assert activity.idle()<.3
        activity.last=time.monotonic()-31
        run('xdotool','keyup','Shift_L')
        time.sleep(.1);assert activity.idle()<.3
        print('native modifier press/release counts as keyboard activity PASS')
        activity.close();activity=None
        with patch.dict(os.environ,DISPLAY=':65530'):
            try:kbd.KeyboardActivity()
            except kbd.Unavailable:pass
            else:raise AssertionError('missing X server was accepted')
        print('missing display reports UNAVAILABLE PASS')
    finally:
        if activity:activity.close()
        child.terminate()
        try:child.wait(timeout=4)
        except subprocess.TimeoutExpired:child.kill();child.wait()
