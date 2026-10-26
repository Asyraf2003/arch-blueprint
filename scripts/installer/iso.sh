#!/usr/bin/env bash
# Loaded by install only. Resume never dispatches partition/format operations.
TARGET_ROOT=/mnt
ISO_RUNTIME=/run
# shellcheck source=scripts/installer/packages.sh
source "$REPO/scripts/installer/packages.sh"
ISO_EXTRA=("${FOUNDATION_PACKAGES[@]}")
iso_start_summary() {
    ISO_SUMMARY_ENABLED=1
    ISO_CURRENT_STEP=PREFLIGHT
    ISO_COMPLETED_STEPS=''
    iso_track_resources
}
iso_complete() { ISO_COMPLETED_STEPS="${ISO_COMPLETED_STEPS:-} $1"; }
iso_summary() {
    [[ ${ISO_SUMMARY_ENABLED:-0} == 1 ]] || return 0
    local result=$1 folder step
    ISO_SUMMARY_ENABLED=0
    folder=$(mktemp -d "$ISO_RUNTIME/blueprint-report.XXXXXXXX") || return 0
    : > "$folder/findings"
    for step in ${ISO_COMPLETED_STEPS:-}; do
        printf 'BOOT\tISO_%s\tPASS\n' "$step" >> "$folder/findings"
    done
    if ((result)); then
        printf 'BOOT\tISO_%s\tFAIL\nBOOT\tTARGET_BOOT\tBLOCKED\n' "${ISO_CURRENT_STEP:-UNKNOWN}" >> "$folder/findings"
    else
        printf 'BOOT\tISO_CONFIGURATION\tPASS\nBOOT\tTARGET_BOOT\tUNVERIFIED\n' >> "$folder/findings"
    fi
    python3 "$REPO/scripts/installer/report.py" "$folder/findings" "$folder" || :
    if [[ ${ISO_OWNS_ROOT:-0} == 1 && -d $TARGET_ROOT/var/lib/arch-blueprint-install ]]; then
        install -m 0600 "$folder/installation-report.json" "$TARGET_ROOT/var/lib/arch-blueprint-install/iso-report.json" || :
    fi
    printf 'ISO_REPORT=%s/installation-report.txt\n' "$folder"
}
iso_cleanup() {
    local result=$1 pending=0
    trap - EXIT INT TERM
    set +e
    iso_summary "$result"
    # Never adopt/unmount somebody else's pre-existing target here. Only mounts
    # created by this invocation are tracked, and root identity must still match.
    if [[ ${ISO_OWNS_ROOT:-0} == 1 ]]; then
        if [[ -n ${ISO_ROOT_ID:-} && $(findmnt -nro MAJ:MIN "$TARGET_ROOT") == "$ISO_ROOT_ID" ]]; then
            umount -R "$TARGET_ROOT" || pending=1
        else
            printf 'ISO_CLEANUP=PENDING (target mount identity changed)\n' >&2
            pending=1
        fi
    fi
    if [[ -n ${ISO_TEMP_ESP:-} ]]; then
        if mountpoint -q "$ISO_TEMP_ESP"; then umount "$ISO_TEMP_ESP" || pending=1; fi
        if ! mountpoint -q "$ISO_TEMP_ESP"; then rmdir "$ISO_TEMP_ESP" || pending=1; fi
    fi
    if [[ ${ISO_OWNS_CRYPT:-0} == 1 ]]; then
        if [[ -n ${ISO_ROOT_ID:-} && $(lsblk -dnro MAJ:MIN /dev/mapper/cryptroot) == "$ISO_ROOT_ID" ]]; then
            cryptsetup close cryptroot || pending=1
        else
            printf 'ISO_CLEANUP=PENDING (cryptroot device identity changed)\n' >&2
            pending=1
        fi
    fi
    if ((pending)); then
        printf 'ISO_CLEANUP=PENDING: preserve journal and inspect busy resources before resume.\n' >&2
        if ((result == 0)); then result=1; fi
    fi
    return "$result"
}
iso_track_resources() {
    ISO_TEMP_ESP=
    ISO_OWNS_ROOT=0
    ISO_OWNS_CRYPT=0
    ISO_ROOT_ID=
    # A trap's return value alone does not replace the shell's original status.
    trap 'iso_cleanup "$?"; exit "$?"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
}
open_target_root() {
    python3 "$REPO/scripts/installer/bootstrap.py" open "$ARCH_BLUEPRINT_CREDENTIALS_DIR" "$LUKS"
    ISO_OWNS_CRYPT=1
    ISO_ROOT_ID=$(lsblk -dnro MAJ:MIN /dev/mapper/cryptroot)
    [[ -n $ISO_ROOT_ID ]] || fail 'Cannot record opened root device identity'
}
mount_target_root() {
    mount -t ext4 /dev/mapper/cryptroot "$TARGET_ROOT"
    ISO_OWNS_ROOT=1
}
check() {
    [[ -d /run/archiso && -f /etc/arch-release ]] || fail 'Boot official Arch ISO through Ventoy'
    [[ $EUID -eq 0 ]] || fail 'Run as root in ISO'
    [[ -d /sys/firmware/efi/efivars ]] || fail 'UEFI required'
    local model cmd
    model=$(cat /sys/class/dmi/id/product_name 2>/dev/null || :)
    [[ $model == *UM3406GA* ]] || software_vm || fail "Unexpected hardware: $model"
    for cmd in git lsblk sgdisk partprobe udevadm cryptsetup mkfs.fat mkfs.ext4 pacstrap arch-chroot genfstab efibootmgr od blkid mount findmnt flock sync python3 swapon; do
        need "$cmd"
    done
    [[ -f $REPO/scripts/installer/target.sh && -f $REPO/scripts/installer/postboot.sh ]] || fail 'Incomplete installer checkout'
    local source_status
    source_status=$(git -C "$REPO" status --porcelain) || fail 'Cannot inspect installer source'
    [[ -z $source_status ]] || fail 'Installer source must be a clean committed checkout'
    python3 "$REPO/scripts/installer/runtime.py" firmware-defaults ||
        fail 'Cannot read valid volatile dbDefault/KEKDefault for required OEM-key retention; inspect firmware defaults before disk erasure'
    if software_vm; then
        info 'PREFLIGHT=PASS (Arch ISO, explicit QEMU software fixture, UEFI); PHYSICAL_HARDWARE=NOT_APPLICABLE'
    else
        info 'PREFLIGHT=PASS (Arch ISO, UM3406GA, UEFI)'
    fi
}
setup_mode() {
    [[ $(efi_flag SetupMode) == 1 && $(efi_flag SecureBoot) == 0 ]] ||
        fail 'Set Secure Boot to Setup Mode in UEFI before installing; no disk changed'
}
resolve_packages() {
    mapfile -t NATIVE < <(sed '/^[[:space:]]*#/d; /^[[:space:]]*$/d' "$REPO/desired/host/zenbook/packages/native.txt")
    [[ -n ${NATIVE[0]:-} ]] || fail 'Native package manifest empty'
    # Resolve for pacstrap's empty target, not the live ISO's installed database.
    # ISO-only versioned packages (e.g. systemd-resolvconf) must not falsely block
    # a newer coherent target transaction. No dependency bypass or ISO upgrade.
    local database result=0
    database=$(mktemp -d "$ISO_RUNTIME/blueprint-package-db.XXXXXXXX")
    mkdir "$database/local"
    ln -s /var/lib/pacman/sync "$database/sync"
    pacman -Sp --dbpath "$database" --logfile /dev/null --noconfirm -- "${NATIVE[@]}" "${ISO_EXTRA[@]}" \
        >"$database/plan" 2>"$database/errors" || result=$?
    if ((result)); then
        cat "$database/errors" >&2
        tail -n 12 "$database/plan" >&2
    fi
    rm -rf -- "$database"
    ((result == 0)) || fail 'Native packages unavailable for the fresh target; check the reported package/network failure before retrying'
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
    swaps=$(swapon --show=NAME --noheadings --raw) || fail 'Cannot inspect active swap'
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
stage_operator() {
    python3 "$REPO/scripts/installer/identity.py" stage "$TARGET_ROOT" "${ARCH_BLUEPRINT_CREDENTIALS_DIR:-}"
}
stage_private() {
    install -d -m 0755 "$TARGET_ROOT/var" "$TARGET_ROOT/var/lib" "$TARGET_ROOT/etc" "$TARGET_ROOT/etc/arch-blueprint"
    python3 "$REPO/scripts/installer/bootstrap.py" stage "$TARGET_ROOT" "$ARCH_BLUEPRINT_CREDENTIALS_DIR"
    ARCH_BLUEPRINT_CREDENTIALS_DIR=$TARGET_ROOT/var/lib/arch-blueprint-install/credentials
    export ARCH_BLUEPRINT_CREDENTIALS_DIR
}
check_operator_input() {
    [[ -n ${ARCH_BLUEPRINT_CREDENTIALS_DIR:-} ]] || fail 'Start from the private credentials guide; target identity input is required before disk changes'
    python3 "$REPO/scripts/installer/identity.py" check-private "$ARCH_BLUEPRINT_CREDENTIALS_DIR" >/dev/null
    python3 "$REPO/scripts/installer/bootstrap.py" check "$ARCH_BLUEPRINT_CREDENTIALS_DIR"
    ISO_CREDENTIALS_REVISION=$(python3 "$REPO/scripts/installer/bootstrap.py" revision "$ARCH_BLUEPRINT_CREDENTIALS_DIR")
    [[ $ISO_CREDENTIALS_REVISION =~ ^[a-f0-9]{40}$ ]] || fail 'Invalid private source revision; no disk changed'
}
continue_iso() {
    local current
    current=$(cat "$JOURNAL/phase")
    case "$current" in ROOT_READY|BOOTSTRAPPED|CONFIGURED) ;;
        *) fail 'Interrupted formatting is ambiguous; manual storage recovery required. Resume never reformats.' ;;
    esac
    # Preserve input before pacstrap so an interrupted package bootstrap is cold-resumable.
    ISO_CURRENT_STEP=PRIVATE_HANDOFF
    stage_private
    iso_complete PRIVATE_HANDOFF
    ISO_CURRENT_STEP=IDENTITY
    stage_operator
    iso_complete IDENTITY
    # pacstrap -K creates /etc before filesystem is extracted. Native pacman
    # preserves existing directory modes, so the installer's private umask must
    # not make the system /etc inaccessible to service users or the operator.
    install -d -m 0755 "$TARGET_ROOT/etc"
    if [[ $current == ROOT_READY ]]; then
        ISO_CURRENT_STEP=PACKAGES
        info 'Install/retry native packages with pacstrap'
        if [[ -e $TARGET_ROOT/var/lib/pacman/db.lck || -L $TARGET_ROOT/var/lib/pacman/db.lck ]]; then
            python3 "$REPO/scripts/installer/package_lock.py" "$TARGET_ROOT"
        fi
        (umask 022; pacstrap -K "$TARGET_ROOT" "${NATIVE[@]}" "${ISO_EXTRA[@]}")
        genfstab -U "$TARGET_ROOT" > "$TARGET_ROOT/etc/fstab"
        iso_complete PACKAGES
        ISO_CURRENT_STEP=SOURCE_HANDOFF
        stage_source
        iso_complete SOURCE_HANDOFF
        phase BOOTSTRAPPED
    else
        iso_complete PACKAGES
        iso_complete SOURCE_HANDOFF
    fi
    ISO_CURRENT_STEP=TARGET_CONFIGURATION
    arch-chroot "$TARGET_ROOT" /usr/bin/bash /opt/arch-blueprint-install/scripts/installer/target.sh "$DISK" "$LUKS"
    iso_complete TARGET_CONFIGURATION
    phase CONFIGURED
    info 'ARCH_BOOTSTRAP=PASS; firmware and first boot required; NOT yet READY'
    printf 'Enable Secure Boot in UEFI, then use the target account and recovery input from the private guide.\n'
    ISO_CURRENT_STEP=CLEANUP
    sync
    umount -R "$TARGET_ROOT"
    ISO_OWNS_ROOT=0
    [[ ${ISO_OWNS_CRYPT:-0} == 1 && -n ${ISO_ROOT_ID:-} &&
       $(lsblk -dnro MAJ:MIN /dev/mapper/cryptroot) == "$ISO_ROOT_ID" ]] ||
        fail 'Refusing final close of an unowned or replaced encrypted root'
    if ! cryptsetup close cryptroot; then
        # ISO services can inherit /mnt in private mount namespaces. Keep their
        # references valid until shutdown; do not kill services or force removal.
        cryptsetup close --deferred cryptroot
        printf 'ISO_CRYPT_CLOSE=DEFERRED_UNTIL_SHUTDOWN\n'
    fi
    ISO_OWNS_CRYPT=0
    iso_complete CLEANUP
    iso_summary 0
    systemctl reboot --firmware-setup || systemctl reboot
}
install_live() {
    iso_start_summary
    check
    setup_mode
    check_operator_input
    iso_complete PREFLIGHT
    installer_lock "$ISO_RUNTIME/arch-blueprint-install.lock"
    prepare_mountpoint
    iso_track_resources
    info 'Refresh ISO package databases and check availability before disk writes'
    pacman -Sy --noconfirm
    resolve_packages
    select_disk
    ISO_CURRENT_STEP=STORAGE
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
    ISO_TEMP_ESP=$temporary
    mount -t vfat -o umask=022 "$ESP" "$temporary"
    JOURNAL=$temporary/arch-blueprint-install
    mkdir -p "$JOURNAL"
    local identity
    identity=$(blkid -s PARTUUID -o value "$ESP")
    write_identity esp-partuuid "$identity"
    identity=$(blkid -s PARTUUID -o value "$LUKS")
    write_identity luks-partuuid "$identity"
    identity=$(git -C "$REPO" rev-parse HEAD)
    write_identity revision "$identity"
    write_identity credentials-revision "$ISO_CREDENTIALS_REVISION"
    phase LUKS_STARTED
    info 'Create LUKS2 using the passphrase stored in the private repository'
    python3 "$REPO/scripts/installer/bootstrap.py" format "$ARCH_BLUEPRINT_CREDENTIALS_DIR" "$LUKS"
    identity=$(cryptsetup luksUUID "$LUKS")
    write_identity luks-uuid "$identity"
    phase LUKS_READY
    open_target_root
    phase ROOT_STARTED
    mkfs.ext4 -F /dev/mapper/cryptroot
    identity=$(blkid -s UUID -o value /dev/mapper/cryptroot)
    write_identity root-uuid "$identity"
    [[ $(blkid -s TYPE -o value /dev/mapper/cryptroot) == ext4 ]] || fail 'Formatted root is not independently identified as ext4'
    # Formatting is complete and independently identified. A subsequent mount
    # failure must resume this filesystem, never return to ambiguous formatting.
    phase ROOT_READY
    mount_target_root
    mkdir -p "$TARGET_ROOT/boot"
    # Ordinary unmount/remount also works when the ISO /run parent is shared;
    # MS_MOVE below a shared mount is unsupported. The journal is already synced.
    umount "$temporary"
    rmdir "$temporary"
    ISO_TEMP_ESP=
    mount -t vfat -o umask=022 "$ESP" "$TARGET_ROOT/boot"
    JOURNAL=$TARGET_ROOT/boot/arch-blueprint-install
    iso_complete STORAGE
    continue_iso
}
valid_identity() {
    case "$1" in
        revision|credentials-revision) [[ $2 =~ ^[a-fA-F0-9]{40}$ ]] ;;
        esp-partuuid|luks-partuuid|luks-uuid|root-uuid)
            [[ $2 =~ ^[a-fA-F0-9]{8}-[a-fA-F0-9]{4}-[a-fA-F0-9]{4}-[a-fA-F0-9]{4}-[a-fA-F0-9]{12}$ ]] ;;
        *) return 1 ;;
    esac
}
write_identity() {
    valid_identity "$1" "$2" || fail "Invalid generated identity: $1"
    atomic_value "$JOURNAL/$1" "$2"
}
read_journal() {
    local name=$1 value
    [[ -f $JOURNAL/$name && ! -L $JOURNAL/$name ]] || fail "Missing journal field: $name"
    value=$(cat "$JOURNAL/$name")
    valid_identity "$name" "$value" || fail "Invalid journal identity: $name"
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
    iso_complete STORAGE
    if [[ $current == ROOT_READY ]]; then pacman -Sy --noconfirm; resolve_packages; fi
    continue_iso
}
resume_iso() {
    iso_start_summary
    check
    check_operator_input
    iso_complete PREFLIGHT
    installer_lock "$ISO_RUNTIME/arch-blueprint-install.lock"
    if mountpoint -q "$TARGET_ROOT"; then
        resume_mounted
        return
    fi
    prepare_mountpoint
    iso_track_resources
    local selected root_uuid revision current temporary expected_esp expected_luks parent esp_type
    lsblk -o NAME,PATH,SIZE,PARTLABEL,PARTUUID,FSTYPE,MOUNTPOINTS
    read -r -p 'Existing Blueprint ESP partition path (resume only): ' selected
    [[ -n $selected ]] || fail 'Resume ESP not selected'
    ESP=$(readlink -f -- "$selected")
    is_block "$ESP" && [[ $(lsblk -dnro TYPE "$ESP") == part ]] || fail 'Resume requires an ESP partition'
    # PART_ENTRY_TYPE belongs to low-level probing, not the cached filesystem view.
    esp_type=$(blkid -p -s PART_ENTRY_TYPE -o value "$ESP") || fail 'Cannot probe EFI partition type'
    [[ $esp_type == c12a7328-f81f-11d2-ba4b-00a0c93ec93b ]] || fail 'Not an EFI system partition'
    [[ $(blkid -s TYPE -o value "$ESP") == vfat ]] || fail 'ESP is not vfat'
    parent=$(lsblk -dnro PKNAME "$ESP")
    DISK=/dev/${parent##*/}
    assert_idle_disk
    temporary=$(mktemp -d "$ISO_RUNTIME/blueprint-esp.XXXXXXXX")
    ISO_TEMP_ESP=$temporary
    mount -t vfat -o ro,nosuid,nodev,noexec "$ESP" "$temporary"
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
    open_target_root
    [[ $(blkid -s UUID -o value /dev/mapper/cryptroot) == "$root_uuid" ]] || fail 'Root filesystem identity mismatch'
    [[ $(blkid -s TYPE -o value /dev/mapper/cryptroot) == ext4 ]] || fail 'Root is not ext4'
    mount_target_root
    mkdir -p "$TARGET_ROOT/boot"
    umount "$temporary"
    rmdir "$temporary"
    ISO_TEMP_ESP=
    mount -t vfat -o umask=022 "$ESP" "$TARGET_ROOT/boot"
    JOURNAL=$TARGET_ROOT/boot/arch-blueprint-install
    iso_complete STORAGE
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
