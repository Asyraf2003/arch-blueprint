#!/usr/bin/env bash
# Idempotent chroot configuration. Storage creation is owned exclusively by iso.sh.
set -Eeuo pipefail
set +x
umask 077
[[ $EUID -eq 0 && $# -eq 2 ]] || { echo 'TARGET=REFUSED (requires arch-chroot DISK LUKS-PART)' >&2; exit 2; }
DISK=$1
LUKS=$2
SOURCE=/opt/arch-blueprint-install
[[ -d $SOURCE/.git && -b $LUKS && -e /etc/arch-release ]] || { echo 'TARGET=INVALID_CONTEXT' >&2; exit 2; }
# shellcheck source=scripts/installer/common.sh
source "$SOURCE/scripts/installer/common.sh"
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
printf 'arch\n' > /etc/hostname
printf '127.0.0.1 localhost\n::1 localhost\n127.0.1.1 arch.localdomain arch\n' > /etc/hosts
say 'Configure root, asyraf and guest (passwords interactive, never stored)'
if ! getent group asyraf >/dev/null; then groupadd -g 1000 asyraf; fi
[[ $(getent group asyraf | cut -d: -f3) == 1000 ]] || { echo 'Unexpected asyraf GID' >&2; exit 3; }
if ! id asyraf >/dev/null 2>&1; then useradd -m -u 1000 -g asyraf -G wheel -s /bin/bash asyraf; fi
[[ $(getent passwd asyraf | cut -d: -f3-7) == '1000:1000::/home/asyraf:/bin/bash' ]] || {
    echo 'Unexpected asyraf identity' >&2; exit 3;
}
usermod -aG wheel asyraf
if ! id guest >/dev/null 2>&1; then useradd -m -U -s /bin/bash guest; fi
[[ $(getent passwd guest | cut -d: -f6-7) == '/home/guest:/bin/bash' ]] || exit 3
if id -nG guest | grep -Eq '(^| )(wheel|sudo|docker|disk|storage)( |$)'; then
    echo 'Guest cannot be an administrator or access privileged groups' >&2; exit 3
fi
chmod 0700 /home/asyraf /home/guest
install -Dm0440 "$SOURCE/desired/host/zenbook/sudoers/10-asyraf-nopasswd" /etc/sudoers.d/10-asyraf-nopasswd
visudo -c
# A successful native password state survives interrupted target configuration.
if [[ $(passwd -S root | awk '{print $2}') != P ]]; then passwd root; fi
if [[ $(passwd -S asyraf | awk '{print $2}') != P ]]; then passwd asyraf; fi
if [[ $(passwd -S guest | awk '{print $2}') != P ]]; then passwd guest; fi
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
mkinitcpio -P
[[ -s /boot/EFI/Linux/arch-linux.efi && -s /boot/EFI/Linux/arch-linux-lts.efi ]] || exit 4
sbctl sign -s /boot/EFI/Linux/arch-linux.efi
sbctl sign -s /boot/EFI/Linux/arch-linux-lts.efi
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
install -d -m 0755 /home/asyraf/projects/arch
# No .git pointer, credential helper, ignored files or token-bearing remote is copied.
if [[ -d /home/asyraf/projects/arch/arch-blueprint.partial ]]; then rm -rf /home/asyraf/projects/arch/arch-blueprint.partial; fi
if [[ ! -e /home/asyraf/projects/arch/arch-blueprint ]]; then
    snapshot_checkout "$SOURCE" /home/asyraf/projects/arch/arch-blueprint.partial
    mv /home/asyraf/projects/arch/arch-blueprint.partial /home/asyraf/projects/arch/arch-blueprint
fi
snapshot_checkout "$SOURCE" /home/asyraf/projects/arch/arch-blueprint
chown -R asyraf:asyraf /home/asyraf/projects
# install -d applies ownership to explicit operands only, not implicit parents.
install -d -m 0700 -o asyraf -g asyraf \
    /home/asyraf/.local /home/asyraf/.local/state \
    /home/asyraf/.local/state/arch-blueprint-install
if [[ ! -f /home/asyraf/.local/state/arch-blueprint-install/provisioned.done ]]; then
    touch /home/asyraf/.local/state/arch-blueprint-install/pending
    chown asyraf:asyraf /home/asyraf/.local/state/arch-blueprint-install/pending
    cat > /home/asyraf/.bash_profile <<'PROFILE'
# First-login handoff. Failure stays resumable and preserves a normal TTY shell.
if [[ -z ${DISPLAY:-} && -f $HOME/.local/state/arch-blueprint-install/pending ]]; then
    bash "$HOME/projects/arch/arch-blueprint/install" resume
fi
[[ -f $HOME/.bashrc ]] && . "$HOME/.bashrc"
PROFILE
    chown asyraf:asyraf /home/asyraf/.bash_profile
fi
atomic_value "$ROOT_STATE/phase" BOOTSTRAPPED
printf 'TARGET=PASS\nPOSTBOOT=PENDING\nFIRST_BOOT=REQUIRED\n'
