#!/usr/bin/env bash
# Run from the real host terminal. No boot/key rotation or Drive reinitialization.
set -Eeuo pipefail
umask 077
export PYTHONDONTWRITEBYTECODE=1
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
if [[ ${1:-} == --help ]]; then
    printf '%s\n' 'Usage: bash scripts/finish-pc-maintenance.sh' \
      'Finishes the reviewed Vaultwarden path migration, captures native managers,' \
      'updates pacman/AUR, then prunes disposable caches while retaining recovery.' \
      'Run as asyraf from the host terminal; sudo and GitHub HTTPS must work.'
    exit 0
fi
[[ $EUID != 0 && "$HOME" == /home/asyraf ]] || { echo 'Run as asyraf, without sudo.' >&2; exit 1; }
[[ $(git -C "$repo" branch --show-current) == main ]] || { echo 'Canonical main required.' >&2; exit 1; }
# These gates precede service/data changes; a failed gate is safe to fix and retry.
systemctl --user show-environment >/dev/null
git -C "$repo" fetch origin main
[[ -z $(git -C "$repo" status --porcelain) ]] || { echo 'Review local Blueprint changes before native apply.' >&2; exit 1; }
git -C "$repo" merge --ff-only origin/main
proof_rc=0; python3 -B "$repo/tests/native-audio-oem.py" || proof_rc=$?
feature_rc=0; "$HOME/bin/update-pc" --features-only || feature_rc=$?
sudo -v
# Package-owned providers from the captured native manifest. Avahi supplies ADB
# discovery; the module hook preserves uptime across future kernel upgrades.
# Enable cleanup for the next boot without running it in this session.
sudo systemctl enable --now avahi-daemon.service
sudo systemctl enable linux-modules-cleanup.service
vault_rc=0; python3 -B "$repo/scripts/migrate-vaultwarden-home.py" || vault_rc=$?
# Native Go state and shell declarations agree for old/new terminals.
go env -w GOPATH="$HOME/projects/development/go" GOBIN="$HOME/projects/development/go/bin" GOMODCACHE="$HOME/projects/development/go/pkg/mod"
update_rc=0; "$HOME/bin/update-pc" || update_rc=$?
clean_rc=0; "$HOME/bin/clean-pc" --yes || clean_rc=$?
"$HOME/bin/update-pc" --check
"$HOME/bin/info-pc" --features
if (( proof_rc || feature_rc || vault_rc || update_rc || clean_rc )); then
    printf 'NATIVE_MAINTENANCE=PARTIAL audio-proof=%s features=%s vault=%s update=%s clean=%s; retain pending rollback and share this output\n' "$proof_rc" "$feature_rc" "$vault_rc" "$update_rc" "$clean_rc"
    exit 1
fi
# Only this task's work backup; real recovery generations are permanent.
rm -f -- "$HOME/.local/state/arch-blueprint/maintenance/20261114/pending-worktrees.tar.gz" \
    "$HOME/.local/state/arch-blueprint/maintenance/20261114/before.bundle" \
    "$HOME/.local/state/arch-blueprint/maintenance/20261114/live-before.tar.gz"
rm -rf -- "$HOME/.local/state/arch-blueprint/maintenance/20261114/pending-final-files"
printf '%s\n' 'NATIVE_MAINTENANCE=PASS' 'Recovery retained. Fresh-machine restore still requires its own proof.'
