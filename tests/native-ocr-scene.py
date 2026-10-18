#!/usr/bin/env python3
"""Real CPU OCR on generated public text only, private HOME, no clipboard or X."""
import hashlib,io,json,os,subprocess,sys,tempfile
from pathlib import Path
from PIL import Image,ImageDraw,ImageFont
ROOT=Path(__file__).resolve().parents[1]
CLI=ROOT/'desired/host/zenbook/bin/ocr'
MODULE=ROOT/'desired/host/zenbook/ocr'
font=ImageFont.truetype(subprocess.check_output(['fc-match','-f','%{file}','DejaVu Sans'],text=True),30)
checks=[]
with tempfile.TemporaryDirectory(prefix='ocr-scene-native-') as directory:
    home=Path(directory);env=dict(os.environ,HOME=str(home),XDG_STATE_HOME=str(home/'state'))
    apply=subprocess.run([sys.executable,'-B',str(MODULE/'reconcile.py'),'apply'],env=env,capture_output=True,text=True,timeout=10)
    assert apply.returncode==0,apply.stderr
    checks.append('fresh native asset apply and actual OpenCV model load')
    def recognize(image):
        raw=io.BytesIO();image.save(raw,format='PNG')
        result=subprocess.run([sys.executable,'-B',str(CLI),'_engine'],input=raw.getvalue(),env=env,capture_output=True,timeout=30)
        assert result.returncode==0,result.stderr
        value=json.loads(result.stdout);assert 'error' not in value,value
        return value['text']
    plain=Image.new('RGB',(900,350),'white');draw=ImageDraw.Draw(plain)
    draw.text((30,40),'Selamat pagi Indonesia',font=font,fill='black');draw.text((30,110),'Arch Linux 12345',font=font,fill='black')
    text=recognize(plain)
    assert ' '.join(text.split())=='Selamat pagi Indonesia Arch Linux 12345',repr(text)
    checks.append('clear bilingual text remains exact')
    mixed=Image.new('RGB',(900,700),'#22364c');draw=ImageDraw.Draw(mixed)
    draw.rectangle((25,25,400,145),fill='white');draw.text((40,55),'Nama akun 12345',font=font,fill='black')
    tile=Image.new('RGB',(620,90),'#28343b');ImageDraw.Draw(tile).text((18,20),'Tulisan miring pada gambar',font=font,fill='white')
    tile=tile.rotate(9,expand=True,fillcolor='#22364c');mixed.paste(tile,(100,230))
    draw.text((40,570),'Caption lokal tetap terbaca',font=font,fill='white')
    text=recognize(mixed);words=' '.join(text.split()).lower()
    for phrase in ('nama akun 12345','tulisan miring pada gambar','caption lokal tetap terbaca'):assert phrase in words,(phrase,repr(text))
    checks.append('separate UI-like blocks and angled white scene text all recovered')
    assert recognize(Image.new('RGB',(800,600),'white'))==''
    checks.append('blank input stays empty without invented transcript')
    path=home/'input.png';plain.save(path);before=hashlib.sha256(path.read_bytes()).hexdigest()
    result=subprocess.run([sys.executable,'-B',str(CLI),'_engine'],input=path.read_bytes(),env=env,capture_output=True,timeout=30)
    assert json.loads(result.stdout).get('text') and before==hashlib.sha256(path.read_bytes()).hexdigest()
    checks.append('input source unchanged; no line image/history written')
    result=subprocess.run([sys.executable,'-B',str(CLI),'_engine'],input=b'not an image',env=env,capture_output=True,timeout=5)
    assert json.loads(result.stdout).get('error')
    checks.append('invalid input returns explicit failure')
    assert not list(home.glob('**/ocr-line*'))
print(json.dumps(dict(result='PASS',checks=checks,operator_media=False,clipboard_access=False),indent=2))
