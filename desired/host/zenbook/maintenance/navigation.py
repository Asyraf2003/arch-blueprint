#!/usr/bin/env python3
"""Navigation to actual shortcuts and script manuals."""
import argparse
from pathlib import Path
import xml.etree.ElementTree as ET

p=argparse.ArgumentParser(description='Peta shortcut aktif dan pintu perintah. Detail ada pada SCRIPT --help.')
p.add_argument('area',nargs='?',choices=('all','shortcuts','commands','pc'),default='all')
a=p.parse_args()
if a.area in ('all','pc','commands'):
    print('PC')
    print('  update pc                 → update-pc --help')
    print('  info pc                   → info-pc --help')
    print('  clean pc                  → clean-pc --help')
if a.area in ('all','shortcuts'):
    print('\nSHORTCUT AKTIF')
    config=Path.home()/'.config/openbox/rc.xml'
    root=ET.parse(config).getroot()
    ns={'o':'http://openbox.org/3.4/rc'}
    names={'W':'Win','C':'Ctrl','A':'Alt','S':'Shift','Mod3':'Copilot','Return':'Enter','space':'Space','period':'Period'}
    for binding in root.findall('.//o:keyboard/o:keybind',ns):
        key='+'.join(names.get(part,part) for part in binding.get('key','').split('-'))
        actions=[]
        for action in binding.findall('o:action',ns):
            command=action.find('o:command',ns)
            label=command.text.strip() if command is not None and command.text else action.get('name','')
            actions.append(label.replace(str(Path.home())+'/bin/','').replace('~/bin/',''))
        print(f'  {key:27} → '+ '; '.join(actions))
if a.area in ('all','commands'):
    print('\nMANUAL PERINTAH')
    for f in sorted((Path(__file__).resolve().parent.parent/'bin').iterdir()):
        if f.is_file() and not f.name.startswith('.') and f.name!='helpme':
            print('  '+f.name+' --help')
