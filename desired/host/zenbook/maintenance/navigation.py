#!/usr/bin/env python3
"""Show native shortcuts using the operator's physical keyboard labels."""
import argparse
from pathlib import Path
import shlex
import xml.etree.ElementTree as ET

NS = {'o': 'http://openbox.org/3.4/rc'}
NAMES = {'W': 'Super', 'C': 'Ctrl', 'A': 'Alt', 'S': 'Shift',
         'Return': 'Enter', 'space': 'Space', 'period': '.', 'plus': '+',
         'Left': '←', 'Right': '→', 'Up': '↑', 'Down': '↓',
         'Escape': 'Esc', 'Print': 'PrtSc'}
# UM3406GA E26502 p40: speaker, volume, keyboard light, display light, display.
# F9/F10 below follow the operator's explicit mute/unmute override.
LAPTOP = {'F21': 'F1 (speaker bisu)', 'XF86AudioMute': 'F1 (speaker bisu)',
          'XF86AudioLowerVolume': 'F2 (volume −)', 'XF86AudioRaiseVolume': 'F3 (volume +)',
          'XF86KbdBrightnessUp': 'F4 (lampu keyboard)',
          'XF86KbdBrightnessDown': 'F4 (lampu keyboard)',
          'XF86MonBrightnessDown': 'F5 (kecerahan −)',
          'XF86MonBrightnessUp': 'F6 (kecerahan +)',
          'XF86Display': 'F7', 'XF86AudioMicMute': 'F9'}
FEATURES = {'kamera': 'Kamera AI', 'audio': 'Mic AI: saya + lawan bicara',
            'teks': 'Teks audio', 'wallpaper': 'Wallpaper', 'bluetooth': 'Bluetooth',
            'baca': 'Mode baca', 'sync': 'Drive Sync', 'hp': 'HP: KDE Connect (clipboard, notif, media, kontrol) + layar Wi-Fi',
            'hotspot': 'Hotspot', 'malam': 'Warna malam', 'server': 'Dev stack lokal (MariaDB, PostgreSQL, project dev)',
            'kbd': 'Lampu keyboard otomatis', 'fokus': 'Fokus', 'vpn': 'VPN'}
LABELS = {'alacritty': 'Terminal', 'thunar': 'File manager', 'obs': 'OBS',
          'zenbook-f10': 'Mic: nyalakan/unmute', 'zenbook-osd mic mute': 'Mic: matikan/mute',
          'zenbook-osd volume toggle': 'Speaker: bisukan / bunyikan',
          'zenbook-osd volume down': 'Volume turun', 'zenbook-osd volume up': 'Volume naik',
          'zenbook-osd screen down': 'Kecerahan turun', 'zenbook-osd screen up': 'Kecerahan naik',
          'zenbook-osd keyboard up': 'Atur lampu keyboard',
          'zenbook-osd keyboard down': 'Atur lampu keyboard',
          'emoji-sticky': 'Pemilih emoji', 'layar next': 'Ganti mode layar',
          'ai dikte toggle': 'Dikte: mulai / berhenti', 'cast on': 'Layar nirkabel',
          'rofi -show drun': 'Buka aplikasi', 'copyq toggle': 'Riwayat clipboard',
          'flameshot full --path ~/media/pictures': 'Screenshot layar penuh',
          'flameshot gui': 'Screenshot area', 'dunstctl history-pop': 'Notifikasi terakhir',
          'dunstctl set-paused toggle': 'Jeda / lanjutkan notifikasi',
          'playerctl next': 'Lagu berikutnya', 'playerctl previous': 'Lagu sebelumnya',
          'playerctl play-pause': 'Putar / jeda', 'systemctl reboot': 'Restart PC',
          'systemctl poweroff': 'Matikan PC', 'systemctl suspend': 'Tidurkan PC',
          'xfce4-accessibility-settings': 'Pengaturan aksesibilitas',
          'xfce4-settings-manager': 'Pengaturan PC', 'orca --replace': 'Pembaca layar',
          'onboard': 'Keyboard di layar', 'kmag': 'Kaca pembesar',
          'remmina': 'Koneksi jarak jauh', 'alacritty -e htop': 'Monitor proses',
          '~/.local/bin/AppFlowy.AppImage': 'AppFlowy'}
APPS = {'brave': 'Brave', 'chromium': 'Chromium', 'spotify': 'Spotify',
        'telegram': 'Telegram', 'whatsapp': 'WhatsApp', 'chatgpt': 'ChatGPT'}
DIRECTIONS = {'left': 'kiri', 'right': 'kanan', 'up': 'atas', 'down': 'bawah'}
ACTIONS = {'Close': 'Tutup jendela', 'ToggleMaximize': 'Maksimalkan / pulihkan jendela',
           'NextWindow': 'Jendela berikutnya', 'PreviousWindow': 'Jendela sebelumnya',
           'ToggleShowDesktop': 'Tampilkan / sembunyikan desktop',
           'Lower': 'Jendela ke belakang', 'FocusToBottom': 'Fokus ke jendela belakang',
           'Unfocus': 'Lepas fokus', 'ShowMenu': 'Menu jendela'}
GUIDES = {
    'PERAWATAN PC': ('update pc --help', 'info pc --help', 'clean pc --help', 'pc help', 'pc-health help'),
    'AUDIO DAN MIC': ('audio help', 'mic help', 'vol help', 'ai help'),
    'JARINGAN': ('wifi help', 'bt help', 'hotspot help', 'vpn help'),
    'SINKRONISASI DAN BACKUP': ('ds help', 'pc vault status', 'pc help'),
    'LAYAR DAN DAYA': ('bat help', 'epp help', 'vram help', 'light help', 'layar help',
                       'oled help', 'baca help', 'fokus help', 'kbd help', 'malam help',
                       'wp help', 'zenbook-lock help'),
    'HP DAN FILE': ('hp help', 'cast help', 'kirim help', 'terima help', 'ocr help'),
    'DEVELOPER DAN APLIKASI': ('maria help', 'sai help', 'secure-launch help', 'ai-launcher help', 'app-lifecycle help', 'nvim-help'),
}


def key_label(alias):
    parts = alias.split('-')
    if 'Mod3' in parts:
        # Copilot firmware supplies Super+Shift; the operator presses Copilot only.
        parts = ['Copilot'] + [part for part in parts if part not in ('W', 'S', 'Mod3')]
    return ' + '.join(LAPTOP.get(part, NAMES.get(part, part.upper() if len(part) == 1 else part))
                      for part in parts)


def command_label(command):
    command = command.replace(str(Path.home()) + '/bin/', '').replace('~/bin/', '')
    command = command.removeprefix('zenbook-shortcut _exec ')
    if command == 'zenbook-shortcut _super':
        return None  # Internal observer, not a physical shortcut of its own.
    if command.startswith('zenbook-shortcut '):
        return FEATURES.get(command.split()[-1], 'Kontrol fitur')
    if command in LABELS:
        return LABELS[command]
    args = shlex.split(command)
    if args and Path(args[0]).name == 'secure-launch' and len(args) > 1:
        return APPS.get(args[1], args[1])
    return 'Buka ' + Path(args[0]).stem if args else 'Buka aplikasi'


def action_label(action):
    command = action.find('o:command', NS)
    if command is not None and command.text:
        return command_label(command.text.strip())
    name = action.get('name')
    if name in ('GoToDesktop', 'SendToDesktop'):
        target = action.findtext('o:to', default='', namespaces=NS)
        where = 'sebelah ' + DIRECTIONS[target] if target in DIRECTIONS else target
        return ('Pindah desktop ' if name == 'GoToDesktop' else 'Kirim jendela ke desktop ') + where
    if name == 'MoveResizeTo':
        x = action.findtext('o:x', namespaces=NS)
        y = action.findtext('o:y', namespaces=NS)
        width = action.findtext('o:width', namespaces=NS)
        height = action.findtext('o:height', namespaces=NS)
        if width == height == '50%':
            return 'Jendela seperempat ' + ('kanan' if x == '-0' else 'kiri') + (' bawah' if y == '-0' else ' atas')
        return 'Jendela setengah ' + (('kanan' if x == '-0' else 'kiri') if width == '50%' else ('bawah' if y == '-0' else 'atas'))
    return ACTIONS.get(name, 'Atur jendela')


def main():
    parser = argparse.ArgumentParser(prog='helpme', description='Arah ke shortcut aktif dan bantuan tiap perintah. Penjelasan ada di perintah help masing-masing.')
    parser.add_argument('area', nargs='?', choices=('shortcuts', 'commands'), help='tanpa argumen menampilkan keduanya')
    args = parser.parse_args()
    if args.area == 'commands':
        print_guides()
        return
    config = Path.home() / '.config/openbox/rc.xml'
    root = ET.parse(config).getroot()
    groups = {name: [] for name in ('COPILOT', 'TOMBOL LAPTOP', 'APLIKASI DAN FITUR', 'JENDELA DAN DESKTOP')}
    startup = config.with_name('autostart')
    if startup.is_file() and 'copilot-mode-watch' in startup.read_text():
        groups['COPILOT'].extend([('Copilot', 'Pilih aplikasi AI'),
                                  ('Super + Copilot', 'Ganti mode PC: AI / Default')])
    seen = set()
    for binding in root.findall('.//o:keyboard/o:keybind', NS):
        actions = [value for action in binding.findall('o:action', NS) if (value := action_label(action))]
        if not actions:
            continue
        label = '; '.join(dict.fromkeys(actions))
        raw = binding.get('key', '')
        for alias in raw.split():
            # Generic external-keyboard media bindings are not physical UM3406
            # keys. Show only mapped built-in legends, never invented buttons.
            if alias.startswith('XF86') and alias not in LAPTOP:
                continue
            key = key_label(alias)
            if (key, label) in seen:
                continue
            seen.add((key, label))
            group = ('COPILOT' if 'Mod3' in alias else 'TOMBOL LAPTOP' if alias in LAPTOP or alias.startswith('F')
                     else 'JENDELA DAN DESKTOP' if any(a.get('name') != 'Execute' for a in binding.findall('o:action', NS))
                     else 'APLIKASI DAN FITUR')
            groups[group].append((key, label))
    print('SHORTCUT AKTIF')
    for group, entries in groups.items():
        if entries:
            print('\n' + group)
            for key, label in entries:
                print(f'  {key:30} → {label}')
    if args.area is None:
        print_guides()


def print_guides():
    print('\nBUKA PANDUAN — ketik perintah berikut')
    for group, commands in GUIDES.items():
        print('  ' + group)
        for offset in range(0, len(commands), 2):
            print('    ' + '  '.join(f'{command:25}' for command in commands[offset:offset+2]).rstrip())
        if group == 'SINKRONISASI DAN BACKUP':
            print('    Google Drive : ds on / ds off / ds status')
            print('    Vault backup : pc vault on / pc vault off / pc vault status')
        elif group == 'HP DAN FILE':
            print('    Saklar HP    : Copilot + H (clipboard 2 arah, notif, media, kontrol + layar Wi-Fi; bawaan OFF)')
            print('    Pulih reboot : colok USB -> hp recover -> cabut kabel -> Copilot + H (atau nyalakan Wireless Debugging)')
            print('    Kontrol HP   : hp kde status/on/off | hp wireless status/on/off | hp hub')
        elif group == 'DEVELOPER DAN APLIKASI':
            print('    Dev stack    : Copilot + S (ON: MariaDB+PG; OFF: stop dev stack, Vaultwarden tetap hidup)')
    reference = Path(__file__).resolve().parents[4] / 'docs/76-command-reference.md'
    print('  Buku perintah: less ' + str(reference))
    print('  helpme shortcuts → shortcut saja; helpme commands → daftar panduan saja')


if __name__ == '__main__':
    main()
