#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../../../.." && pwd -P)
CONFIG_CANONICAL="$SCRIPT_DIR/touchegg.conf"
CONFIG_LIVE="$HOME/.config/touchegg/touchegg.conf"
AUTOSTART_CANONICAL="$REPO_ROOT/desired/host/zenbook/openbox/autostart"
AUTOSTART_LIVE="$HOME/.config/openbox/autostart"

fail() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

preflight() {
    rg -qi "^N: Name=.*touchpad" /proc/bus/input/devices || fail "touchpad capability unavailable"
    for cmd in bash python3 pacman systemctl pgrep cmp rg; do
        command -v "$cmd" >/dev/null || fail "missing command: $cmd"
    done
    python3 - "$CONFIG_CANONICAL" "$AUTOSTART_CANONICAL" <<'PY'
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET
config = ET.parse(sys.argv[1]).getroot()
assert config.tag == "touchégg"
app = config.find("./application[@name='All']")
assert app is not None
expected = {("3", d) for d in ("UP", "DOWN", "LEFT", "RIGHT")} | {("4", d) for d in ("LEFT", "RIGHT")}
actual = {(g.get("fingers"), g.get("direction")) for g in app.findall("gesture")}
assert actual == expected, (actual, expected)
startup = Path(sys.argv[2]).read_text()
assert re.search(r"# BEGIN arch-blueprint Touchégg client lifecycle.*?# END arch-blueprint Touchégg client lifecycle", startup, re.S)
PY
    bash -n -- "$AUTOSTART_CANONICAL" || fail "canonical Openbox autostart syntax invalid"
    [[ -f "$AUTOSTART_LIVE" && ! -L "$AUTOSTART_LIVE" ]] || fail "Openbox live autostart missing"
}

sync_autostart_block() {
    python3 - "$AUTOSTART_CANONICAL" "$AUTOSTART_LIVE" <<'PY'
from pathlib import Path
import re
import shutil
import subprocess
import sys

canonical = Path(sys.argv[1]).read_text()
live_path = Path(sys.argv[2])
live = live_path.read_text()
start = "# BEGIN arch-blueprint Touchégg client lifecycle"
end = "# END arch-blueprint Touchégg client lifecycle"
pattern = re.escape(start) + r".*?" + re.escape(end) + r"\n?"
match = re.search(pattern, canonical, re.S)
if not match:
    raise SystemExit("canonical Touchégg client lifecycle block missing")
block = match.group(0).rstrip("\n")
without = re.sub(pattern, "", live, flags=re.S)
anchor = "# END arch-blueprint Zenbook NumberPad lifecycle\n"
if anchor not in without:
    raise SystemExit("NumberPad lifecycle anchor missing; autostart untouched")
desired = without.replace(anchor, anchor + block + "\n", 1)
subprocess.run(["bash", "-n"], input=desired, text=True, check=True)
if desired != live:
    backup = live_path.with_name("autostart.pre-touchegg-blueprint")
    if not backup.exists():
        shutil.copy2(live_path, backup)
    live_path.write_text(desired)
print("GESTURE_AUTOSTART=PASS")
PY
}

apply() {
    preflight
    local changed=0
    if ! pacman -Qq touchegg wmctrl >/dev/null 2>&1; then
        sudo pacman -S --needed touchegg wmctrl
    fi
    mkdir -p -- "$(dirname -- "$CONFIG_LIVE")"
    if [[ ! -f "$CONFIG_LIVE" ]] || ! cmp -s "$CONFIG_CANONICAL" "$CONFIG_LIVE"; then
        if [[ -f "$CONFIG_LIVE" && ! -e "$CONFIG_LIVE.pre-blueprint" ]]; then
            cp -p -- "$CONFIG_LIVE" "$CONFIG_LIVE.pre-blueprint"
        fi
        install -m 0644 -- "$CONFIG_CANONICAL" "$CONFIG_LIVE"
        changed=1
    fi
    sync_autostart_block
    sudo systemctl enable --now touchegg.service
    if [[ -n "${DISPLAY:-}" ]]; then
        if ((changed)); then
            pkill -u "$USER" -f '^touchegg --client$' || true
        fi
        if ! pgrep -u "$USER" -f '^touchegg --client$' >/dev/null; then
            mkdir -p -- "${XDG_CACHE_HOME:-$HOME/.cache}"
            nohup touchegg --client >"${XDG_CACHE_HOME:-$HOME/.cache}/touchegg-client.log" 2>&1 </dev/null &
        fi
    fi
    echo 'OPENBOX_GESTURE_APPLY=PASS'
}

verify() {
    preflight
    pacman -Qq touchegg wmctrl >/dev/null || fail "gesture package missing"
    cmp -s "$CONFIG_CANONICAL" "$CONFIG_LIVE" || fail "gesture config drift"
    bash -n -- "$AUTOSTART_LIVE" || fail "live Openbox autostart syntax invalid"
    python3 - "$AUTOSTART_CANONICAL" "$AUTOSTART_LIVE" <<'PY'
from pathlib import Path
import re
import sys
start = "# BEGIN arch-blueprint Touchégg client lifecycle"
end = "# END arch-blueprint Touchégg client lifecycle"
pattern = re.escape(start) + r".*?" + re.escape(end)
canonical = re.search(pattern, Path(sys.argv[1]).read_text(), re.S)
live = re.search(pattern, Path(sys.argv[2]).read_text(), re.S)
assert canonical is not None and live is not None and canonical.group() == live.group(), "autostart gesture block drift"
PY
    systemctl is-enabled --quiet touchegg.service || fail "Touchégg daemon not enabled"
    systemctl is-active --quiet touchegg.service || fail "Touchégg daemon not active"
    if [[ -n "${DISPLAY:-}" ]]; then
        local count
        count=$(pgrep -u "$USER" -fc '^touchegg --client$' || true)
        [[ "$count" == 1 ]] || fail "expected one Touchégg client, got $count"
        echo 'TOUCHEGG_CLIENT=PASS'
    else
        echo 'TOUCHEGG_CLIENT=DEFERRED_UNTIL_X11'
    fi
    echo 'OPENBOX_GESTURE_VERIFY=PASS'
}

case "${1:-}" in
    apply) [[ $# -eq 1 ]] || exit 64; apply ;;
    verify) [[ $# -eq 1 ]] || exit 64; verify ;;
    *) echo 'Usage: bash desired/host/zenbook/gesture/reconcile.sh {apply|verify}' >&2; exit 64 ;;
esac
