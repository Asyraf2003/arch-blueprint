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
    [[ -f $STATE/provisioned.done && -f $STATE/first-session.pending && ! -f $STATE/pending ]]
}
first_session() {
    first_session_context || return 2
    # Restore exact canonical login behavior as soon as X successfully starts. A failed
    # startx never reaches here, so its next authenticated login can retry the handoff.
    install -m 0644 "$REPO/desired/portable/bash/bash_profile" "$HOME/.bash_profile"
    rm -f "$STATE/first-session.pending"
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
