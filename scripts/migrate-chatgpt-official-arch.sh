#!/usr/bin/env bash
# Replace third-party AUR ChatGPT Desktop with OpenAI's signed Arch pacman package.
# Also deploy the accepted Openbox / helpme delta through bounded Git pilots.
set -euo pipefail

REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
STATE="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/chatgpt-official"
UPSTREAM='https://persistent.oaistatic.com/codex-app-prod/linux/install-arch.sh'
# Actual pacman package is chatgpt-bin; CLI executable is /usr/bin/chatgpt.
OFFICIAL_PACKAGE=chatgpt-bin
LOCK_FILE="${XDG_RUNTIME_DIR:-/tmp}/personal-arch-v2-update-pc-${UID}.lock"

fail() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }
case ${1:-} in
    --help|-h)
        printf 'Usage: bash scripts/migrate-chatgpt-official-arch.sh\n'
        printf 'Removes AUR chatgpt-desktop, installs official OpenAI chatgpt-bin,\n'
        printf 'then applies Openbox rc.xml and helpme via rollback pilots.\n'
        exit 0 ;;
    '') ;;
    *) fail "unexpected argument: $1" ;;
esac

for cmd in git curl pacman sudo bash xmllint flock sha256sum cmp install sed openbox grep; do
    command -v "$cmd" >/dev/null 2>&1 || fail "missing dependency: $cmd"
done
[[ "$(uname -m)" == x86_64 ]] || fail 'This Zenbook migration is scoped to Arch x86_64.'
[[ -f "$REPO/.git" || -d "$REPO/.git" ]] || fail 'blueprint Git worktree is missing'
[[ -z "$(git -C "$REPO" status --porcelain=v1)" ]] || fail 'blueprint source worktree is dirty'
[[ "$(git -C "$REPO" rev-parse HEAD)" == "$(git -C "$REPO" rev-parse origin/main)" ]] ||
    fail 'source must be synced to origin/main first; do not mutate installer feature branch'

exec 9>"$LOCK_FILE"
flock -n 9 || fail 'update pc is already running'

# Secure launch intentionally requires face/password before launching ChatGPT.
[[ -f "$HOME/.local/bin/secure-launch" && ! -L "$HOME/.local/bin/secure-launch" ]] ||
    fail 'secure-launch live executable is unavailable'
cmp -s "$REPO/desired/host/zenbook/bin/secure-launch" \
    "$HOME/.local/bin/secure-launch" || fail 'secure-launch drift; refusing to bypass auth'
[[ -f "$HOME/.config/openbox/rc.xml" && ! -L "$HOME/.config/openbox/rc.xml" ]] ||
    fail 'Openbox rc.xml live target is unavailable'
[[ -f "$HOME/bin/helpme" && ! -L "$HOME/bin/helpme" ]] ||
    fail 'helpme live target is unavailable'
bash "$REPO/pilot/openbox-rcxml.sh" validate >/dev/null
bash "$REPO/pilot/helpme.sh" validate >/dev/null
bash "$REPO/pilot/local-workflow-scripts.sh" validate >/dev/null

mkdir -p -m 0700 -- "$STATE"
chmod 0700 -- "$STATE"
installer=$(mktemp -- "$STATE/install-arch.XXXXXXXX.sh")
chmod 0600 -- "$installer"
trap 'rm -f -- "$installer"' EXIT

# A targeted pacman -Q query can match an AUR package's virtual Provides.
# Only an exact installed package NAME proves OpenAI's chatgpt-bin is present.
# No-target -Qq lists the real local package names (not virtual aliases).
is_exact_package_installed() {
    local package=$1
    pacman -Qq | grep -Fx -- "$package" >/dev/null
}

if is_exact_package_installed "$OFFICIAL_PACKAGE"; then
    echo 'OFFICIAL_CHATGPT=ALREADY_INSTALLED'
else
    echo '=== FETCH OFFICIAL OPENAI INSTALLER (before removing AUR) ==='
    curl --proto '=https' --proto-redir '=https' --tlsv1.2 \
        --fail --location --show-error --silent \
        --connect-timeout 15 --max-time 90 \
        --output "$installer" "$UPSTREAM"
    [[ -s "$installer" ]] || fail 'downloaded vendor installer is empty'
    bash -n "$installer" || fail 'vendor installer failed syntax check'
    sha256sum "$installer" >"$STATE/last-installer.sha256"
    echo 'OFFICIAL_INSTALLER_FETCH=PASS'
fi

if is_exact_package_installed chatgpt-desktop; then
    pacman -Q chatgpt-desktop >"$STATE/previous-aur-version.txt"
    echo '=== REMOVE AUR PACKAGE (non-recursive; keep unrelated dependencies) ==='
    sudo pacman -R chatgpt-desktop
    ! is_exact_package_installed chatgpt-desktop || fail 'AUR removal incomplete'
    echo 'AUR_CHATGPT_REMOVED=PASS'
fi

if ! is_exact_package_installed "$OFFICIAL_PACKAGE"; then
    echo '=== INSTALL OFFICIAL CHATGPT (upstream performs a full pacman upgrade) ==='
    # Executing bash on the empty mktemp placeholder returns exit 0:
    # reject it explicitly even when an earlier package probe was wrong.
    [[ -s "$installer" ]] || fail 'official installer missing/empty; refusing no-op install'
    bash -n "$installer" || fail 'official installer syntax invalid'
    if ! sudo bash "$installer"; then
        echo 'ERROR: official install failed. Previous AUR version is recorded in local state.' >&2
        echo 'Recovery requires a deliberate package decision, not automatic AUR fallback.' >&2
        exit 20
    fi
fi

is_exact_package_installed "$OFFICIAL_PACKAGE" || fail "official $OFFICIAL_PACKAGE package not installed"
! is_exact_package_installed chatgpt-desktop || fail 'AUR chatgpt-desktop still installed'
# Upstream may have used a temporary signed bootstrap repository, so its
# sync DB can be unavailable immediately after installation. Installed-package
# identity and file ownership are the correct post-install proof here.
[[ -x /usr/bin/chatgpt ]] || fail '/usr/bin/chatgpt missing or non-executable'
[[ "$(pacman -Qoq /usr/bin/chatgpt)" == "$OFFICIAL_PACKAGE" ]] ||
    fail "chatgpt launcher not owned by official $OFFICIAL_PACKAGE package"
echo 'OFFICIAL_CHATGPT_PACKAGE=PASS'

pilot_apply() {
    local name=$1 values canonical live mode artifact
    values=$(bash "$REPO/pilot/$name.sh" preflight)
    canonical=$(sed -n 's/^canonical=//p' <<<"$values" | head -1)
    live=$(sed -n 's/^live=//p' <<<"$values" | head -1)
    mode=$(sed -n 's/^apply_precondition_mode=//p' <<<"$values" | head -1)
    [[ $canonical == sha256:* && $live == sha256:* && $mode =~ ^[0-7]{3,4}$ ]] ||
        fail "unexpected $name preflight output"
    artifact=$(bash "$REPO/pilot/$name.sh" prepare-rollback \
        --expect-live "$live" --expect-mode "$mode")
    artifact=$(sed -n 's/^rollback_artifact=//p' <<<"$artifact" | head -1)
    [[ -n "$artifact" ]] || fail "missing $name rollback artifact"
    bash "$REPO/pilot/$name.sh" apply \
        --expect-canonical "$canonical" --expect-live "$live" \
        --expect-mode "$mode" --rollback "$artifact"
}

echo '=== APPLY CANONICAL OPENBOX + HELPME WITH ROLLBACK ==='
pilot_apply openbox-rcxml
pilot_apply helpme
bash "$REPO/pilot/local-workflow-scripts.sh" record-current
cmp -s "$REPO/desired/host/zenbook/openbox/rc.xml" "$HOME/.config/openbox/rc.xml" ||
    fail 'Openbox live config differs from canonical'
cmp -s "$REPO/desired/host/zenbook/bin/helpme" "$HOME/bin/helpme" ||
    fail 'helpme live content differs from canonical'

if [[ -n ${DISPLAY:-} ]]; then
    openbox --reconfigure
    echo 'OPENBOX_RECONFIGURE=PASS'
else
    echo 'OPENBOX_RECONFIGURE=DEFERRED_UNTIL_X11_SESSION'
fi
printf 'OFFICIAL_CHATGPT_MIGRATION=PASS\n'
printf 'LAUNCHER=/usr/bin/chatgpt\nHOTKEY=Super+G\n'
