#!/usr/bin/env bash
# Runs only inside arch-chroot, after ESP/LUKS and native packages exist.
set -Eeuo pipefail
umask 077
[[ $EUID -eq 0 && $# -eq 2 ]] || { echo 'TARGET=REFUSED (requires arch-chroot DISK LUKS-PART)' >&2; exit 2; }
DISK=$1
LUKS=$2
SOURCE=/opt/arch-blueprint-install
[[ -d $SOURCE/.git && -b $LUKS && -e /etc/arch-release ]] || { echo 'TARGET=INVALID_CONTEXT' >&2; exit 2; }
mountpoint -q /boot || { echo 'TARGET=ESP_NOT_MOUNTED' >&2; exit 2; }
UUID=$(cryptsetup luksUUID "$LUKS")
[[ -n $UUID ]] || exit 2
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
say 'Configure root, asyraf and guest (all passwords prompted, never stored)'
if ! id asyraf >/dev/null 2>&1; then useradd -m -u 1000 -U -G wheel -s /bin/bash asyraf; fi
[[ $(id -u asyraf) == 1000 ]] || { echo 'Unexpected asyraf UID' >&2; exit 3; }
if ! id guest >/dev/null 2>&1; then useradd -m -U -s /bin/bash guest; fi
[[ $(id -nG guest) != *wheel* ]] || { echo 'Guest cannot be an administrator' >&2; exit 3; }
chmod 0700 /home/asyraf /home/guest
install -Dm0440 "$SOURCE/desired/host/zenbook/sudoers/10-asyraf-nopasswd" /etc/sudoers.d/10-asyraf-nopasswd
visudo -cf /etc/sudoers.d/10-asyraf-nopasswd
passwd root
passwd asyraf
passwd guest
say 'Configure direct UKI boot using target LUKS UUID'
grep -q '^HOOKS=' /etc/mkinitcpio.conf || { echo 'mkinitcpio.conf missing HOOKS' >&2; exit 4; }
sed -i 's/^HOOKS=.*/HOOKS=(base systemd autodetect microcode modconf kms keyboard sd-vconsole block sd-encrypt filesystems fsck)/' /etc/mkinitcpio.conf
printf 'rd.luks.name=%s=cryptroot rd.luks.options=%s=tpm2-device=auto root=/dev/mapper/cryptroot rw\n' "$UUID" "$UUID" > /etc/kernel/cmdline
mkdir -p /boot/EFI/Linux
for kernel in linux linux-lts; do
    cat > "/etc/mkinitcpio.d/$kernel.preset" <<PRESET
ALL_kver="/boot/vmlinuz-$kernel"
PRESETS=('default')
default_uki="/boot/EFI/Linux/arch-$kernel.efi"
PRESET
done
mkinitcpio -P
[[ -s /boot/EFI/Linux/arch-linux.efi && -s /boot/EFI/Linux/arch-linux-lts.efi ]] || {
    echo 'UKI generation failed' >&2; exit 4;
}
say 'Create Secure Boot key hierarchy and sign direct UKIs'
sbctl create-keys
sbctl sign -s /boot/EFI/Linux/arch-linux.efi
sbctl sign -s /boot/EFI/Linux/arch-linux-lts.efi
echo 'Enrolling keys changes firmware trust. Microsoft and firmware OEM certificates will be kept.'
read -r -p 'Type ENROLL to continue: ' answer
[[ $answer == ENROLL ]] || { echo 'Secure Boot enrollment declined; stop before first reboot' >&2; exit 5; }
sbctl enroll-keys -m -f
efibootmgr -c -d "$DISK" -p 1 -L 'Arch Linux UKI Direct' -l '\EFI\Linux\arch-linux.efi'
systemctl enable NetworkManager.service systemd-timesyncd.service fstrim.timer bluetooth.service
cat > /etc/systemd/zram-generator.conf <<'ZRAM'
[zram0]
zram-size = ram / 2
compression-algorithm = zstd
ZRAM
say 'Stage source checkout in the operator home'
install -d -m 0755 /home/asyraf/projects/arch
cp -a "$SOURCE" /home/asyraf/projects/arch/arch-blueprint
chown -R asyraf:asyraf /home/asyraf/projects
install -d -m 0700 -o asyraf -g asyraf /home/asyraf/.local/state/arch-blueprint-install
touch /home/asyraf/.local/state/arch-blueprint-install/pending
chown asyraf:asyraf /home/asyraf/.local/state/arch-blueprint-install/pending
cat > /home/asyraf/.bash_profile <<'PROFILE'
# First-login handoff; replaced by the canonical profile after reconstruction.
if [[ -z $DISPLAY && -f $HOME/.local/state/arch-blueprint-install/pending ]]; then
    bash "$HOME/projects/arch/arch-blueprint/install" resume
fi
PROFILE
chown asyraf:asyraf /home/asyraf/.bash_profile
install -d -m 0700 /var/lib/arch-blueprint-install
printf 'BOOTSTRAPPED\n' > /var/lib/arch-blueprint-install/phase
printf 'TARGET=PASS\nPOSTBOOT=PENDING\nFIRST_BOOT=REQUIRED\n'
