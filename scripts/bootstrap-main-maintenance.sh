#!/usr/bin/env bash
# One-time bootstrap: keep Codex's feature worktree, give update-pc its own main.
set -euo pipefail

SOURCE=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
PRIMARY="$HOME/projects/arch/arch-blueprint"
MAIN="$HOME/projects/arch-blueprint-main"
STATE="${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/main-maintenance"
TARGET="$HOME/bin/update-pc"

[[ -e "$SOURCE/.git" && -e "$PRIMARY/.git" ]] || {
    echo 'ERROR: blueprint source/primary checkout not found' >&2; exit 10;
}
[[ "$(git -C "$SOURCE" status --porcelain=v1)" == "" ]] || {
    echo 'ERROR: bootstrap source is dirty; refusing' >&2; exit 12;
}
[[ "$(git -C "$SOURCE" rev-parse HEAD)" == "$(git -C "$SOURCE" rev-parse origin/main)" ]] || {
    echo 'ERROR: source is not at fetched origin/main; fetch and switch the OSD preview first' >&2; exit 13;
}
[[ -f "$TARGET" && ! -L "$TARGET" ]] || {
    echo 'ERROR: live update-pc is missing or not a regular file' >&2; exit 14;
}

if [[ ! -e "$MAIN" ]]; then
    echo '=== CREATE DEDICATED MAIN WORKTREE ==='
    if git -C "$PRIMARY" show-ref --verify --quiet refs/heads/main; then
        git -C "$PRIMARY" worktree add "$MAIN" main
    else
        git -C "$PRIMARY" worktree add -b main "$MAIN" origin/main
    fi
fi

[[ -e "$MAIN/.git" && "$(git -C "$MAIN" branch --show-current)" == main ]] || {
    echo 'ERROR: maintenance path must be a checked-out main worktree' >&2; exit 15;
}
[[ "$(git -C "$MAIN" status --porcelain=v1)" == "" ]] || {
    echo 'ERROR: main maintenance worktree is dirty; refusing' >&2; exit 16;
}

git -C "$MAIN" pull --ff-only origin main
[[ "$(git -C "$MAIN" status --porcelain=v1)" == "" ]] || exit 17

# Fail closed on drift outside update-pc; do not overwrite other operator scripts.
for file in "$MAIN/desired/host/zenbook/bin/"*; do
    name=${file##*/}
    case "$name" in ds|secure-launch|update-pc) continue ;; esac
    [[ -f "$HOME/bin/$name" && ! -L "$HOME/bin/$name" ]] && cmp -s "$file" "$HOME/bin/$name" || {
        printf 'ERROR: unrelated ~/bin drift: %s; fix separately before bootstrap\n' "$name" >&2; exit 18;
    }
done

bash "$MAIN/pilot/update-pc.sh" validate
bash "$MAIN/pilot/local-workflow-scripts.sh" validate

mkdir -p -m 0700 -- "$STATE"
backup=$(mktemp -- "$STATE/update-pc.before.XXXXXXXX")
install -m 0600 -- "$TARGET" "$backup"
mode=$(stat -c '%a' -- "$TARGET")
canonical="sha256:$(sha256sum "$MAIN/desired/host/zenbook/bin/update-pc" | cut -d ' ' -f1)"
live="sha256:$(sha256sum "$TARGET" | cut -d ' ' -f1)"

if [[ "$canonical" != "$live" || "$mode" != 755 ]]; then
    result=$(bash "$MAIN/pilot/update-pc.sh" prepare-rollback --expect-live "$live" --expect-mode "$mode")
    rollback=$(sed -n 's/^rollback_artifact=//p' <<<"$result" | head -n 1)
    [[ -n "$rollback" ]] || { echo 'ERROR: rollback artifact absent' >&2; exit 19; }
    bash "$MAIN/pilot/update-pc.sh" apply \
        --expect-canonical "$canonical" \
        --expect-live "$live" \
        --expect-mode "$mode" \
        --rollback "$rollback"
fi

bash "$MAIN/pilot/local-workflow-scripts.sh" record-current
echo '=== READ-ONLY PROOF ==='
env -u ARCH_BLUEPRINT_REPO "$TARGET" --repo-preflight
printf 'MAIN_MAINTENANCE_BOOTSTRAP=PASS\nBACKUP=%s\n' "$backup"
printf 'Normal update pc now selects %s when Codex uses a feature branch.\n' "$MAIN"
