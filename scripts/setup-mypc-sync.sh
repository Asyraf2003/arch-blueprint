#!/usr/bin/env bash
set -euo pipefail
action=${1:-apply}
[[ $# -le 1 && $action =~ ^(apply|verify)$ ]] || { echo 'Usage: setup-mypc-sync.sh [apply|verify]' >&2; exit 64; }
[[ $EUID != 0 ]] || { echo 'Run as the operator, without sudo.' >&2; exit 1; }
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
command -v inotifywait >/dev/null || { echo 'Install native inotify-tools first.' >&2; exit 1; }
targets=("$HOME/.local/bin/mypc-sync" "$HOME/.local/bin/mypc-watch" "$HOME/.local/bin/ds"
         "$HOME/.config/systemd/user/drive-sync.service"
         "$HOME/.config/systemd/user/drive-sync-watch.service"
         "$HOME/.config/systemd/user/drive-sync.timer" "$HOME/.config/user-dirs.dirs")
canonical_target() {
    case ${1##*/} in
        mypc-sync|mypc-watch) printf '%s/desired/host/zenbook/drive-sync/%s' "$repo" "${1##*/}" ;;
        ds) printf '%s/desired/host/zenbook/bin/ds' "$repo" ;;
        user-dirs.dirs) printf '%s/desired/host/zenbook/xdg/user-dirs.dirs' "$repo" ;;
        *) printf '%s/desired/host/zenbook/systemd/user/%s' "$repo" "${1##*/}" ;;
    esac
}
verify_files() {
    local target canonical mode
    for target in "${targets[@]}" "$HOME/.config/openbox/autostart"; do
        if [[ $target == "$HOME/.config/openbox/autostart" ]]; then
            canonical="$repo/desired/host/zenbook/openbox/autostart"
        else
            canonical=$(canonical_target "$target")
        fi
        [[ -f $target ]] || { echo "Missing MYPC file: $target" >&2; return 1; }
        if [[ -L $target ]]; then
            [[ $(readlink -f -- "$target") == "$canonical" ]] || { echo "Foreign link refused: $target" >&2; return 1; }
        fi
        cmp -s "$canonical" "$target" || { echo "MYPC file differs: $target" >&2; return 1; }
        case $target in
            "$HOME/.local/bin/"*|"$HOME/.config/openbox/autostart") mode=755 ;;
            *) mode=644 ;;
        esac
        [[ $(stat -Lc '%a' -- "$target") == "$mode" ]] || { echo "MYPC mode differs: $target (expected $mode)" >&2; return 1; }
    done
}
if [[ $action == verify ]]; then
    verify_files
    echo 'MYPC_FILES_VERIFY=PASS; AUTH_AND_SYNC=SEPARATE'
    exit 0
fi
folder_output=$(python3 -B "$repo/desired/host/zenbook/drive-sync/mypc-sync" paths)
while IFS= read -r folder; do
    [[ ! -L "$folder" ]] || { echo "Symlink refused: $folder" >&2; exit 1; }
    mkdir -p "$folder"
done <<< "$folder_output"
if verify_files >/dev/null 2>&1; then
    echo 'MYPC_FILES=PASS; UNCHANGED; AUTH_AND_SYNC=SEPARATE'
    exit 0
fi
state="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/mypc-sync"
mkdir -p -m 700 "$state"
backup=$(mktemp -d "$state/install.XXXXXX")
install_owned() {
    if [[ -L $3 ]]; then
        [[ $(readlink -f -- "$3") == "$2" ]] || { echo "Foreign link refused: $3" >&2; exit 1; }
    else
        install -Dm"$1" "$2" "$3"
    fi
}
for target in "${targets[@]}"; do
    if [[ -L $target ]]; then
        [[ $(readlink -f -- "$target") == "$(canonical_target "$target")" ]] || { echo "Foreign link refused: $target" >&2; exit 1; }
    fi
    if [[ -f "$target" ]]; then cp -p "$target" "$backup/${target##*/}"; fi
done
# Native manager calls are deliberately deferred: no timers before OAuth + init proof.
install_owned 755 "$repo/desired/host/zenbook/drive-sync/mypc-sync" "$HOME/.local/bin/mypc-sync"
install_owned 755 "$repo/desired/host/zenbook/drive-sync/mypc-watch" "$HOME/.local/bin/mypc-watch"
install_owned 755 "$repo/desired/host/zenbook/bin/ds" "$HOME/.local/bin/ds"
for unit in drive-sync.service drive-sync.timer drive-sync-watch.service; do
    install_owned 644 "$repo/desired/host/zenbook/systemd/user/$unit" "$HOME/.config/systemd/user/$unit"
    cmp "$repo/desired/host/zenbook/systemd/user/$unit" "$HOME/.config/systemd/user/$unit"
done
install_owned 644 "$repo/desired/host/zenbook/xdg/user-dirs.dirs" "$HOME/.config/user-dirs.dirs"
cmp "$repo/desired/host/zenbook/drive-sync/mypc-sync" "$HOME/.local/bin/mypc-sync"
# Use the existing guarded owner for the startx/Openbox entry point.
live="$HOME/.config/openbox/autostart"
canonical="$repo/desired/host/zenbook/openbox/autostart"
if [[ ! -e $live && ! -L $live ]]; then
    install -Dm0755 "$canonical" "$live"
elif ! cmp -s "$canonical" "$live"; then
    [[ -f $live && ! -L $live ]]
    live_hash="sha256:$(sha256sum "$live" | cut -d' ' -f1)"
    canonical_hash="sha256:$(sha256sum "$canonical" | cut -d' ' -f1)"
    mode=$(stat -c '%a' "$live")
    rollback=$(bash "$repo/pilot/openbox-autostart.sh" prepare-rollback \
        --expect-live "$live_hash" --expect-mode "$mode" | sed -n 's/^rollback_artifact=//p')
    bash "$repo/pilot/openbox-autostart.sh" apply --expect-canonical "$canonical_hash" \
        --expect-live "$live_hash" --expect-mode "$mode" --rollback "$rollback"
fi
[[ -L $live ]] || chmod 755 "$live"
verify_files
printf 'MYPC_FILES=PASS\nBACKUP=%s\n' "$backup"
printf '%s\n' 'Files installed only; existing credentials, listings and scheduler preserved.' \
    'Fresh-target authentication and first sync: docs/16-drive-sync-reconstruction.md.'
