#!/usr/bin/env bash
# Idempotent chroot configuration. Storage creation is owned exclusively by iso.sh.
set -Eeuo pipefail
set +x
umask 077
[[ $EUID -eq 0 && $# -eq 2 ]] || { echo 'TARGET=REFUSED (requires arch-chroot DISK LUKS-PART)' >&2; exit 2; }
DISK=$1
LUKS=$2
SOURCE=/opt/arch-blueprint-install
REPO=$SOURCE
[[ -d $SOURCE/.git && -b $LUKS && -e /etc/arch-release ]] || { echo 'TARGET=INVALID_CONTEXT' >&2; exit 2; }
# shellcheck source=scripts/installer/common.sh
source "$SOURCE/scripts/installer/common.sh"
# shellcheck source=scripts/installer/accounts.sh
source "$SOURCE/scripts/installer/accounts.sh"
load_operator
mountpoint -q /boot || { echo 'TARGET=ESP_NOT_MOUNTED' >&2; exit 2; }
ROOT_STATE=/var/lib/arch-blueprint-install
install -d -m 0700 "$ROOT_STATE"
[[ $(cryptsetup luksUUID "$LUKS") == "$(cat /boot/arch-blueprint-install/luks-uuid)" ]] || exit 2
UUID=$(cryptsetup luksUUID "$LUKS")
[[ -n $UUID ]] || exit 2
atomic_value "$ROOT_STATE/luks-uuid" "$UUID"
atomic_value "$ROOT_STATE/root-uuid" "$(cat /boot/arch-blueprint-install/root-uuid)"
atomic_value "$ROOT_STATE/esp-partuuid" "$(cat /boot/arch-blueprint-install/esp-partuuid)"
atomic_value "$ROOT_STATE/revision" "$(git -C "$SOURCE" rev-parse HEAD)"
say() { printf '\n==> %s\n' "$*"; }
say 'Configure clock, locale and host identity'
ln -sfn /usr/share/zoneinfo/Asia/Makassar /etc/localtime
hwclock --systohc
sed -i 's/^#en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' /etc/locale.gen
locale-gen
printf 'LANG=en_US.UTF-8\n' > /etc/locale.conf
printf 'KEYMAP=us\n' > /etc/vconsole.conf
printf '%s\n' "$TARGET_HOSTNAME" > /etc/hostname
printf '127.0.0.1 localhost\n::1 localhost\n127.0.1.1 %s.localdomain %s\n' "$TARGET_HOSTNAME" "$TARGET_HOSTNAME" > /etc/hosts
say "Configure root, $TARGET_USERNAME and guest"
install -d -m 0755 "$(dirname -- "$TARGET_HOME")"
configure_operator
if ! id guest >/dev/null 2>&1; then useradd -m -U -s /bin/bash guest; fi
[[ $(getent passwd guest | cut -d: -f6-7) == '/home/guest:/bin/bash' ]] || exit 3
if id -nG guest | grep -Eq '(^| )(wheel|sudo|docker|disk|storage)( |$)'; then
    echo 'Guest cannot be an administrator or access privileged groups' >&2; exit 3
fi
chmod 0700 "$TARGET_HOME" /home/guest
visudo -c
python3 "$SOURCE/scripts/installer/bootstrap.py" passwords "$ROOT_STATE/credentials"
say 'Configure direct UKI boot using target LUKS UUID'
grep -q '^HOOKS=' /etc/mkinitcpio.conf || { echo 'mkinitcpio.conf missing HOOKS' >&2; exit 4; }
sed -i 's/^HOOKS=.*/HOOKS=(base systemd autodetect microcode modconf kms keyboard sd-vconsole block sd-encrypt filesystems fsck)/' /etc/mkinitcpio.conf
install -d -m 0755 /etc/kernel
printf 'rd.luks.name=%s=cryptroot rd.luks.options=%s=tpm2-device=auto root=/dev/mapper/cryptroot rw\n' "$UUID" "$UUID" > /etc/kernel/cmdline
chmod 0644 /etc/locale.conf /etc/vconsole.conf /etc/hostname /etc/hosts /etc/kernel/cmdline
mkdir -p /boot/EFI/Linux
for kernel in linux linux-lts; do
    cat > "/etc/mkinitcpio.d/$kernel.preset" <<PRESET
ALL_kver="/boot/vmlinuz-$kernel"
PRESETS=('default')
default_uki="/boot/EFI/Linux/arch-$kernel.efi"
PRESET
done
say 'Generate/sign UKIs with native sbctl and mkinitcpio lifecycle'
if [[ ! -e /var/lib/sbctl/keys/db/db.key ]]; then sbctl create-keys; fi
python3 "$SOURCE/scripts/installer/paired_boot.py" config "$ROOT_STATE/credentials"
mkinitcpio -P
[[ -s /boot/EFI/Linux/arch-linux.efi && -s /boot/EFI/Linux/arch-linux-lts.efi ]] || exit 4
sbctl sign -s /boot/EFI/Linux/arch-linux.efi
sbctl sign -s /boot/EFI/Linux/arch-linux-lts.efi
python3 "$SOURCE/scripts/installer/paired_boot.py" enroll "$ROOT_STATE/credentials" "$LUKS"
if [[ ! -f $ROOT_STATE/secureboot-enrolled ]]; then
    [[ $(efi_flag SetupMode) == 1 ]] || { echo 'Firmware left Setup Mode without an enrollment checkpoint; inspect keys before resume' >&2; exit 5; }
    python3 "$SOURCE/scripts/installer/runtime.py" firmware-defaults || {
        echo 'Firmware defaults unavailable; OEM-key retention cannot be proved' >&2; exit 5;
    }
    echo 'Firmware trust will change; Microsoft and firmware OEM certificates are retained.'
    read -r -p 'Type ENROLL to continue: ' answer
    [[ $answer == ENROLL ]] || { echo 'Secure Boot enrollment declined; ISO resume preserves this target' >&2; exit 5; }
    sbctl enroll-keys -m -f
    atomic_value "$ROOT_STATE/secureboot-enrolled" yes
fi
# Match the generated ESP UUID as well as the label/path; an old NVRAM entry
# with the same label on a replaced disk must not suppress creation of this entry.
if ! python3 "$SOURCE/scripts/installer/runtime.py" boot-entry; then
    efibootmgr -c -d "$DISK" -p 1 -L 'Arch Linux UKI Direct' -l '\EFI\Linux\arch-linux.efi'
fi
python3 "$SOURCE/scripts/installer/runtime.py" boot-entry
python3 "$SOURCE/scripts/installer/runtime.py" signatures
systemctl enable NetworkManager.service systemd-timesyncd.service fstrim.timer bluetooth.service
# Native BlueZ policy, preserving other package configuration.
python3 - <<'PY'
import configparser, pathlib
path = pathlib.Path('/etc/bluetooth/main.conf')
conf = configparser.ConfigParser(strict=False)
conf.optionxform = str
conf.read(path)
if not conf.has_section('Policy'):
    conf.add_section('Policy')
conf.set('Policy', 'AutoEnable', 'false')
with path.open('w') as stream:
    conf.write(stream)
PY
cat > /etc/systemd/zram-generator.conf <<'ZRAM'
[zram0]
zram-size = ram / 2
compression-algorithm = zstd
ZRAM
chmod 0644 /etc/systemd/zram-generator.conf
say 'Stage independent committed checkout in the operator home'
install -d -m 0755 "$TARGET_HOME/projects/arch"
# No .git pointer, credential helper, ignored files or token-bearing remote is copied.
if [[ -d "$TARGET_HOME/projects/arch/arch-blueprint.partial" ]]; then rm -rf "$TARGET_HOME/projects/arch/arch-blueprint.partial"; fi
if [[ ! -e "$TARGET_HOME/projects/arch/arch-blueprint" ]]; then
    snapshot_checkout "$SOURCE" "$TARGET_HOME/projects/arch/arch-blueprint.partial"
    mv "$TARGET_HOME/projects/arch/arch-blueprint.partial" "$TARGET_HOME/projects/arch/arch-blueprint"
fi
snapshot_checkout "$SOURCE" "$TARGET_HOME/projects/arch/arch-blueprint"
chown -R "$TARGET_UID:$TARGET_GID" "$TARGET_HOME/projects"
python3 "$SOURCE/scripts/installer/bootstrap.py" handoff "$ROOT_STATE/credentials"
# install -d applies ownership to explicit operands only, not implicit parents.
install -d -m 0700 -o "$TARGET_UID" -g "$TARGET_GID" \
    "$TARGET_HOME/.local" "$TARGET_HOME/.local/state" \
    "$TARGET_HOME/.local/state/arch-blueprint-install"
if [[ ! -f "$TARGET_HOME/.local/state/arch-blueprint-install/provisioned.done" ]]; then
    touch "$TARGET_HOME/.local/state/arch-blueprint-install/pending"
    chown "$TARGET_UID:$TARGET_GID" "$TARGET_HOME/.local/state/arch-blueprint-install/pending"
    cat > "$TARGET_HOME/.bash_profile" <<'PROFILE'
# First-login handoff. Failure stays resumable and preserves a normal TTY shell.
if [[ -z ${DISPLAY:-} && -f $HOME/.local/state/arch-blueprint-install/pending ]]; then
    python3 "$HOME/projects/arch-credentials/start" continue
fi
[[ -f $HOME/.bashrc ]] && . "$HOME/.bashrc"
PROFILE
    chown "$TARGET_UID:$TARGET_GID" "$TARGET_HOME/.bash_profile"
fi
atomic_value "$ROOT_STATE/phase" BOOTSTRAPPED
printf 'TARGET=PASS\nPOSTBOOT=PENDING\nFIRST_BOOT=REQUIRED\n'
