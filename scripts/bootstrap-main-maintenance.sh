#!/usr/bin/env bash
# Canonical main is the one source; matching live files become links.
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
if [[ ${1:-} == --help ]]; then
    printf '%s\n' 'Usage: bash scripts/bootstrap-main-maintenance.sh' 'Requires canonical main and reviewed matching live files; refuses drift.'
    exit 0
fi
[[ $(git -C "$repo" branch --show-current) == main ]] || { echo 'Expected canonical main' >&2; exit 1; }
python3 -B "$repo/scripts/relocate-development-home.py"
python3 -B "$repo/desired/host/zenbook/maintenance/manage.py" links
"$HOME/bin/update-pc" --check
