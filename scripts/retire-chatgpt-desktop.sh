#!/usr/bin/env bash
# Retire ChatGPT Desktop on the Zenbook without deleting user profiles.
# Source must be a reviewed clean main worktree; never touch Codex's active branch.
set -euo pipefail

REPO=$(cd -- "$(dirname -- "$0")/.." && pwd -P)
LOCK_FILE="${XDG_RUNTIME_DIR:-/tmp}/personal-arch-v2-update-pc-$UID.lock"

fail() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }
case ${1:-} in
    -h|--help)
        printf 'Usage: bash scripts/retire-chatgpt-desktop.sh\n'
        printf 'Remove ChatGPT Desktop packages, disable Openbox hotkeys, update helpme.\n'
        exit 0 ;;
    '') ;;
    *) fail "unexpected argument: $1" ;;
esac

for cmd in git pacman sudo xmllint flock grep cmp sed openbox; do
    command -v "$cmd" >/dev/null 2>&1 || fail "missing dependency: $cmd"
done

[[ -e "$REPO/.git" ]] || fail "source worktree missing: $REPO"
[[ -z "$(git -C "$REPO" status --porcelain=v1)" ]] || fail 'source worktree is dirty'
[[ "$(git -C "$REPO" rev-parse HEAD)" == "$(git -C "$REPO" rev-parse origin/main)" ]] ||
    fail 'source must be synced to origin/main; Codex installer feature branch remains untouched'

exec 9>"$LOCK_FILE"
flock -n 9 || fail 'update pc is already running'

[[ -f "$HOME/.config/openbox/rc.xml" && ! -L "$HOME/.config/openbox/rc.xml" ]] ||
    fail 'Openbox rc.xml must be a regular non-symlink'
[[ -f "$HOME/bin/helpme" && ! -L "$HOME/bin/helpme" ]] ||
    fail 'helpme must be a regular non-symlink'

# Validate both candidate configurations before uninstalling packages.
bash "$REPO/pilot/openbox-rcxml.sh" validate >/dev/null
bash "$REPO/pilot/helpme.sh" validate >/dev/null
bash "$REPO/pilot/local-workflow-scripts.sh" validate >/dev/null

# 'pacman -Q <name>' may resolve virtual Provides; list real installed names.
exact_installed() {
    local package=$1 all
    all=$(pacman -Qq) || fail 'pacman local package database not readable'
    grep -Fxq -- "$package" <<<"$all"
}

echo '=== REMOVE CHATGPT DESKTOP (PRESERVE USER DATA) ==='
for package in chatgpt-bin chatgpt-desktop; do
    if exact_installed "$package"; then
        sudo pacman -R -- "$package"
        ! exact_installed "$package" || fail "$package removal incomplete"
        printf 'REMOVED=%s\n' "$package"
    fi
done
! exact_installed chatgpt-bin || fail 'chatgpt-bin still installed'
! exact_installed chatgpt-desktop || fail 'chatgpt-desktop still installed'
echo 'CHATGPT_DESKTOP_PACKAGES_ABSENT=PASS'

pilot_apply() {
    local name=$1 values canonical live mode prepared rollback_artifact
    values=$(bash "$REPO/pilot/$name.sh" preflight)
    canonical=$(sed -n 's/^canonical=//p' <<<"$values" | head -1)
    live=$(sed -n 's/^live=//p' <<<"$values" | head -1)
    mode=$(sed -n 's/^apply_precondition_mode=//p' <<<"$values" | head -1)
    [[ $canonical == sha256:* && $live == sha256:* && $mode =~ ^[0-7]{3,4}$ ]] ||
        fail "invalid $name pilot preflight"

    prepared=$(bash "$REPO/pilot/$name.sh" prepare-rollback --expect-live "$live" --expect-mode "$mode")
    rollback_artifact=$(sed -n 's/^rollback_artifact=//p' <<<"$prepared" | head -1)
    [[ -n "$rollback_artifact" ]] || fail "missing $name rollback artifact"

    bash "$REPO/pilot/$name.sh" apply \
        --expect-canonical "$canonical" --expect-live "$live" \
        --expect-mode "$mode" --rollback "$rollback_artifact"
}

echo '=== DEPLOY CANONICAL OPENBOX + HELPME ==='
pilot_apply openbox-rcxml
pilot_apply helpme
bash "$REPO/pilot/local-workflow-scripts.sh" record-current

cmp -s "$REPO/desired/host/zenbook/openbox/rc.xml" "$HOME/.config/openbox/rc.xml" ||
    fail 'Openbox rc.xml canonical/live mismatch'
cmp -s "$REPO/desired/host/zenbook/bin/helpme" "$HOME/bin/helpme" ||
    fail 'helpme canonical/live mismatch'

if [[ -n ${DISPLAY:-} ]]; then
    openbox --reconfigure
    echo 'OPENBOX_RECONFIGURE=PASS'
else
    echo 'OPENBOX_RECONFIGURE=DEFERRED_UNTIL_X11'
fi

# Only report; never delete unverified vendor-owned pacman configuration.
vendor_found=0
for config in /etc/pacman.conf /etc/pacman.d/*.conf; do
    [[ -f "$config" ]] || continue
    if grep -Eq '^[[:space:]]*\[openai-chatgpt\]' "$config"; then
        printf 'VENDOR_REPOSITORY_CONFIG_REVIEW_REQUIRED=%s\n' "$config"
        vendor_found=1
    fi
done
if (( ! vendor_found )); then
    echo 'VENDOR_REPOSITORY_CONFIG=NOT_FOUND_IN_STANDARD_CONFIG'
fi

echo 'CHATGPT_DESKTOP_RETIRE=PASS'
echo 'CHATGPT_DESKTOP_HOTKEY=REMOVED'
echo 'PROFILE_DATA=PRESERVED'
