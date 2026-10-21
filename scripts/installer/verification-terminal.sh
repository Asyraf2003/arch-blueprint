#!/usr/bin/env bash
# Keep evidence visible even if verification needs missing inputs or fails.
set -u
set +x
REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)
if bash "$REPO/install" verify --accept; then
    printf '\nVerification complete. Reports remain in ~/.local/state/arch-blueprint-install/.\n'
else
    printf '\nVerification remains incomplete. Correct the reported items, then run bash install verify --accept.\n'
fi
read -r -p 'Press Enter to close this verification terminal: ' _ || :
