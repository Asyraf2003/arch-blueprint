#!/usr/bin/env bash
# Run this from the real host terminal; sandbox execution cannot reach its managers.
set -euo pipefail
[[ $EUID != 0 ]] || { echo 'Run as asyraf, without sudo.' >&2; exit 1; }
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
python3 "$repo/scripts/set-zenbook-hostname.py"
sudo systemctl enable --now docker.service
python3 "$repo/scripts/setup-vaultwarden-tailscale.py"
if systemctl --user cat drive-sync.service >/dev/null 2>&1; then
    systemctl --user stop drive-sync.timer drive-sync.service
fi
bash "$repo/scripts/setup-mypc-sync.sh"
systemctl --user daemon-reload
if ! "$HOME/.local/bin/mypc-sync" status >/dev/null 2>&1; then
    "$HOME/.local/bin/mypc-sync" connect
fi
"$HOME/.local/bin/mypc-sync" init
"$HOME/.local/bin/mypc-sync" dry-run
systemctl --user start drive-sync.service
systemctl --user start drive-sync.timer
systemctl --user is-active drive-sync.timer
printf '%s\n' 'MYPC_ACTIVATION=PASS' 'Vaultwarden uses the SERVER_URL reported by Tailscale setup.' \
    'If needed, use manage.sh signup to create your first account, then close registration with:' \
    "bash $repo/desired/host/zenbook/vaultwarden/manage.sh up" \
    'Reload the prompt in this terminal with: source ~/.bashrc'
