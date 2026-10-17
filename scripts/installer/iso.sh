#!/usr/bin/env bash
# Loaded by install only. Resume never dispatches partition/format operations.
TARGET_ROOT=/mnt
ISO_RUNTIME=/run
ISO_EXTRA=(zram-generator tpm2-tss systemd-ukify openssh acpid unzip)
check() {
    [[ -d /run/archiso && -f /etc/arch-release ]] || fail 'Boot official Arch ISO through Ventoy'
    [[ $EUID -eq 0 ]] || fail 'Run as root in ISO'
    [[ -d /sys/firmware/efi/efivars ]] || fail 'UEFI required'
    local model cmd
    model=$(cat /sys/class/dmi/id/product_name 2>/dev/null || :)
    [[ $model == *UM3406GA* ]] || fail "Unexpected hardware: $model"
    for cmd in git lsblk sgdisk partprobe udevadm cryptsetup mkfs.fat mkfs.ext4 pacstrap arch-chroot genfstab efibootmgr od blkid mount findmnt flock sync python3 swapon; do
        need "$cmd"
    done
    [[ -f $REPO/scripts/installer/target.sh && -f $REPO/scripts/installer/postboot.sh ]] || fail 'Incomplete installer checkout'
    [[ -z $(git -C "$REPO" status --porcelain) ]] || fail 'Installer source must be a clean committed checkout'
    info 'PREFLIGHT=PASS (Arch ISO, UM3406GA, UEFI)'
}
setup_mode() {
    [[ $(efi_flag SetupMode) == 1 && $(efi_flag SecureBoot) == 0 ]] ||
        fail 'Set Secure Boot to Setup Mode in UEFI before installing; no disk changed'
}
resolve_packages() {
    mapfile -t NATIVE < <(sed '/^[[:space:]]*#/d; /^[[:space:]]*$/d' "$REPO/desired/host/zenbook/packages/native.txt")
    [[ -n ${NATIVE[0]:-} ]] || fail 'Native package manifest empty'
    pacman -Sp --noconfirm -- "${NATIVE[@]}" "${ISO_EXTRA[@]}" >/dev/null ||
        fail 'Native packages unavailable; refresh the ISO package databases/network before retrying'
    printf 'NATIVE_PACKAGE_COUNT=%s\n' "${#NATIVE[@]}"
}
assert_idle_disk() {
    local name type swapdev bytes topology swaps mounts
    is_block "$DISK" && [[ $DISK == /dev/* ]] || fail 'Invalid block device'
    [[ $(lsblk -dnro TYPE "$DISK") == disk ]] || fail 'Select a whole disk'
    [[ $(lsblk -dnro TRAN "$DISK") != usb ]] || fail 'USB target refused (protect Ventoy/recovery USB)'
    bytes=$(lsblk -bdnro SIZE "$DISK")
    [[ $bytes =~ ^[0-9]+$ ]] && ((bytes >= 68719476736)) || fail 'Disk is smaller than 64 GiB'
    topology=$(lsblk -nrpo NAME,TYPE "$DISK") || fail 'Cannot inspect storage mappings'
    swaps=$(swapon --noheadings --raw --output NAME) || fail 'Cannot inspect active swap'
    mounts=$(lsblk -nrpo MOUNTPOINTS "$DISK") || fail 'Cannot inspect mountpoints'
    [[ -n $topology ]] || fail 'Empty storage topology'
    while read -r name type; do
        case "$type" in crypt|lvm|raid*|md|swap) fail "Active storage mapping: $name ($type)" ;; esac
    done <<< "$topology"
    while read -r swapdev; do
        [[ -z $swapdev ]] && continue
        if lsblk -nrpo NAME "$DISK" | grep -Fxq -- "$swapdev"; then fail 'Selected disk contains active swap'; fi
    done <<< "$swaps"
    if grep -q '[^[:space:]]' <<< "$mounts"; then fail 'Selected disk contains mounted partitions'; fi
}
select_disk() {
    info 'Select a WHOLE DISK to ERASE (no default)'
    lsblk -d -o NAME,PATH,SIZE,MODEL,TRAN,TYPE
    read -r -p 'Disk path: ' DISK
    [[ -n $DISK ]] || fail 'Disk not selected'
    DISK=$(readlink -f -- "$DISK")
    assert_idle_disk
    # Existing installation signatures route to resume, even after postboot failure.
    local labels
    labels=$(lsblk -nrpo PARTLABEL "$DISK") || fail 'Cannot inspect partition labels'
    if grep -Eq '^ARCH-(ESP|LUKS)$' <<< "$labels"; then
        fail 'Blueprint partitions already exist. Use bash install resume; no automatic reformat'
    fi
    lsblk -o NAME,PATH,SIZE,MODEL,FSTYPE,MOUNTPOINTS "$DISK"
    local answer
    read -r -p "Type exactly ERASE $DISK to proceed: " answer
    [[ $answer == "ERASE $DISK" ]] || fail 'Erasure cancelled'
    # Recheck consumers immediately before writes, including after the human prompt.
    assert_idle_disk
}
phase() { atomic_value "$JOURNAL/phase" "$1"; }
prepare_mountpoint() {
    [[ ! -L $TARGET_ROOT ]] || fail "Target mountpoint cannot be a symlink: $TARGET_ROOT"
    local mounts
    mounts=$(findmnt -rn -o TARGET) || fail 'Cannot inspect mounted filesystems'
    ! grep -Eq "^${TARGET_ROOT}(/|$)" <<< "$mounts" || fail "Target mountpoint is busy: $TARGET_ROOT; unmount the previous attempt before ISO resume"
    [[ ! -e /dev/mapper/cryptroot ]] || fail 'cryptroot already exists; close the previous attempt before ISO resume'
    mkdir -p "$TARGET_ROOT"
}
stage_source() {
    local destination=$TARGET_ROOT/opt/arch-blueprint-install
    mkdir -p "$TARGET_ROOT/opt"
    if [[ -d $destination.partial ]]; then rm -rf -- "$destination.partial"; fi
    if [[ ! -e $destination ]]; then
        snapshot_checkout "$REPO" "$destination.partial" || fail 'Snapshot failed'
        mv "$destination.partial" "$destination"
    fi
    snapshot_checkout "$REPO" "$destination" || fail 'Existing target snapshot differs; refusing overwrite'
}
continue_iso() {
    local current
    current=$(cat "$JOURNAL/phase")
    case "$current" in
        ROOT_READY)
            info 'Install/retry native packages with pacstrap'
            pacstrap -K "$TARGET_ROOT" "${NATIVE[@]}" "${ISO_EXTRA[@]}"
            genfstab -U "$TARGET_ROOT" > "$TARGET_ROOT/etc/fstab"
            stage_source
            phase BOOTSTRAPPED
            ;;
        BOOTSTRAPPED|CONFIGURED) ;;
        *) fail 'Interrupted formatting is ambiguous; manual storage recovery required. Resume never reformats.' ;;
    esac
    arch-chroot "$TARGET_ROOT" /usr/bin/bash /opt/arch-blueprint-install/scripts/installer/target.sh "$DISK" "$LUKS"
    phase CONFIGURED
    info 'ARCH_BOOTSTRAP=PASS; firmware and first boot required; NOT yet READY'
    printf 'Enable Secure Boot in UEFI, retain the LUKS passphrase off-machine, then log in as asyraf.\n'
    sync
    umount -R "$TARGET_ROOT"
    cryptsetup close cryptroot
    systemctl reboot --firmware-setup || systemctl reboot
}
install_live() {
    check
    setup_mode
    installer_lock "$ISO_RUNTIME/arch-blueprint-install.lock"
    prepare_mountpoint
    info 'Refresh ISO package databases and check availability before disk writes'
    pacman -Sy --noconfirm
    resolve_packages
    select_disk
    sgdisk --zap-all "$DISK"
    sgdisk -n 1:0:+2G -t 1:ef00 -c 1:ARCH-ESP "$DISK"
    sgdisk -n 2:0:0 -t 2:8309 -c 2:ARCH-LUKS "$DISK"
    partprobe "$DISK"
    udevadm settle
    ESP=$(lsblk -pnro PATH,PARTN "$DISK" | awk '$2==1 {print $1;exit}')
    LUKS=$(lsblk -pnro PATH,PARTN "$DISK" | awk '$2==2 {print $1;exit}')
    is_block "$ESP" && is_block "$LUKS" || fail 'Partition creation failed'
    mkfs.fat -F32 "$ESP"
    local temporary
    temporary=$(mktemp -d "$ISO_RUNTIME/blueprint-esp.XXXXXXXX")
    mount -o umask=022 "$ESP" "$temporary"
    JOURNAL=$temporary/arch-blueprint-install
    mkdir -p "$JOURNAL"
    atomic_value "$JOURNAL/esp-partuuid" "$(blkid -s PARTUUID -o value "$ESP")"
    atomic_value "$JOURNAL/luks-partuuid" "$(blkid -s PARTUUID -o value "$LUKS")"
    atomic_value "$JOURNAL/revision" "$(git -C "$REPO" rev-parse HEAD)"
    phase LUKS_STARTED
    info 'Create LUKS2 passphrase; keep its recovery copy off-machine (never logged)'
    cryptsetup luksFormat --type luks2 --verify-passphrase "$LUKS"
    atomic_value "$JOURNAL/luks-uuid" "$(cryptsetup luksUUID "$LUKS")"
    phase LUKS_READY
    cryptsetup open "$LUKS" cryptroot
    phase ROOT_STARTED
    mkfs.ext4 -F /dev/mapper/cryptroot
    atomic_value "$JOURNAL/root-uuid" "$(blkid -s UUID -o value /dev/mapper/cryptroot)"
    mount /dev/mapper/cryptroot "$TARGET_ROOT"
    mkdir -p "$TARGET_ROOT/boot"
    # Ordinary unmount/remount also works when the ISO /run parent is shared;
    # MS_MOVE below a shared mount is unsupported. The journal is already synced.
    umount "$temporary"
    rmdir "$temporary"
    mount -o umask=022 "$ESP" "$TARGET_ROOT/boot"
    JOURNAL=$TARGET_ROOT/boot/arch-blueprint-install
    phase ROOT_READY
    continue_iso
}
read_journal() {
    local name=$1 value
    [[ -f $JOURNAL/$name && ! -L $JOURNAL/$name ]] || fail "Missing journal field: $name"
    value=$(cat "$JOURNAL/$name")
    [[ $value =~ ^[a-fA-F0-9-]{8,64}$ ]] || fail "Invalid journal identity: $name"
    printf '%s' "$value"
}
resume_mounted() {
    # Same-ISO retry after pacstrap/chroot failure. Adopt only the recorded mounts.
    JOURNAL=$TARGET_ROOT/boot/arch-blueprint-install
    local current expected_luks parent
    mountpoint -q "$TARGET_ROOT/boot" || fail 'Existing root has no mounted journal ESP'
    [[ $(findmnt -nro MAJ:MIN "$TARGET_ROOT") == "$(lsblk -dnro MAJ:MIN /dev/mapper/cryptroot)" ]] || fail 'Existing mount is not cryptroot'
    [[ $(findmnt -nro UUID "$TARGET_ROOT") == "$(read_journal root-uuid)" ]] || fail 'Mounted root identity mismatch'
    ESP=$(findmnt -nro SOURCE "$TARGET_ROOT/boot")
    [[ $(blkid -s PARTUUID -o value "$ESP") == "$(read_journal esp-partuuid)" ]] || fail 'Mounted ESP identity mismatch'
    [[ $(git -C "$REPO" rev-parse HEAD) == "$(read_journal revision)" ]] || fail 'Resume requires original installer commit'
    LUKS=$(cryptsetup status cryptroot | awk '/^[[:space:]]*device:/ {print $2; exit}')
    expected_luks=$(read_journal luks-partuuid)
    [[ $(blkid -s PARTUUID -o value "$LUKS") == "$expected_luks" ]] || fail 'Mounted encrypted partition mismatch'
    [[ $(cryptsetup luksUUID "$LUKS") == "$(read_journal luks-uuid)" ]] || fail 'Mounted LUKS identity mismatch'
    parent=$(lsblk -dnro PKNAME "$LUKS")
    [[ -n $parent && $(lsblk -dnro PKNAME "$ESP") == "$parent" ]] || fail 'Mounted partition topology mismatch'
    DISK=/dev/${parent##*/}
    current=$(cat "$JOURNAL/phase")
    case "$current" in ROOT_READY|BOOTSTRAPPED|CONFIGURED) ;; *) fail 'Ambiguous formatting; resume never formats' ;; esac
    if [[ $current == ROOT_READY ]]; then pacman -Sy --noconfirm; resolve_packages; fi
    continue_iso
}
resume_iso() {
    check
    installer_lock "$ISO_RUNTIME/arch-blueprint-install.lock"
    if mountpoint -q "$TARGET_ROOT"; then
        resume_mounted
        return
    fi
    prepare_mountpoint
    local selected root_uuid revision current temporary expected_esp expected_luks parent
    lsblk -o NAME,PATH,SIZE,PARTLABEL,PARTUUID,FSTYPE,MOUNTPOINTS
    read -r -p 'Existing Blueprint ESP partition path (resume only): ' selected
    [[ -n $selected ]] || fail 'Resume ESP not selected'
    ESP=$(readlink -f -- "$selected")
    is_block "$ESP" && [[ $(lsblk -dnro TYPE "$ESP") == part ]] || fail 'Resume requires an ESP partition'
    [[ $(blkid -s PART_ENTRY_TYPE -o value "$ESP") == c12a7328-f81f-11d2-ba4b-00a0c93ec93b ]] || fail 'Not an EFI system partition'
    [[ $(blkid -s TYPE -o value "$ESP") == vfat ]] || fail 'ESP is not vfat'
    parent=$(lsblk -dnro PKNAME "$ESP")
    DISK=/dev/${parent##*/}
    assert_idle_disk
    temporary=$(mktemp -d "$ISO_RUNTIME/blueprint-esp.XXXXXXXX")
    mount -o ro,nosuid,nodev,noexec "$ESP" "$temporary"
    JOURNAL=$temporary/arch-blueprint-install
    expected_esp=$(read_journal esp-partuuid)
    expected_luks=$(read_journal luks-partuuid)
    revision=$(read_journal revision)
    current=$(cat "$JOURNAL/phase")
    case "$current" in ROOT_READY|BOOTSTRAPPED|CONFIGURED) ;; *) fail 'Ambiguous formatting; resume never formats' ;; esac
    root_uuid=$(read_journal root-uuid)
    [[ $(blkid -s PARTUUID -o value "$ESP") == "$expected_esp" ]] || fail 'ESP identity mismatch'
    [[ $(git -C "$REPO" rev-parse HEAD) == "$revision" ]] || fail 'Resume requires the original installer commit'
    LUKS=$(blkid -t "PARTUUID=$expected_luks" -o device)
    is_block "$LUKS" && [[ $(lsblk -dnro PKNAME "$LUKS") == "$parent" ]] || fail 'Encrypted partition identity/topology mismatch'
    [[ $(cryptsetup luksUUID "$LUKS") == "$(read_journal luks-uuid)" ]] || fail 'LUKS identity mismatch'
    cryptsetup open "$LUKS" cryptroot
    [[ $(blkid -s UUID -o value /dev/mapper/cryptroot) == "$root_uuid" ]] || fail 'Root filesystem identity mismatch'
    [[ $(blkid -s TYPE -o value /dev/mapper/cryptroot) == ext4 ]] || fail 'Root is not ext4'
    mount /dev/mapper/cryptroot "$TARGET_ROOT"
    mkdir -p "$TARGET_ROOT/boot"
    umount "$temporary"
    rmdir "$temporary"
    mount -o umask=022 "$ESP" "$TARGET_ROOT/boot"
    JOURNAL=$TARGET_ROOT/boot/arch-blueprint-install
    # Disk identity is established. Only native package/configuration work follows.
    if [[ $current == ROOT_READY ]]; then pacman -Sy --noconfirm; resolve_packages; fi
    continue_iso
}
show_plan() {
    check
    resolve_packages
    lsblk -d -o NAME,PATH,SIZE,MODEL,TRAN,TYPE
    cat <<'PLAN'
PLAN=READ_ONLY
TARGET=ASUS UM3406GA
LAYOUT=GPT ESP(2GiB vfat) LUKS2(ext4 remainder)
BOOT=direct signed UKI linux+linux-lts /boot/EFI/Linux
SECURITY=explicit disk erasure; root/operator/guest passwords; firmware enrollment
RESUME=existing ESP journal; no partition or format dispatch
POSTBOOT=network, TPM2, canonical payloads/adapters, private recovery, runtime proof
ERASE=NOT_PERFORMED
PLAN
}
