#!/usr/bin/env bash
# Shared installer primitives. Sourcing this file performs no writes.
set +x
umask 077
CANONICAL_URL=https://github.com/Asyraf2003/arch-blueprint.git
atomic_value() {
    local destination=$1 value=$2 temporary
    temporary=$(mktemp "${destination}.XXXXXXXX")
    printf '%s\n' "$value" > "$temporary"
    mv -f -- "$temporary" "$destination"
    sync -f "$destination"
}
installer_lock() {
    exec 9>"$1"
    flock -n 9 || { printf 'INSTALLER=BUSY\n' >&2; exit 1; }
}
# Copy committed objects, never ignored/private files or a linked-worktree .git pointer.
# --no-local also prevents object hardlinks back to the live ISO checkout.
snapshot_checkout() (
    # Git records only the executable bit. A private installer umask would make
    # committed executable payloads 0700, breaking their native mode validation.
    # This snapshot contains committed public source only; keep inputs private
    # under the caller's unchanged 0077 mask.
    umask 022
    local source=$1 destination=$2 revision status
    revision=$(git -C "$source" rev-parse HEAD) || return 1
    [[ $revision =~ ^[a-fA-F0-9]{40}$ ]] || return 1
    if [[ -e $destination ]]; then
        [[ -d $destination/.git && ! -L $destination ]] || return 1
        [[ $(git -c safe.directory="$destination" -C "$destination" rev-parse HEAD) == "$revision" ]] || return 1
        status=$(git -c safe.directory="$destination" -C "$destination" status --porcelain) || return 1
        [[ -z $status ]] || return 1
        [[ $(git -c safe.directory="$destination" -C "$destination" remote get-url origin) == "$CANONICAL_URL" ]] || return 1
        return 0
    fi
    git clone --no-local --no-checkout -- "$source" "$destination" || return 1
    git -C "$destination" remote set-url origin "$CANONICAL_URL" || return 1
    git -C "$destination" checkout --detach "$revision" || return 1
    # A local source can use SSH credentials/config; the snapshot cannot inherit them.
    [[ $(git -C "$destination" remote get-url origin) == "$CANONICAL_URL" ]]
)
efi_flag() {
    local p
    p=$(compgen -G "/sys/firmware/efi/efivars/$1-*" | head -n1 || :)
    [[ -n $p ]] || return 1
    od -An -tu1 -j4 -N1 "$p" | tr -d '[:space:]'
}

is_block() { [[ -b $1 ]]; }

load_operator() {
    local assignments
    assignments=$(python3 "$REPO/scripts/installer/identity.py" env) || return 1
    # Only validated TARGET_* fields from the public native identity record.
    eval "$assignments"
}

software_vm() {
    [[ $(cat /sys/class/dmi/id/product_name 2>/dev/null) == ArchBlueprint-Recovery-SoftwareVM ]] || return 1
    local provider
    provider=$(systemd-detect-virt --vm 2>/dev/null) || return 1
    [[ $provider == qemu || $provider == kvm ]]
}
