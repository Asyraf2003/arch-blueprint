#!/usr/bin/env bash
# Enable change-driven encrypted backups for the already restored native owner.
set -Eeuo pipefail
set +x
umask 077
[[ $EUID != 0 && $USER == asyraf && $HOME == /home/asyraf ]] || {
    echo 'Run as asyraf without sudo.' >&2; exit 1;
}
blueprint=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
vault="$HOME/projects/vault"
private="$HOME/projects/arch-credentials"
pin=173e218468b7bcb7ceacd3496e656b1f66cef6ca
[[ $(git -C "$vault" remote get-url origin) == https://github.com/Asyraf2003/vault.git ]]
git -C "$vault" diff --quiet
git -C "$vault" diff --cached --quiet
# Recovery clones fetch the implementation pin and main at depth1 separately.
# Complete ancestry before allowing the native data-only fast-forward/push.
if [[ $(git -C "$vault" rev-parse --is-shallow-repository) == true ]]; then
    git -C "$vault" fetch --unshallow origin main
fi
git -C "$vault" merge-base --is-ancestor "$pin" HEAD
git -C "$vault" diff --quiet "$pin" HEAD -- . ':(exclude)backups'
[[ $(gh repo view Asyraf2003/vault --json visibility --jq .visibility) == PRIVATE ]]
[[ -f "$HOME/projects/infrastructure/vaultwarden/data/db.sqlite3" && -f "$private/inputs/vault/identity.txt" ]]
for path in "$vault" "$private" "$HOME/projects/infrastructure/vaultwarden/data" \
            "$HOME/.config/vaultwarden-backup" "$HOME/.config/arch-blueprint/vaultwarden" \
            "$HOME/bin/pc" \
            /etc/systemd/system/vaultwarden-backup.service \
            /etc/systemd/system/vaultwarden-backup.path \
            /etc/systemd/system/vaultwarden-backup-check.timer \
            /usr/local/libexec/arch-blueprint-vaultwarden-backup; do
    [[ ! -L $path ]] || { echo 'Symlink conflict; preserved.' >&2; exit 1; }
done
for key in user.name user.email; do
    if ! git -C "$vault" config --get "$key" >/dev/null; then
        git -C "$vault" config "$key" "$(git -C "$blueprint" config --get "$key")"
    fi
done
mkdir -p "$HOME/.config/vaultwarden-backup" "$HOME/.config/arch-blueprint/vaultwarden"
chmod 700 "$HOME/.config/vaultwarden-backup" "$HOME/.config/arch-blueprint/vaultwarden"
# Only the public age recipient is installed; the identity stays in private inputs.
python3 - "$private/inputs/vault/identity.txt" "$HOME/.config/vaultwarden-backup/recipient.txt" <<'PY'
from pathlib import Path
import subprocess,sys
target=Path(sys.argv[2])
assert not target.is_symlink(), 'Recipient symlink refused'
recipient=subprocess.run(['age-keygen','-y',sys.argv[1]],capture_output=True,check=True).stdout
assert recipient.startswith(b'age1') and len(recipient.splitlines())==1
if target.exists(): assert target.read_bytes()==recipient, 'Existing recipient differs; preserved'
else: target.write_bytes(recipient)
target.chmod(0o600)
PY
config="$HOME/.config/arch-blueprint/vaultwarden/backup.env"
[[ ! -L $config ]]
backup=$(sudo mktemp -d /var/lib/arch-blueprint/vaultwarden-backup-before.XXXXXXXX)
for path in /etc/systemd/system/vaultwarden-backup.service \
            /etc/systemd/system/vaultwarden-backup.path \
            /etc/systemd/system/vaultwarden-backup-check.timer \
            /usr/local/libexec/arch-blueprint-vaultwarden-backup "$config" "$HOME/bin/pc"; do
    if [[ -f $path ]]; then sudo cp -p "$path" "$backup/${path##*/}"; fi
done
cat >"$config" <<EOF
VAULT_REPO=$vault
VAULT_DATA_DIR=$HOME/projects/infrastructure/vaultwarden/data
VAULT_RECIPIENT=$HOME/.config/vaultwarden-backup/recipient.txt
VAULT_BACKUPS_DIR=$vault/backups
VAULT_CREDENTIALS_DIR=$private
VAULT_BACKUP_STATE=/var/lib/arch-blueprint/vaultwarden-backup
EOF
chmod 600 "$config"
source_dir="$blueprint/desired/host/zenbook/vaultwarden"
sudo install -Dm755 "$source_dir/backup-changes.py" /usr/local/libexec/arch-blueprint-vaultwarden-backup
for unit in vaultwarden-backup.service vaultwarden-backup.path vaultwarden-backup-check.timer; do
    sudo install -Dm644 "$source_dir/$unit" "/etc/systemd/system/$unit"
done
# Keep the existing PC mode's backup switch attached to the new native path owner.
install -Dm755 "$blueprint/desired/host/zenbook/bin/pc" "$HOME/bin/pc"
sudo systemctl daemon-reload
if systemctl cat vaultwarden-backup.timer >/dev/null 2>&1; then
    sudo systemctl disable --now vaultwarden-backup.timer
fi
mode=ai
if [[ -f "$HOME/.config/arch-blueprint/pc-mode" ]]; then mode=$(cat "$HOME/.config/arch-blueprint/pc-mode"); fi
case "$mode" in
    ai) sudo systemctl enable --now vaultwarden-backup.path
        sudo systemctl start vaultwarden-backup-check.timer ;;
    off|default) sudo systemctl disable --now vaultwarden-backup.path ;;
    *) echo 'Invalid PC mode; automatic owner not activated.' >&2; exit 1 ;;
esac
printf 'VAULT_BACKUP_MODE=ON_CHANGE; BATCH=120s; ENCRYPT_BEFORE_GITHUB=yes\nROLLBACK=%s\n' "$backup"
