#!/usr/bin/env bash
set -euo pipefail

# Explicit personal localhost-only Arch development profile; not a background service.
ROOT=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
PACKAGES="$ROOT/desired/portable/dev-db/packages.txt"
RECONCILER="$ROOT/desired/portable/dev-db/reconcile.py"

usage() {
    printf '%s\n' 'Usage: bash scripts/setup-local-dev-db.sh {apply|verify}'
    exit 64
}

[[ $# -eq 1 ]] || usage
[[ -f /etc/arch-release ]] || { echo 'ERROR: requires Arch Linux' >&2; exit 2; }
[[ -r "$PACKAGES" && -r "$RECONCILER" ]] || { echo 'ERROR: missing canonical DB stack files' >&2; exit 2; }

case "$1" in
    apply)
        # Full synchronization prevents an unsupported Arch partial upgrade.
        mapfile -t packages < <(sed -e '/^[[:space:]]*#/d' -e '/^[[:space:]]*$/d' "$PACKAGES")
        (( ${#packages[@]} > 0 )) || { echo 'ERROR: empty package manifest' >&2; exit 2; }
        sudo pacman -Syu --needed -- "${packages[@]}"
        sudo python3 "$RECONCILER" apply
        ;;
    verify)
        sudo python3 "$RECONCILER" verify
        ;;
    *) usage ;;
esac
