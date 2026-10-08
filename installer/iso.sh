#!/usr/bin/env bash
# Only entered after explicit ISO invocation. No live-workstation storage path.
iso_preflight() {
    [[ $EUID == 0 ]] || fail 'run as root from the Arch ISO'
    [[ -d /run/archiso && -f /etc/arch-release ]] || fail 'storage actions require the Arch live ISO; installed hosts are refused'
    [[ $(uname -m) == x86_64 && -d /sys/firmware/efi/efivars ]] || fail 'x86_64 UEFI boot required'
    local secure
    secure=$(od -An -tu1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-* 2>/dev/null | tr -d ' ' || true)
    [[ $secure == 0 ]] || fail 'Secure Boot must be disabled for fresh unsigned UKIs; change firmware explicitly before ISO installation'
    [[ -t 0 && -t 1 ]] || fail 'interactive terminal required'
    require_cmds lsblk findmnt swapon blockdev sfdisk wipefs mkfs.fat mkfs.ext4 cryptsetup \
        blkid udevadm mount mountpoint pacstrap arch-chroot genfstab git tar curl flock sync uuidgen
    curl --fail --silent --show-error --connect-timeout 15 --max-time 30 \
        https://archlinux.org/ >/dev/null || fail 'network/TLS unavailable; connect internet and fix ISO clock first'
    timedatectl set-ntp true
    [[ -z $(git -C "$INSTALLER_REPO" status --porcelain) ]] || fail 'installer source must be committed and clean'
    # Ensure the copied snapshot and boot continuation exist before touching disk.
    [[ -f $INSTALLER_REPO/installer/target.sh && -f $INSTALLER_REPO/installer/arch-blueprint-resume.service ]] || fail 'incomplete repository'
    if mountpoint -q "$TARGET"; then
        [[ ${ISO_MODE:-install} == --resume && -f $TARGET/boot/arch-blueprint/config.tsv ]] || fail "$TARGET already mounted; --resume requires its installer ESP journal"
    fi
}

select_disk() {
    lsblk -d -o PATH,SIZE,MODEL,TRAN,RO,TYPE
    read -r -p 'Whole target disk (example /dev/nvme0n1): ' DISK
    DISK=$(readlink -f -- "$DISK")
    [[ -b $DISK && $(lsblk -dnro TYPE "$DISK") == disk ]] || fail 'select a whole physical disk, not a partition/mapping'
    [[ $(blockdev --getro "$DISK") == 0 ]] || fail 'disk is read-only'
    [[ $(blockdev --getsize64 "$DISK") -ge 68719476736 ]] || fail 'target must have at least 64 GiB'
    disk_is_idle "$DISK"
    if lsblk -nr -o PARTLABEL "$DISK" | rg -q '^AB-(ESP|ROOT)$'; then
        fail 'existing installer partition tag found. Use --resume; fresh install refuses to overwrite it'
    fi
    printf 'ERASE ALL DATA ON %s\n' "$DISK"
    lsblk -o PATH,SIZE,FSTYPE,MOUNTPOINTS "$DISK"
    local answer
    read -r -p "Type ERASE $DISK exactly: " answer
    [[ $answer == "ERASE $DISK" ]] || fail 'erase confirmation did not match'
    read -r -p 'Recovery/Bitwarden/2FA available off this laptop? Type READY: ' answer
    [[ $answer == READY ]] || fail 'prepare external recovery first'
    # Repeat only the safety discriminator immediately before a destructive write.
    disk_is_idle "$DISK"
}

disk_is_idle() {
    local disk=$1 node major backing
    while read -r node; do
        [[ -n $node ]] || continue
        major=$(lsblk -dnro MAJ:MIN "$node")
        if findmnt -rn -o MAJ:MIN | rg -Fxq "$major"; then
            fail "target descendant mounted (including ISO backing media): $node"
        fi
        while read -r backing; do
            [[ $(readlink -f -- "$backing") != "$node" ]] || fail "active swap: $node"
        done < <(swapon --noheadings --raw --show=NAME)
        [[ -z $(ls -A "/sys/class/block/${node##*/}/holders") ]] || fail "target has active holders: $node"
    done < <(lsblk -nrpo PATH "$disk")
    # An ISO stored inside a loop file may hide the physical disk relationship.
    while read -r backing; do
        [[ -z $backing ]] && continue
        local source
        source=$(findmnt -nro SOURCE -T "$backing")
        if lsblk -nrpo PATH "$disk" | rg -Fxq "${source%%\[*}"; then
            fail "disk backs an active loop/ISO file: $backing"
        fi
    done < <(losetup --noheadings --raw --output BACK-FILE)
}

partition_fresh() {
    INSTALL_ID=$(uuidgen)
    DISK_GUID=$(uuidgen)
    ESP_PARTUUID=$(uuidgen)
    ROOT_PARTUUID=$(uuidgen)
    LUKS_UUID=$(uuidgen)
    ROOT_UUID=$(uuidgen)
    local fat_id
    fat_id=${INSTALL_ID//-/}; fat_id=${fat_id:0:8}; fat_id=${fat_id^^}
    ESP_UUID="${fat_id:0:4}-${fat_id:4:4}"
    SOURCE_COMMIT=$(git -C "$INSTALLER_REPO" rev-parse HEAD)
    # This write is NEVER called by --resume. If power fails before the ESP
    # journal exists, resume refuses to guess or repeat partition/format writes.
    sfdisk --wipe always --wipe-partitions always "$DISK" <<EOF
label: gpt
label-id: $DISK_GUID
size=1GiB, type=U, uuid=$ESP_PARTUUID, name="AB-ESP"
type=L, uuid=$ROOT_PARTUUID, name="AB-ROOT"
EOF
    udevadm settle
    ESP_DEV="/dev/disk/by-partuuid/$ESP_PARTUUID"
    ROOT_DEV="/dev/disk/by-partuuid/$ROOT_PARTUUID"
    [[ -b $ESP_DEV && -b $ROOT_DEV ]] || fail 'new partitions not visible; preserve target and use --resume'
    mkfs.fat -F 32 -i "$fat_id" -n ABESP "$ESP_DEV"
    mkdir -p "$TARGET/boot"
    mount -o umask=0077 "$ESP_DEV" "$TARGET/boot"
    STATE_DIR="$TARGET/boot/arch-blueprint"
    lock_state
    save_config
    checkpoint partition "done"
    checkpoint esp-format "done"
}

resume_storage() {
    # Select only an existing tagged ESP. No partition or format operation exists
    # on this branch, even when the previous write was interrupted.
    lsblk -o PATH,SIZE,FSTYPE,PARTLABEL,MOUNTPOINTS
    local esp
    read -r -p 'Existing AB-ESP partition (example /dev/nvme0n1p1): ' esp
    esp=$(readlink -f -- "$esp")
    [[ -b $esp && $(lsblk -dnro PARTLABEL "$esp") == AB-ESP ]] || fail 'not an installer-tagged ESP'
    [[ $(blkid -s TYPE -o value "$esp") == vfat ]] || fail 'ESP formatting incomplete. Resume will not reformat; inspect GPT/ESP and recover explicitly from the ISO'
    mkdir -p "$TARGET/boot"
    if mountpoint -q "$TARGET/boot"; then
        [[ $(findmnt -nro UUID --mountpoint "$TARGET/boot") == "$(blkid -s UUID -o value "$esp")" ]] || fail 'mounted ESP differs from selected partition'
    else
        mount -o umask=0077 "$esp" "$TARGET/boot"
    fi
    STATE_DIR="$TARGET/boot/arch-blueprint"
    load_config
    ESP_DEV="/dev/disk/by-partuuid/$ESP_PARTUUID"
    ROOT_DEV="/dev/disk/by-partuuid/$ROOT_PARTUUID"
    [[ $(readlink -f "$ESP_DEV") == "$esp" ]] || fail 'journal/ESP identity mismatch'
    [[ $(blkid -s UUID -o value "$esp") == "$ESP_UUID" ]] || fail 'ESP filesystem identity mismatch'
    DISK="/dev/$(lsblk -dnro PKNAME "$esp")"
    [[ $(sfdisk --disk-id "$DISK") == "$DISK_GUID" ]] || fail 'GPT identity mismatch'
    [[ $(lsblk -dnro PKNAME "$ROOT_DEV") == "${DISK##*/}" ]] || fail 'root partition is on a different disk'
    [[ $SOURCE_COMMIT == "$(git -C "$INSTALLER_REPO" rev-parse HEAD)" ]] || fail 'resume requires the same installer commit recorded in the journal'
    lock_state
    # Do not create a previously missing LUKS or filesystem during recovery.
    luks_proof || fail 'LUKS write absent/interrupted. Automatic resume refuses to reformat; inspect header and journal, preserve recovery material'
    checkpoint luks-format "done"
}

luks_proof() {
    cryptsetup isLuks "$ROOT_DEV" && [[ $(cryptsetup luksUUID "$ROOT_DEV") == "$LUKS_UUID" ]]
}
luks_action() {
    cryptsetup luksFormat --type luks2 --uuid "$LUKS_UUID" "$ROOT_DEV"
    # Chroot preflight uses the newly-created LUKS UUID link.
    udevadm trigger --action=change --sysname-match="$(basename "$(readlink -f "$ROOT_DEV")")"
    udevadm settle
}
rootfs_proof() {
    [[ $(blkid -s TYPE -o value /dev/mapper/cryptroot) == ext4 && $(blkid -s UUID -o value /dev/mapper/cryptroot) == "$ROOT_UUID" ]]
}
rootfs_action() { mkfs.ext4 -U "$ROOT_UUID" -L arch-root /dev/mapper/cryptroot; }
open_root() {
    if [[ -e /dev/mapper/cryptroot ]]; then
        [[ $(cryptsetup status cryptroot | awk '$1=="device:" {print $2}') == "$(readlink -f "$ROOT_DEV")" ]] || fail 'cryptroot already maps another device'
    else
        cryptsetup open "$ROOT_DEV" cryptroot
    fi
}
mount_root() {
    if mountpoint -q "$TARGET"; then
        [[ $(findmnt -nro UUID --mountpoint "$TARGET") == "$ROOT_UUID" ]] || fail 'mounted root identity mismatch'
        [[ $(findmnt -nro UUID --mountpoint "$TARGET/boot") == "$ESP_UUID" ]] || fail 'mounted ESP identity mismatch'
        return 0
    fi
    # Temporarily move the already-mounted ESP outside /mnt before mounting root.
    local staging=/run/arch-blueprint-esp
    mkdir -p "$staging"
    mount --move "$TARGET/boot" "$staging"
    mount -o lazytime /dev/mapper/cryptroot "$TARGET"
    mkdir -p "$TARGET/boot"
    mount --move "$staging" "$TARGET/boot"
    STATE_DIR="$TARGET/boot/arch-blueprint"
    [[ $(findmnt -nro UUID --mountpoint "$TARGET") == "$ROOT_UUID" ]] || fail 'root mount proof failed'
    [[ $(findmnt -nro UUID --mountpoint "$TARGET/boot") == "$ESP_UUID" ]] || fail 'ESP mount proof failed'
}
bootstrap() {
    pacstrap -K "$TARGET" base base-devel linux linux-lts linux-firmware amd-ucode \
        mkinitcpio systemd-ukify cryptsetup dosfstools efibootmgr sbctl sudo networkmanager \
        git zram-generator acpid python curl ripgrep
    genfstab -U "$TARGET" > "$TARGET/etc/fstab.new"
    install -m0644 "$TARGET/etc/fstab.new" "$TARGET/etc/fstab"
    # Global umask protects private state, but the operator must read this
    # root-owned source snapshot to execute existing reconcilers/providers.
    install -d -m0755 "$TARGET/opt" "$TARGET/opt/arch-blueprint"
    install -d -m0700 "$TARGET/var/lib/arch-blueprint"
    git -C "$INSTALLER_REPO" archive HEAD | tar --same-permissions -x -C "$TARGET/opt/arch-blueprint"
    install -m0600 "$STATE_DIR/config.tsv" "$TARGET/var/lib/arch-blueprint/config.tsv"
}
seed_operator_repo() {
    local destination="$TARGET$INSTALL_HOME/projects/arch/arch-blueprint"
    if [[ ! -d $destination/.git ]]; then
        mkdir -p "$(dirname "$destination")"
        git clone --no-hardlinks "$INSTALLER_REPO" "$destination"
        # Do not propagate credential-bearing clone URLs or local ISO paths.
        git -C "$destination" remote set-url origin https://github.com/Asyraf2003/arch-blueprint.git
        # Stable update-pc requires main. A work-branch install is a candidate;
        # local main names its exact snapshot without pretending it is released.
        if [[ $(git -C "$destination" branch --show-current) != main ]]; then
            git -C "$destination" branch -f main "$SOURCE_COMMIT"
            git -C "$destination" switch main
        fi
        chown -R 1000:1000 "$TARGET$INSTALL_HOME/projects"
    fi
}
configure_target() {
    arch-chroot "$TARGET" /bin/bash /opt/arch-blueprint/install.sh --configure-target
    seed_operator_repo
}
iso_main() {
    ISO_MODE=$1
    require_cmds rg losetup timedatectl
    iso_preflight
    if [[ $1 == --resume ]]; then
        resume_storage
        open_root
        rootfs_proof || fail 'ext4 write absent/interrupted; resume refuses to repeat mkfs'
        checkpoint rootfs-format "done"
    else
        select_disk
        partition_fresh
        destructive_once luks-format luks_proof luks_action
        open_root
        destructive_once rootfs-format rootfs_proof rootfs_action
    fi
    mount_root
    run_stage bootstrap critical bootstrap
    run_stage configure critical configure_target
    arch-chroot "$TARGET" /usr/bin/visudo -c
    [[ -s $TARGET/boot/EFI/Linux/arch-linux.efi && -s $TARGET/boot/EFI/Linux/arch-linux-lts.efi ]] || fail 'UKI missing; refusing reboot'
    checkpoint iso-complete "done"
    sync
    printf 'Foundation ready. Rebooting; remove ISO. Enter LUKS passphrase at boot. Installer continues on tty9; tty1 remains normal login.\n'
    sleep 5
    systemctl reboot
}
