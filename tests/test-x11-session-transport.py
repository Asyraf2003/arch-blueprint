#!/usr/bin/env python3
"""Real private Xvfb regression: abstract-only X stays live after its own path unlinks.
Never removes a host socket, changes desktop settings or reads clipboard/screens.
"""
import importlib.machinery,importlib.util,os,select,shutil,socket,subprocess,sys,unittest
from pathlib import Path
from unittest.mock import patch
sys.dont_write_bytecode=True
ROOT=Path(__file__).resolve().parents[1]
NAMES=('ocr','hp','cast','baca','fokus','zenbook-captions')
MODULES={}
for name in NAMES:
    loader=importlib.machinery.SourceFileLoader('transport_'+name.replace('-','_'),str(ROOT/'desired/host/zenbook/bin'/name))
    spec=importlib.util.spec_from_loader(loader.name,loader);module=importlib.util.module_from_spec(spec);loader.exec_module(module);MODULES[name]=module

class SessionTransport(unittest.TestCase):
    def start_x(self):
        binary=os.environ.get('SESSION_XVFB') or shutil.which('Xvfb')
        if not binary:self.skipTest('native private Xvfb required')
        server=subprocess.Popen([binary,'-displayfd','1','-screen','0','800x600x24','-noreset','-nolisten','tcp'],stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
        self.addCleanup(lambda:server.stdout.close())
        self.addCleanup(lambda:server.wait(timeout=5))
        self.addCleanup(lambda:server.terminate() if server.poll() is None else None)
        self.assertTrue(select.select([server.stdout],[],[],5)[0])
        number=server.stdout.readline().strip();self.assertTrue(number.isdecimal())
        return server,number

    def query_all(self,number,server):
        display=':'+number
        with patch.dict(os.environ,DISPLAY=display):
            for name,module in MODULES.items():
                with self.subTest(provider=name):
                    value=module.display() if name=='ocr' else module.session(display) if name=='fokus' else module.session()
                    if name=='ocr':self.assertIsNone(value)
                    else:
                        start=Path(f'/proc/{server.pid}/stat').read_text().rsplit(')',1)[1].split()[19]
                        expected=f'{server.pid}:{start}'
                        self.assertEqual(value,display+':'+expected if name=='baca' else expected)

    def test_normal_private_X_peer_identity(self):
        server,number=self.start_x();self.query_all(number,server)

    def test_real_X_queries_and_peer_identity_survive_missing_filesystem_socket(self):
        server,number=self.start_x();path=Path('/tmp/.X11-unix/X'+number)
        self.assertTrue(path.is_socket());path.unlink()  # Own fresh fixture ONLY.
        native=subprocess.run(['xset','-display',':'+number,'q'],capture_output=True,text=True,timeout=3)
        self.assertEqual(native.returncode,0,native.stderr)
        self.query_all(number,server)

    def test_filesystem_fallback_keeps_native_peer_identity(self):
        server,number=self.start_x()
        native_socket=socket.socket
        class AbstractRefused(native_socket):
            def connect(self,address):
                if isinstance(address,str) and address.startswith('\0'):
                    raise ConnectionRefusedError('private abstract endpoint disabled for fallback check')
                return super().connect(address)
        with patch.object(socket,'socket',AbstractRefused):self.query_all(number,server)

    def test_stopped_private_server_is_not_a_valid_session(self):
        server,number=self.start_x();server.terminate();server.wait(timeout=5)
        with patch.dict(os.environ,DISPLAY=':'+number):
            for name,module in MODULES.items():
                with self.subTest(provider=name),self.assertRaises((module.Unavailable,OSError)):
                    module.display() if name=='ocr' else module.session(':'+number) if name=='fokus' else module.session()

    def test_remote_and_malformed_display_remain_refused(self):
        for value in ('host:0',':0.1','localhost:0','not-a-display'):
            with patch.dict(os.environ,DISPLAY=value):
                for name,module in MODULES.items():
                    with self.subTest(provider=name,display=value),self.assertRaises(module.Unavailable):
                        module.display() if name=='ocr' else module.session(value) if name=='fokus' else module.session()

if __name__=='__main__':unittest.main(verbosity=2)
