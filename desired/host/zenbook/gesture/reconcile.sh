#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../../../.." && pwd -P)
CONFIG_CANONICAL="$SCRIPT_DIR/touchegg.conf"
CONFIG_LIVE="$HOME/.config/touchegg/touchegg.conf"
AUTOSTART_CANONICAL="$REPO_ROOT/desired/host/zenbook/openbox/autostart-shared"
AUTOSTART_LIVE="$HOME/.config/openbox/autostart"

fail() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

preflight() {
    [[ "$(cat /sys/class/dmi/id/product_name)" == *UM3406GA* ]] || fail "not UM3406GA"
    for cmd in bash python3 pacman systemctl pgrep cmp; do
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
assert "touchegg --client" in startup, "shared startup missing Touchégg client"
PY
    bash -n -- "$AUTOSTART_CANONICAL" || fail "canonical Openbox autostart syntax invalid"
    [[ -f "$AUTOSTART_LIVE" ]] || fail "Openbox live autostart missing"
    if [[ -L "$AUTOSTART_LIVE" ]]; then
        [[ $(readlink -f "$AUTOSTART_LIVE") == "$REPO_ROOT/desired/host/zenbook/openbox/autostart" ]] || fail "foreign Openbox autostart link"
    fi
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
    grep -Eq 'touchegg --client|/usr/local/libexec/arch-blueprint-openbox-shared' "$AUTOSTART_LIVE" || fail "live Openbox startup missing Touchégg launcher"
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
