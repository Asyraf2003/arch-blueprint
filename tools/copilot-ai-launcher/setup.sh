#!/usr/bin/env bash
# Copilot AI picker for ASUS Zenbook Openbox/X11. No package installation.
set -euo pipefail
repo="$HOME/arch-blueprint"
canonical="$repo/desired/host/zenbook/bin/copilot-mode-watch"
live="$HOME/bin/copilot-mode-watch"
for file in "$canonical" "$live"; do
  [[ -f "$file" && ! -L "$file" ]] || { echo "UNSUPPORTED_FILE=$file" >&2; exit 1; }
done
cmp -s "$canonical" "$live" || { echo 'DRIFT=canonical and live differ. No change.' >&2; exit 1; }
command -v alacritty >/dev/null || { echo 'MISSING=alacritty' >&2; exit 1; }
state="$HOME/.local/state/arch-blueprint"
mkdir -p "$state"
stage="$(mktemp -d "$state/ai-picker-stage.XXXXXX")"
trap 'rm -rf "$stage"' EXIT
cat > "$stage/ai-launcher" <<'PY'
#!/usr/bin/env python3
"""Terminal selector: arrows/Enter; escape to close; GUI detached on launch."""
import curses
import os
from pathlib import Path
import shutil
import subprocess
import sys

ITEMS = ('Claude', 'Antigravity', 'GPT')

def target(name):
    home = Path.home()
    if name == 'Claude':
        binary = shutil.which('claude-desktop')
        if binary:
            return [binary]
    if name == 'Antigravity':
        for candidate in (home / '.local/opt/antigravity/Antigravity',
                          home / 'apps/Antigravity/Antigravity'):
            if candidate.is_file() and os.access(candidate, os.X_OK):
                return [str(candidate)]
        binary = shutil.which('Antigravity') or shutil.which('antigravity')
        if binary:
            return [binary]
    if name == 'GPT':
        gate = home / '.local/bin/secure-launch'
        if gate.is_file() and os.access(gate, os.X_OK) and Path('/usr/bin/chatgpt').is_file():
            return [str(gate), 'chatgpt']
    return None

def select(scr):
    curses.curs_set(0)
    scr.keypad(True)
    idx = 0
    while True:
        scr.erase()
        height, width = scr.getmaxyx()
        if height < 9 or width < 33:
            scr.addnstr(0, 0, 'Perbesar terminal (33x9)', max(1, width-1))
        else:
            y, x = max(1, (height-9)//2), max(0, (width-33)//2)
            scr.addnstr(y, x, 'PILIH APLIKASI AI', width-x-1, curses.A_BOLD)
            for n, name in enumerate(ITEMS):
                label = ('> ' if n == idx else '  ') + name + ('' if target(name) else ' [belum terpasang]')
                scr.addnstr(y+n+2, x, label, width-x-1, curses.A_REVERSE if n == idx else 0)
            scr.addnstr(y+6, x, '↑↓ pilih | Enter buka | Esc batal', width-x-1)
        scr.refresh()
        key = scr.getch()
        if key in (curses.KEY_UP, ord('k')):
            idx = (idx-1) % len(ITEMS)
        elif key in (curses.KEY_DOWN, ord('j')):
            idx = (idx+1) % len(ITEMS)
        elif key in (10, 13, curses.KEY_ENTER):
            return ITEMS[idx]
        elif key in (27, 3):
            return None

def main():
    if sys.argv[1:] == ['--check']:
        for name in ITEMS:
            print(name + '=' + ('READY' if target(name) else 'MISSING'))
        return 0
    if len(sys.argv) != 1 or not sys.stdin.isatty() or not sys.stdout.isatty():
        print('Gunakan menu lewat terminal atau --check', file=sys.stderr)
        return 2
    name = curses.wrapper(select)
    if name is None:
        return 0
    args = target(name)
    if not args:
        print(name + ' belum terpasang. Install dari sumber resmi dahulu.', file=sys.stderr)
        return 1
    subprocess.Popen(args, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                     stderr=subprocess.DEVNULL, close_fds=True, start_new_session=True)
    return 0

if __name__ == '__main__':
    raise SystemExit(main())
PY
python3 - "$canonical" "$stage/copilot-mode-watch" <<'PY'
from pathlib import Path
import ast
import sys
src = Path(sys.argv[1]).read_text()
start = "            if job == 'chatgpt':\n"
stop = "            result=subprocess.run([str(BIN/'pc'),'_toggle'],capture_output=True,\n"
if src.count(start)!=1 or src.count(stop)!=1:
    raise SystemExit('WATCHER_LAYOUT_CHANGED: unchanged')
a, b = src.index(start), src.index(stop, src.index(start))
src = src[:a] + """            if job == 'launcher':
                menu = BIN / 'ai-launcher'
                if not menu.is_file():
                    raise RuntimeError('AI picker missing')
                subprocess.Popen(['alacritty', '-e', str(menu)],
                                 stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL,
                                 stderr=subprocess.DEVNULL, start_new_session=True)
                report('AI_PICKER=OPENED')
                continue
""" + src[b:]
for old, new in (("def queue_chatgpt(reason):", "def queue_launcher(reason):"),
                 ("JOBS.put_nowait('chatgpt')", "JOBS.put_nowait('launcher')"),
                 ("queue_chatgpt('Copilot tap without letter')", "queue_launcher('Copilot tap without letter')")):
    if src.count(old)!=1:
        raise SystemExit('WATCHER_LAYOUT_CHANGED: '+old)
    src=src.replace(old, new, 1)
if "if fired:queue_toggle(" not in src or 'if down-MODIFIERS:tainted=True' not in src:
    raise SystemExit('COPILOT_CHORD_GUARD_MISSING')
ast.parse(src)
Path(sys.argv[2]).write_text(src)
print('PATCH=VALIDATED')
PY
python3 -m py_compile "$stage/ai-launcher" "$stage/copilot-mode-watch"
backup="$(mktemp -d "$state/copilot-ai-picker-backup.XXXXXXXX")"
cp -p "$canonical" "$backup/watcher.canonical"
cp -p "$live" "$backup/watcher.live"
if [[ -e "$HOME/bin/ai-launcher" ]]; then cp -p "$HOME/bin/ai-launcher" "$backup/ai-launcher.previous"; fi
install -m 755 "$stage/ai-launcher" "$HOME/bin/ai-launcher"
install -m 755 "$stage/copilot-mode-watch" "$canonical"
install -m 755 "$stage/copilot-mode-watch" "$live"
# Restart only the exact watcher process, preserving other Copilot bindings.
python3 - "$live" <<'PY'
import os, pathlib, signal, sys
wanted = str(pathlib.Path(sys.argv[1]).resolve())
for p in pathlib.Path('/proc').iterdir():
    if not p.name.isdigit() or int(p.name)==os.getpid():
        continue
    try:
        args=[x.decode(errors='replace') for x in (p/'cmdline').read_bytes().split(b'\0') if x]
        if len(args)>1 and 'python' in pathlib.Path(args[0]).name and str(pathlib.Path(args[1]).resolve())==wanted:
            os.kill(int(p.name),signal.SIGTERM)
    except (FileNotFoundError, PermissionError, ProcessLookupError):
        pass
PY
sleep 0.15
log="$backup/watcher.log"
nohup "$live" >>"$log" 2>&1 </dev/null &
ready=0
for _ in {1..20}; do
  if rg -q 'WATCHER=READY' "$log"; then ready=1; break; fi
  sleep .1
done
if (( ! ready )); then
  cp -p "$backup/watcher.canonical" "$canonical"
  cp -p "$backup/watcher.live" "$live"
  nohup "$live" >>"$backup/rollback.log" 2>&1 </dev/null &
  echo "ROLLBACK=APPLIED BACKUP=$backup" >&2
  exit 1
fi
echo 'MENU_DEPLOYED=PASS'
"$HOME/bin/ai-launcher" --check
printf 'BACKUP=%s\n' "$backup"
echo 'NEXT: test single Copilot, arrows+Enter, then Copilot+V and Super+Copilot.'
