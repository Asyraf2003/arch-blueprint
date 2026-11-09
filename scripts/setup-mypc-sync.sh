#!/usr/bin/env bash
set -euo pipefail
[[ $EUID != 0 ]] || { echo 'Run as the operator, without sudo.' >&2; exit 1; }
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
command -v inotifywait >/dev/null || { echo 'Install native inotify-tools first.' >&2; exit 1; }
state="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/mypc-sync"
mkdir -p -m 700 "$state"
backup=$(mktemp -d "$state/install.XXXXXX")
for folder in media music pictures documents videos downloads templates; do
    [[ ! -L "$HOME/$folder" ]] || { echo "Symlink refused: $folder" >&2; exit 1; }
    mkdir -p "$HOME/$folder"
done
for target in "$HOME/.local/bin/mypc-sync" "$HOME/.local/bin/mypc-watch" "$HOME/.local/bin/ds" \
              "$HOME/.config/systemd/user/drive-sync.service" \
              "$HOME/.config/systemd/user/drive-sync-watch.service" \
              "$HOME/.config/systemd/user/drive-sync.timer" \
              "$HOME/.config/user-dirs.dirs"; do
    [[ ! -L "$target" ]] || { echo "Symlink refused: $target" >&2; exit 1; }
    if [[ -f "$target" ]]; then cp -p "$target" "$backup/${target##*/}"; fi
done
# Native manager calls are deliberately deferred: no timers before OAuth + init proof.
install -Dm755 "$repo/desired/host/zenbook/drive-sync/mypc-sync" "$HOME/.local/bin/mypc-sync"
install -Dm755 "$repo/desired/host/zenbook/drive-sync/mypc-watch" "$HOME/.local/bin/mypc-watch"
install -Dm755 "$repo/desired/host/zenbook/bin/ds" "$HOME/.local/bin/ds"
for unit in drive-sync.service drive-sync.timer drive-sync-watch.service; do
    install -Dm644 "$repo/desired/host/zenbook/systemd/user/$unit" "$HOME/.config/systemd/user/$unit"
    cmp "$repo/desired/host/zenbook/systemd/user/$unit" "$HOME/.config/systemd/user/$unit"
done
install -Dm644 "$repo/desired/host/zenbook/xdg/user-dirs.dirs" "$HOME/.config/user-dirs.dirs"
cmp "$repo/desired/host/zenbook/drive-sync/mypc-sync" "$HOME/.local/bin/mypc-sync"
# Use the existing guarded owner for the startx/Openbox entry point.
live="$HOME/.config/openbox/autostart"
canonical="$repo/desired/host/zenbook/openbox/autostart"
if ! cmp -s "$canonical" "$live"; then
    [[ -f $live && ! -L $live ]]
    live_hash="sha256:$(sha256sum "$live" | cut -d' ' -f1)"
    canonical_hash="sha256:$(sha256sum "$canonical" | cut -d' ' -f1)"
    mode=$(stat -c '%a' "$live")
    rollback=$(bash "$repo/pilot/openbox-autostart.sh" prepare-rollback \
        --expect-live "$live_hash" --expect-mode "$mode" | sed -n 's/^rollback_artifact=//p')
    bash "$repo/pilot/openbox-autostart.sh" apply --expect-canonical "$canonical_hash" \
        --expect-live "$live_hash" --expect-mode "$mode" --rollback "$rollback"
fi
printf 'MYPC_FILES=PASS\nBACKUP=%s\n' "$backup"
printf '%s\n' 'Next on the host: systemctl --user stop drive-sync.timer drive-sync.service' \
    'systemctl --user daemon-reload' 'mypc-sync connect' 'mypc-sync init' \
    'mypc-sync dry-run' 'ds on'
