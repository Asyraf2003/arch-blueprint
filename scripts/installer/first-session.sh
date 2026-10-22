#!/usr/bin/env bash
# One-time authenticated-user handoff. This never enables autologin.
set -Eeuo pipefail
set +x
umask 077
REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)
STATE=$HOME/.local/state/arch-blueprint-install
# shellcheck source=scripts/installer/common.sh
source "$REPO/scripts/installer/common.sh"
first_session_context() {
    load_operator || return 1
    [[ $EUID -ne 0 && $USER == "$TARGET_USERNAME" && $HOME == "$TARGET_HOME" && $(id -u) == "$TARGET_UID" && $(id -g) == "$TARGET_GID" && -n ${DISPLAY:-} ]] || return 1
    [[ -f $STATE/provisioned.done && -f $STATE/first-session.pending && ! -f $STATE/pending ]] || return 1
    [[ $(git -C "$REPO" rev-parse HEAD) == "$(sudo cat /var/lib/arch-blueprint-install/revision)" ]] || return 1
    [[ -z $(git -C "$REPO" status --porcelain) ]]
}
profile_is() {
    local source=$1 destination=$2
    [[ -f $destination && ! -L $destination && $(stat -c '%u:%g:%a' "$destination") == "$TARGET_UID:$TARGET_GID:644" ]] || return 1
    cmp -s -- "$source" "$destination"
}
payloads() {
    python3 "$REPO/scripts/installer/payloads.py" "$1"
}
finalize_payload_profile() {
    local profile=$HOME/.bash_profile staged=$HOME/.bash_profile.canonical
    local bridge=$REPO/scripts/installer/first-login-profile.sh canonical=$REPO/desired/portable/bash/bash_profile
    if payloads verify >/dev/null 2>&1; then
        profile_is "$canonical" "$profile" || {
            printf 'FIRST_SESSION=FAIL: canonical profile is not covered by the final payload receipt.\n' >&2
            return 1
        }
    else
        if profile_is "$bridge" "$profile"; then
            payloads verify-pending || {
                printf 'FIRST_SESSION=FAIL: pre-handoff payload receipt is missing or changed.\n' >&2
                return 1
            }
            profile_is "$canonical" "$staged" || {
                printf 'FIRST_SESSION=FAIL: staged canonical profile differs from the pinned source.\n' >&2
                return 1
            }
            install -m 0644 -- "$staged" "$profile"
        elif ! profile_is "$canonical" "$profile"; then
            printf 'FIRST_SESSION=FAIL: profile differs from both the known bridge and canonical source.\n' >&2
            return 1
        fi
        # With the pending marker removed, materialize writes the final receipt
        # whose path, mode, owner, source revision and hashes describe the live profile.
        payloads apply || return 1
        payloads verify || return 1
        profile_is "$canonical" "$profile" || return 1
    fi
    if [[ -e $staged ]]; then
        profile_is "$canonical" "$staged" || {
            printf 'FIRST_SESSION=FAIL: staged profile changed; preserving it.\n' >&2
            return 1
        }
        rm -- "$staged"
    fi
    rm -f "$STATE/first-session.pending"
}
first_session() {
    if ! first_session_context; then
        printf 'FIRST_SESSION=FAIL: authenticated target or pinned source context differs.\n' >&2
        return 2
    fi
    # Verify the pending receipt, promote its staged canonical profile, then
    # replace that receipt with the final non-pending profile receipt.
    if ! finalize_payload_profile; then
        return 3
    fi
    (
        # The terminal must start after the real canonical Openbox session, including
        # its environment import and existing host lifecycle. No feature file is edited.
        for ((attempt=0; attempt<120; attempt++)); do
            if pgrep -u "$USER" -x openbox >/dev/null; then
                exec alacritty --title 'Arch Blueprint verification' -e /usr/bin/bash \
                    "$REPO/scripts/installer/verification-terminal.sh"
            fi
            sleep 1
        done
        printf 'FIRST_SESSION=PENDING: Openbox did not start; run bash install verify after repairing the session.\n' >&2
    ) &
    exec "$HOME/.local/bin/openbox-session-start"

}
if [[ ${BASH_SOURCE[0]} == "$0" ]]; then first_session; fi
