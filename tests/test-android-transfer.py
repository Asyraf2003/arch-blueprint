#!/usr/bin/env python3
"""Native qrcp tests bind loopback only, never launch a browser or touch HOME."""
import contextlib
import io
from html.parser import HTMLParser
import json
import os
import re
from pathlib import Path
import runpy
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import unittest
import urllib.error
import urllib.request
from urllib.parse import urlsplit

ROOT = Path(__file__).resolve().parents[1]
API = runpy.run_path(str(ROOT/'desired/host/zenbook/bin/kirim'))
PROVIDER = os.environ.get('QRCP_TEST_PROVIDER') or shutil.which('qrcp')


class TransferUnit(unittest.TestCase):
    def test_noargs_and_help_never_need_providers_display_or_state(self):
        for args in ([], ['--receive'], ['--help'], ['--receive', '--help']):
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(API['run'](args), 0)

    def test_symlink_paths_and_missing_targets_rejected(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory); (root/'real').write_text('keep')
            (root/'link').symlink_to(root/'real')
            for path in (root/'link', root/'absent'):
                with self.assertRaises(API['Unavailable']): API['checked_path'](path)
            with self.assertRaises(API['Unavailable']): API['checked_path'](root/'real', True)

    def test_address_policy_prefers_hotspot_and_ignores_vpn_docker(self):
        def item(name, ip):
            return {'ifname': name, 'addr_info': [{'family':'inet','scope':'global','local':ip}]}
        candidates = [item('wlp1','192.168.5.2'), item('tailscale0','100.64.0.2'),
                      item('docker0','172.17.0.1'), item('bp-hotspot0','10.42.0.1')]
        self.assertEqual(API['select_address'](candidates, {'tailscale0'}, {'wlp1'}), ('bp-hotspot0','10.42.0.1'))
        self.assertEqual(API['select_address'](candidates[:-1], {'tailscale0'}, {'wlp1'}), ('wlp1','192.168.5.2'))
        with self.assertRaises(API['Unavailable']): API['select_address'](candidates[1:3], set(), set())
        with self.assertRaises(API['Unavailable']): API['select_address']([item('eth0','203.0.113.2')], {'eth0'}, {'eth0'})

    def test_local_qr_decodes_to_exact_url_and_has_no_remote_asset(self):
        try: import cv2
        except ImportError: self.skipTest('native QR proof requires existing OpenCV')
        with tempfile.TemporaryDirectory() as directory:
            url='http://192.168.5.2:49152/send/'+('x'*32)
            page, matrix = API['qr_page'](url, '<test & name>', Path(directory))
            scaled = cv2.resize(matrix, None, fx=8, fy=8, interpolation=cv2.INTER_NEAREST)
            decoded, _, _ = cv2.QRCodeDetector().detectAndDecode(scaled)
            self.assertEqual(decoded, url)
            text=page.read_text()
            self.assertIn('data:image/png;base64,', text)
            self.assertIn('&lt;test &amp; name&gt;', text)
            self.assertNotIn('src="http', text)
            self.assertNotIn('<script', text)


@unittest.skipUnless(PROVIDER, 'set QRCP_TEST_PROVIDER to the reviewed qrcp binary')
class NativeTransfer(unittest.TestCase):
    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(prefix='android-transfer-test.')
        self.addCleanup(self.tmp.cleanup)
        self.root=Path(self.tmp.name)
        self.source=self.root/'chosen file.txt';self.source.write_bytes(b'only this file\x00\xff')
        self.runtime=self.root/'run';self.runtime.mkdir(mode=0o700)
        self.dest=self.root/'destination';self.dest.mkdir()
        self.pages=[];self.children=[];self.urls=[]

    def request(self, url, data=None, headers=None):
        req=urllib.request.Request(url, data=data, headers={'User-Agent':'Mozilla/5.0', **(headers or {})})
        with urllib.request.urlopen(req, timeout=4) as response: return response.read()

    def upload(self, url, files):
        boundary='private-test-boundary'
        body=b''
        for name,data in files:
            body+=b'--'+boundary.encode()+b'\r\nContent-Disposition: form-data; name="files"; filename="'+name.encode()+b'"\r\nContent-Type: application/octet-stream\r\n\r\n'+data+b'\r\n'
        body+=b'--'+boundary.encode()+b'--\r\n'
        return self.request(url, body, {'Content-Type':'multipart/form-data; boundary='+boundary})

    def transfer(self, receive, action, opener=None, duration=5):
        def ready(url, child):
            self.urls.append(url);self.children.append(child)
            action(url, child)
        def page_open(uri):
            self.pages.append(uri)
            if opener:opener(uri)
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            return API['transfer'](self.dest if receive else self.source, receive, 'lo', '127.0.0.1',
                                   self.runtime, PROVIDER, page_open, duration, ready)

    def assert_closed(self):
        for child in self.children:self.assertIsNotNone(child.poll())
        for url in self.urls:
            split=urlsplit(url)
            with socket.socket() as sock:
                sock.settimeout(.3)
                self.assertNotEqual(sock.connect_ex((split.hostname,split.port)),0)
        self.assertEqual(list(self.runtime.iterdir()), [])

    def test_send_integrity_random_token_and_no_lan_qr_endpoint(self):
        def action(url, child):
            self.assertGreaterEqual(len(urlsplit(url).path.rsplit('/',1)[-1]),32)
            origin=url.rsplit('/send/',1)[0]
            for route in ('/qr', '/send/wrong', '/chosen%20file.txt'):
                with self.assertRaises((urllib.error.HTTPError,ValueError)):
                    self.request(origin+route)
            self.assertEqual(self.request(url), self.source.read_bytes())
        self.transfer(False, action)
        self.assertTrue(self.pages[0].startswith('file://'))
        self.assert_closed()

    def test_receive_integrity_collision_and_basename_confinement(self):
        original=self.dest/'same.txt';original.write_bytes(b'preserve outside inbox')
        def action(url, child):
            self.assertIn(b'<form', self.request(url))
            self.upload(url,[('../same.txt',b'one'),('same.txt',b'two'),('.INCOMPLETE',b'three')])
        self.transfer(True, action)
        self.assertEqual(original.read_bytes(),b'preserve outside inbox')
        inbox=next(p for p in self.dest.iterdir() if p.is_dir())
        self.assertFalse((inbox/'.INCOMPLETE').exists())
        self.assertEqual(sorted(p.read_bytes() for p in inbox.iterdir()),[b'one',b'three',b'two'])
        self.assertEqual(inbox.stat().st_mode & 0o777,0o700)
        self.assert_closed()

    def test_upload_form_supports_native_post_without_javascript(self):
        class Form(HTMLParser):
            attrs = None
            def handle_starttag(self,tag,attrs):
                values=dict(attrs)
                if tag=='form' and values.get('id')=='upload-form':self.attrs=values
        def action(url,child):
            form=Form();form.feed(self.request(url).decode())
            self.assertIsNotNone(form.attrs)
            self.assertEqual(form.attrs.get('method','get').lower(),'post')
            self.assertEqual(form.attrs.get('enctype','application/x-www-form-urlencoded'),'multipart/form-data')
            self.assertEqual(form.attrs.get('action'),urlsplit(url).path)
            # A standard browser uses the declared method/encoding even when
            # no script runs. Exercise that same native multipart POST.
            self.upload(url,[('native-form.txt',b'HTML upload without JavaScript')])
        self.transfer(True,action)
        inbox=next(self.dest.iterdir())
        self.assertEqual((inbox/'native-form.txt').read_bytes(),b'HTML upload without JavaScript')
        self.assert_closed()

    def test_interrupt_stops_own_child_and_removes_empty_inbox(self):
        def action(url, child):raise KeyboardInterrupt()
        with self.assertRaises(KeyboardInterrupt):self.transfer(True, action)
        self.assertEqual(list(self.dest.iterdir()),[])
        self.assert_closed()

    def test_browser_failure_never_leaves_listener_or_reports_success(self):
        def opener(uri):
            with urllib.request.urlopen(uri) as page:content=page.read().decode()
            self.urls.append(re.search(r'<code>(http[^<]+)</code>',content).group(1))
            raise OSError('private fake browser failure')
        with self.assertRaises(OSError):self.transfer(False, lambda *_:None, opener=opener)
        self.assert_closed()

    def test_timeout_closes_listener(self):
        with self.assertRaises(API['Unavailable']):self.transfer(False,lambda *_:None,duration=.1)
        self.assert_closed()

    def test_empty_upload_is_not_reported_as_received_file(self):
        with self.assertRaises(API['Unavailable']):
            self.transfer(True, lambda url,child:self.upload(url,[]))
        self.assertEqual(list(self.dest.iterdir()),[])
        self.assert_closed()

    def test_truncated_upload_is_not_success_and_partial_is_retained(self):
        def action(url, child):
            split=urlsplit(url)
            payload=b'--cut\r\nContent-Disposition: form-data; name="files"; filename="partial.bin"\r\n\r\npartial'
            request=(f'POST {split.path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: multipart/form-data; boundary=cut\r\nContent-Length: 10000\r\nConnection: close\r\n\r\n').encode()+payload
            with socket.create_connection((split.hostname,split.port),timeout=2) as sock:
                sock.sendall(request)
                sock.shutdown(socket.SHUT_WR)
        with self.assertRaises(API['Unavailable']):self.transfer(True,action,duration=.5)
        inbox=next(self.dest.iterdir())
        self.assertTrue((inbox/'.INCOMPLETE').exists())
        self.assertTrue((inbox/'partial.bin').exists())
        self.assert_closed()

    def test_killed_controller_does_not_leave_native_listener(self):
        ready=self.root/'parent-death-ready.json'
        code='''import runpy,sys,json
from pathlib import Path
api=runpy.run_path(sys.argv[1])
def ready(url, child):Path(sys.argv[5]).write_text(json.dumps({'url':url,'pid':child.pid}))
api['transfer'](Path(sys.argv[2]),False,'lo','127.0.0.1',Path(sys.argv[3]),sys.argv[4],lambda _:None,30,ready)
'''
        parent=subprocess.Popen([sys.executable,'-B','-c',code,str(ROOT/'desired/host/zenbook/bin/kirim'),
                                 str(self.source),str(self.runtime),PROVIDER,str(ready)],
                                stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        try:
            deadline=time.monotonic()+5
            while not ready.exists() and time.monotonic()<deadline:
                if parent.poll() is not None:break
                time.sleep(.02)
            self.assertTrue(ready.exists())
            split=urlsplit(json.loads(ready.read_text())['url'])
            parent.kill();parent.wait(timeout=3)
            deadline=time.monotonic()+3
            while time.monotonic()<deadline:
                with socket.socket() as sock:
                    sock.settimeout(.2)
                    if sock.connect_ex((split.hostname,split.port))!=0:break
                time.sleep(.02)
            else:self.fail('provider survived killed controller')
        finally:
            if parent.poll() is None:parent.kill();parent.wait(timeout=3)


if __name__=='__main__':
    unittest.main()
