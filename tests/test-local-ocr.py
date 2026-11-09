#!/usr/bin/env python3
"""Local OCR contracts: isolated X session, fake providers, no user's screen."""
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

SOURCE=Path(__file__).resolve().parents[1]/'desired/host/zenbook/bin/ocr'
ASSETS=SOURCE.parent.parent/'ocr'
PROVIDER='''#!/usr/bin/python3
import os,pathlib,sys,time
name=pathlib.Path(sys.argv[0]).name;args=sys.argv[1:];root=pathlib.Path(os.environ['OCR_TEST_ROOT'])
with (root/'calls').open('a') as f:f.write(name+' '+repr(args)+'\\n')
mode=os.environ.get('OCR_TEST_MODE','ok')
if name=='setpriv':
 if args[-1:] == ['_engine']:
  import ctypes,json,subprocess
  ctypes.CDLL(None).prctl(1,9)
  child=subprocess.run(['/usr/bin/setpriv','--pdeathsig','KILL','--',str(root/'bin/tesseract'),'stdin','stdout','-l','eng+ind','--psm','3'],input=sys.stdin.buffer.read(),capture_output=True)
  print(json.dumps(dict(text=child.stdout.decode()) if child.returncode==0 else dict(error='provider gagal')))
  sys.exit()
 os.execv('/usr/bin/setpriv',['setpriv',*args])
elif name=='tesseract':
 if args==['--list-langs']:print('eng' if mode=='missing-language' else 'eng\\nind');sys.exit()
 assert args==['stdin','stdout','-l','eng+ind','--psm','3']
 assert os.environ['OMP_THREAD_LIMIT']=='2' and 'TESSDATA_PREFIX' not in os.environ
 if mode=='slow':
  (root/'child').write_text(str(os.getpid()))
  time.sleep(60)
 if mode=='fail':sys.exit(1)
 print('' if mode=='blank' else 'Selamat pagi Indonesia 123')
elif name=='xfce4-screenshooter':
 assert args[:2]==['--region','--save']
 if mode!='cancel':pathlib.Path(args[2]).write_bytes(b'public-fixture')
elif name=='xclip':
 if '-in' in args:(root/'clipboard').write_bytes(sys.stdin.buffer.read())
 else:
  if mode=='clipboard-race':(root/'clipboard').write_bytes(b'new selection')
  sys.stdout.buffer.write((root/'clipboard').read_bytes())
else:raise AssertionError(name)
'''


def wait(fn):
    deadline=time.monotonic()+5
    while time.monotonic()<deadline:
        if fn():return
        time.sleep(.04)
    raise AssertionError('condition timeout')


class OCR(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        binary=os.environ.get('OCR_XVFB') or shutil.which('Xvfb')
        if not binary:raise unittest.SkipTest('Xvfb required')
        cls.x=subprocess.Popen([binary,'-displayfd','1','-screen','0','800x600x24','-nolisten','tcp'],
                               stdout=subprocess.PIPE,stderr=subprocess.DEVNULL,text=True)
        if not select.select([cls.x.stdout],[],[],5)[0]:raise RuntimeError('Xvfb not ready')
        cls.display=':'+cls.x.stdout.readline().strip()

    @classmethod
    def tearDownClass(cls):cls.x.terminate();cls.x.wait(timeout=5);cls.x.stdout.close()

    def setUp(self):
        self.tmp=tempfile.TemporaryDirectory(prefix='ocr-contract-');self.root=Path(self.tmp.name)
        self.bin=self.root/'bin';self.bin.mkdir();self.run_dir=self.root/'run';self.run_dir.mkdir(mode=0o700)
        for name in ['tesseract','xfce4-screenshooter','xclip','setpriv']:
            p=self.bin/name;p.write_text(PROVIDER);p.chmod(0o755)
        (self.bin/'cv2.py').write_text('# fake availability; real inference is covered by native scene tests\n')
        self.home=self.root/'home';model=self.home/'bin/.ocr';model.mkdir(parents=True)
        for name in ('text_detection_en_ppocrv3_2023may.onnx','latin_PP-OCRv5_rec_mobile.onnx','latin-characters.json'):
            shutil.copyfile(ASSETS/name,model/name)
        self.image=self.root/'image with spaces ; $().png';self.image.write_bytes(b'public-fixture')
        self.clip=self.root/'clipboard';self.clip.write_bytes(b'previous selection')
        self.env=dict(os.environ,PYTHONPATH=str(self.bin),HOME=str(self.home),DISPLAY=self.display,XDG_RUNTIME_DIR=str(self.run_dir),
                      PATH=str(self.bin)+':'+os.environ['PATH'],OCR_TEST_ROOT=str(self.root),TESSDATA_PREFIX='/wrong')

    def tearDown(self):self.tmp.cleanup()

    def cmd(self,*args):
        return subprocess.run([sys.executable,'-B',str(SOURCE),*args],env=self.env,capture_output=True,text=True,timeout=10)

    def test_query_and_help_never_capture_or_write_clipboard(self):
        self.assertIn('OCR=READY',self.cmd().stdout);self.assertEqual(self.cmd('--help').returncode,0)
        calls=(self.root/'calls').read_text();self.assertNotIn('screenshooter',calls);self.assertNotIn('xclip',calls)
        self.assertEqual(self.clip.read_bytes(),b'previous selection');self.assertEqual(list(self.run_dir.iterdir()),[])

    def test_file_spaces_shell_symbols_preserved_without_modifying_source(self):
        result=self.cmd(str(self.image));self.assertEqual(result.returncode,0,result.stderr)
        self.assertIn('OCR=COPIED',result.stdout);self.assertEqual(self.clip.read_text(),'Selamat pagi Indonesia 123')
        self.assertEqual(self.image.read_bytes(),b'public-fixture')

    def test_no_text_preserves_clipboard(self):
        self.env['OCR_TEST_MODE']='blank';result=self.cmd(str(self.image))
        self.assertIn('tidak ada tulisan',result.stderr);self.assertEqual(self.clip.read_bytes(),b'previous selection')

    def test_invalid_file_preserves_clipboard(self):
        for path in [self.root,self.root/'missing']:
            self.assertNotEqual(self.cmd(str(path)).returncode,0)
        self.assertEqual(self.clip.read_bytes(),b'previous selection')

    def test_cancel_region_preserves_clipboard_and_removes_private_image(self):
        self.env['OCR_TEST_MODE']='cancel';result=self.cmd('layar')
        self.assertEqual(result.returncode,130,result.stderr);self.assertIn('CANCELLED',result.stdout)
        self.assertEqual(self.clip.read_bytes(),b'previous selection');self.assertEqual(list(self.run_dir.iterdir()),[])

    def test_success_region_is_private_temporary_and_cleaned(self):
        result=self.cmd('layar');self.assertEqual(result.returncode,0,result.stderr)
        self.assertIn('OCR=COPIED',result.stdout);self.assertEqual(list(self.run_dir.iterdir()),[])

    def test_failed_engine_does_not_copy(self):
        self.env['OCR_TEST_MODE']='fail';result=self.cmd(str(self.image))
        self.assertIn('UNAVAILABLE',result.stderr);self.assertEqual(self.clip.read_bytes(),b'previous selection')

    def test_missing_language_is_unavailable_before_capture(self):
        self.env['OCR_TEST_MODE']='missing-language';result=self.cmd('layar')
        self.assertIn('data OCR',result.stderr);self.assertNotIn('screenshooter',(self.root/'calls').read_text())

    def test_clipboard_changed_during_verify_is_not_overwritten_again(self):
        self.env['OCR_TEST_MODE']='clipboard-race';result=self.cmd(str(self.image))
        self.assertIn('clipboard berubah',result.stderr);self.assertEqual(self.clip.read_bytes(),b'new selection')
        self.assertEqual((self.root/'calls').read_text().count("'-in'"),1)

    def test_corrupt_scene_model_fails_before_capture_or_copy(self):
        model=self.home/'bin/.ocr/text_detection_en_ppocrv3_2023may.onnx';model.write_bytes(b'corrupt')
        result=self.cmd('layar');self.assertIn('model deteksi',result.stderr)
        self.assertFalse((self.root/'calls').exists());self.assertEqual(self.clip.read_bytes(),b'previous selection')

    def test_corrupt_recognizer_or_character_map_fails_before_capture(self):
        for name in ('latin_PP-OCRv5_rec_mobile.onnx','latin-characters.json'):
            with self.subTest(asset=name):
                path=self.home/'bin/.ocr'/name;before=path.read_bytes();path.write_bytes(b'corrupt')
                try:
                    result=self.cmd('layar');self.assertIn('model pembaca',result.stderr)
                    self.assertFalse((self.root/'calls').exists());self.assertEqual(self.clip.read_bytes(),b'previous selection')
                finally:path.write_bytes(before)

    def test_whole_scene_timeout_stops_engine_and_its_tesseract(self):
        module=runpy.run_path(str(SOURCE));self.env['OCR_TEST_MODE']='slow'
        with patch.dict(os.environ,self.env,clear=True),self.image.open('rb') as image:
            with self.assertRaisesRegex(module['Unavailable'],'batas waktu'):
                module['native']([sys.executable,str(SOURCE),'_engine'],.4,image=image)
        pid=int((self.root/'child').read_text())
        def gone():
            p=Path(f'/proc/{pid}/stat')
            return not p.exists() or p.read_text().rsplit(')',1)[1].split()[0]=='Z'
        wait(gone);self.assertEqual(self.clip.read_bytes(),b'previous selection')

    def test_no_display_is_unavailable_before_capture(self):
        self.env.pop('DISPLAY');result=self.cmd('layar')
        self.assertIn('X11 lokal',result.stderr);self.assertEqual(self.clip.read_bytes(),b'previous selection')

    def test_bounded_engine_timeout_stops_child(self):
        module=runpy.run_path(str(SOURCE));self.env['OCR_TEST_MODE']='slow'
        with patch.dict(os.environ,self.env,clear=True), self.image.open('rb') as image:
            with self.assertRaisesRegex(module['Unavailable'],'batas waktu'):
                module['native'](['tesseract','stdin','stdout','-l','eng+ind','--psm','3'],.2,image=image)
        pid=int((self.root/'child').read_text());self.assertFalse(Path(f'/proc/{pid}').exists())
        self.assertEqual(self.clip.read_bytes(),b'previous selection')

    def test_ctrl_c_stops_engine_and_preserves_clipboard(self):
        self.interruption(signal.SIGINT)

    def test_killed_parent_cannot_leave_ocr_engine_running(self):
        self.interruption(signal.SIGKILL)

    def interruption(self,sig):
        self.env['OCR_TEST_MODE']='slow'
        with subprocess.Popen([sys.executable,'-B',str(SOURCE),str(self.image)],env=self.env,
                              stdout=subprocess.PIPE,stderr=subprocess.PIPE,text=True) as process:
            wait(lambda:(self.root/'child').exists());pid=int((self.root/'child').read_text())
            os.kill(process.pid,sig);out,err=process.communicate(timeout=5)
            def gone():
                p=Path(f'/proc/{pid}/stat')
                return not p.exists() or p.read_text().rsplit(')',1)[1].split()[0]=='Z'
            wait(gone);self.assertEqual(self.clip.read_bytes(),b'previous selection')
            if sig==signal.SIGINT:self.assertEqual(process.returncode,130,err)


if __name__=='__main__':unittest.main()
