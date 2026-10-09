#!/usr/bin/env bash
# Deploy the isolated OSD slice, without switching the active installer branch.
set -euo pipefail
REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
CAN_BIN="$REPO/desired/host/zenbook/bin"
TARGET_BIN="$HOME/bin"
STATE="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint-osd"
CONFIG="$HOME/.config/dunst/dunstrc"

for command_name in dunst dunstctl notify-send wpctl brightnessctl openbox xmllint; do
    command -v "$command_name" >/dev/null 2>&1 || {
        echo "ERROR: missing runtime dependency: $command_name" >&2; exit 1;
    }
done

# Refuse to reverse-promote unrelated ~/bin drift. Only new OSD and helpme are in scope.
for file in "$CAN_BIN"/*; do
    name=${file##*/}
    case "$name" in ds|secure-launch|helpme|zenbook-osd|zenbook-kbd-osd-watch) continue ;; esac
    [[ -f "$TARGET_BIN/$name" && ! -L "$TARGET_BIN/$name" ]] || {
        echo "ERROR: missing managed CLI $name; deployment paused" >&2; exit 2;
    }
    cmp -s -- "$file" "$TARGET_BIN/$name" || {
        echo "ERROR: unrelated ~/bin drift: $name; deployment paused" >&2; exit 2;
    }
done

bash "$REPO/pilot/local-workflow-scripts.sh" validate >/dev/null
bash "$REPO/pilot/openbox-rcxml.sh" validate >/dev/null
bash "$REPO/pilot/openbox-autostart.sh" validate >/dev/null

mkdir -p -- "$STATE" "$HOME/.config/dunst" "$TARGET_BIN"
backup=$(mktemp -d -- "$STATE/backup.XXXXXXXX")
for name in helpme zenbook-osd zenbook-kbd-osd-watch; do
    if [[ -f "$TARGET_BIN/$name" ]]; then
        install -m 0600 -- "$TARGET_BIN/$name" "$backup/$name"
    fi
done
if [[ -f "$CONFIG" ]]; then
    install -m 0600 -- "$CONFIG" "$backup/dunstrc"
fi

for name in helpme zenbook-osd zenbook-kbd-osd-watch; do
    install -m 0755 -- "$CAN_BIN/$name" "$TARGET_BIN/$name"
    cmp -s -- "$CAN_BIN/$name" "$TARGET_BIN/$name"
done
bash "$REPO/pilot/local-workflow-scripts.sh" record-current >/dev/null

install -m 0644 -- "$REPO/desired/host/zenbook/dunst/dunstrc" "$CONFIG"
cmp -s -- "$REPO/desired/host/zenbook/dunst/dunstrc" "$CONFIG"

pilot_apply() {
    local p=$1 output canonical live mode rollback
    output=$(bash "$REPO/pilot/$p.sh" preflight)
    canonical=$(sed -n 's/^canonical=//p' <<<"$output" | head -n 1)
    live=$(sed -n 's/^live=//p' <<<"$output" | head -n 1)
    mode=$(sed -n 's/^apply_precondition_mode=//p' <<<"$output" | head -n 1)
    [[ $canonical == sha256:* && $live == sha256:* && $mode =~ ^[0-7]{3,4}$ ]] || {
        echo "ERROR: unexpected $p pilot preflight format" >&2; return 1;
    }
    rollback=$(bash "$REPO/pilot/$p.sh" prepare-rollback --expect-live "$live" --expect-mode "$mode")
    rollback=$(sed -n 's/^rollback_artifact=//p' <<<"$rollback" | head -n 1)
    [[ -n $rollback ]] || return 1
    bash "$REPO/pilot/$p.sh" apply --expect-canonical "$canonical" \
        --expect-live "$live" --expect-mode "$mode" --rollback "$rollback"
}

pilot_apply openbox-rcxml
pilot_apply openbox-autostart

# Reload an existing daemon (including one started manually for the earlier OSD trial).
if pgrep -u "$USER" -x dunst >/dev/null; then
    dunstctl reload "$CONFIG"
else
    nohup dunst >/dev/null 2>&1 &
fi
openbox --reconfigure

# Openbox autostart only runs at session start. Launch watcher for this session.
if ! pgrep -u "$USER" -f "$TARGET_BIN/zenbook-kbd-osd-watch" >/dev/null 2>&1; then
    nohup "$TARGET_BIN/zenbook-kbd-osd-watch" >"$STATE/keyboard-watch.log" 2>&1 &
fi
sleep 0.25
pgrep -u "$USER" -f "$TARGET_BIN/zenbook-kbd-osd-watch" >/dev/null 2>&1 || {
    printf 'ERROR: keyboard watcher failed to start; check %s/keyboard-watch.log\n' "$STATE" >&2
    exit 1
}
printf 'KEYBOARD_WATCHER=RUNNING\n'

printf 'OSD_DEPLOY=PASS\nBACKUP=%s\n' "$backup"
printf 'CLI, Dunst theme, keyboard watcher, Openbox hotkeys and autostart materialized.\n'
