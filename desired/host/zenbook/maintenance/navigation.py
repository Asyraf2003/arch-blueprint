#!/usr/bin/env python3
"""Explain actual native shortcut bindings; command manuals stay with each script."""
import argparse
from pathlib import Path
import xml.etree.ElementTree as ET

p=argparse.ArgumentParser(description='Daftar shortcut aktif. Detail fitur tersedia pada PERINTAH help.')
p.add_argument('area',nargs='?',choices=('shortcuts',),default='shortcuts')
a=p.parse_args()
if a.area=='shortcuts':
    print('SHORTCUT AKTIF')
    config=Path.home()/'.config/openbox/rc.xml'
    root=ET.parse(config).getroot()
    ns={'o':'http://openbox.org/3.4/rc'}
    names={'W':'Win','C':'Ctrl','A':'Alt','S':'Shift','Mod3':'Copilot','Return':'Enter','space':'Space','period':'.'}
    labels={'alacritty':'Terminal (projects saat Codex dibuka dari home)','thunar':'File manager','obs':'OBS',
        'zenbook-f10':'Mic: nyalakan/unmute','zenbook-osd mic mute':'Mic: matikan/mute',
        'zenbook-osd volume toggle':'Volume: mute/unmute','zenbook-osd volume down':'Volume turun',
        'zenbook-osd volume up':'Volume naik','zenbook-osd screen down':'Kecerahan turun',
        'zenbook-osd screen up':'Kecerahan naik','zenbook-osd keyboard up':'Lampu keyboard naik',
        'zenbook-osd keyboard down':'Lampu keyboard turun','emoji-sticky':'Pemilih emoji',
        'layar next':'Ganti mode layar','zenbook-shortcut _super':'Deteksi kombinasi Super/Copilot',
        'ai dikte toggle':'Dikte: mulai/berhenti','cast on':'Layar nirkabel',
        'rofi -show drun':'Buka aplikasi','copyq toggle':'Riwayat clipboard',
        'flameshot full --path ~/media/pictures':'Screenshot layar penuh',
        'flameshot gui':'Screenshot area','dunstctl history-pop':'Notifikasi terakhir',
        'dunstctl set-paused toggle':'Jeda/lanjutkan notifikasi'}
    features={'kamera':'Kamera AI','audio':'Audio AI: ANC percakapan','teks':'Teks audio (ditunda)',
        'wallpaper':'Wallpaper','bluetooth':'Bluetooth','baca':'Mode baca','sync':'Drive Sync',
        'hp':'Layar HP','hotspot':'Hotspot','malam':'Warna malam','server':'Server lokal',
        'kbd':'Keyboard otomatis','fokus':'Fokus','vpn':'VPN'}
    for binding in root.findall('.//o:keyboard/o:keybind',ns):
        key=' / '.join('+'.join(names.get(part,part) for part in alias.split('-')) for alias in binding.get('key','').split())
        actions=[]
        for action in binding.findall('o:action',ns):
            command=action.find('o:command',ns)
            label=command.text.strip() if command is not None and command.text else action.get('name','')
            label=label.replace(str(Path.home())+'/bin/','').replace('~/bin/','')
            if label.startswith('zenbook-shortcut '):label=features.get(label.split()[-1],labels.get(label,label))
            else:label=labels.get(label,label.replace('~/.local/bin/secure-launch ', 'Buka ').replace('systemctl ',''))
            actions.append(label)
        print(f'  {key:27} → '+ '; '.join(actions))
