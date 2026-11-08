#!/usr/bin/env bash
set -euo pipefail
[[ $EUID != 0 ]] || { echo 'Run as the operator, without sudo.' >&2; exit 1; }
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
state="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/mypc-sync"
mkdir -p -m 700 "$state"
backup=$(mktemp -d "$state/install.XXXXXX")
for folder in Documents Media Downloads; do
    [[ ! -L "$HOME/$folder" ]] || { echo "Symlink refused: $folder" >&2; exit 1; }
    mkdir -p "$HOME/$folder"
done
for target in "$HOME/.local/bin/mypc-sync" "$HOME/.local/bin/ds" \
              "$HOME/.config/systemd/user/drive-sync.service" \
              "$HOME/.config/systemd/user/drive-sync.timer"; do
    [[ ! -L "$target" ]] || { echo "Symlink refused: $target" >&2; exit 1; }
    if [[ -f "$target" ]]; then cp -p "$target" "$backup/${target##*/}"; fi
done
# Native manager calls are deliberately deferred: no timers before OAuth + init proof.
install -Dm755 "$repo/desired/host/zenbook/drive-sync/mypc-sync" "$HOME/.local/bin/mypc-sync"
install -Dm755 "$repo/desired/host/zenbook/bin/ds" "$HOME/.local/bin/ds"
for unit in drive-sync.service drive-sync.timer; do
    install -Dm644 "$repo/desired/host/zenbook/systemd/user/$unit" "$HOME/.config/systemd/user/$unit"
    cmp "$repo/desired/host/zenbook/systemd/user/$unit" "$HOME/.config/systemd/user/$unit"
done
cmp "$repo/desired/host/zenbook/drive-sync/mypc-sync" "$HOME/.local/bin/mypc-sync"
printf 'MYPC_FILES=PASS\nBACKUP=%s\n' "$backup"
printf '%s\n' 'Next on the host: systemctl --user stop drive-sync.timer drive-sync.service' \
    'systemctl --user daemon-reload' 'mypc-sync connect' 'mypc-sync init' \
    'mypc-sync dry-run' 'ds on'
