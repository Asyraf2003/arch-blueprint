#!/usr/bin/env bash
# Sourced by the entry point and isolated tests. No side effects at source time.
STATE_DIR=${STATE_DIR:-/var/lib/arch-blueprint}
CURRENT_STAGE=preflight
INSTALL_USER=asyraf
INSTALL_HOME=/home/asyraf
INSTALL_UID=1000
# ISO module consumes this shared default.
# shellcheck disable=SC2034
TARGET=/mnt

fail() { printf 'FAILED %s: %s\n' "$CURRENT_STAGE" "$*" >&2; exit 1; }
require_cmds() {
    local cmd
    for cmd in "$@"; do command -v "$cmd" >/dev/null || fail "tool missing: $cmd"; done
}
atomic_write() {
    local path=$1 tmp
    mkdir -p -- "$(dirname -- "$path")"
    tmp=$(mktemp "${path}.XXXXXX")
    cat > "$tmp"
    chmod 0600 "$tmp"
    sync -f "$tmp"
    mv -fT -- "$tmp" "$path"
    sync -f "$(dirname -- "$path")"
}
checkpoint() { printf '%s\n' "$2" | atomic_write "$STATE_DIR/checkpoints/$1"; }
completed() { [[ -f "$STATE_DIR/checkpoints/$1" ]] && [[ $(<"$STATE_DIR/checkpoints/$1") == "done" ]]; }
status_line() { printf '%s\t%s\t%s\n' "$1" "$2" "$3" | atomic_write "$STATE_DIR/results/$1"; }

# Do not invoke phase bodies in an if/!/&& context: Bash otherwise disables
# errexit in nested functions, permitting commands after a failed critical write.
run_stage() {
    local name=$1 critical=$2 fn=$3 rc
    shift 3
    if completed "$name"; then printf 'SKIP %s (checkpoint)\n' "$name"; return 0; fi
    CURRENT_STAGE=$name
    checkpoint "$name" running
    set +e
    ( set -Eeuo pipefail; "$fn" "$@" )
    rc=$?
    set -e
    if ((rc == 0)); then
        checkpoint "$name" "done"
        status_line "$name" PASS 'phase completed; behavioral proof remains separate'
    else
        checkpoint "$name" failed
        if [[ $name == host && $critical == optional && $rc == 2 ]]; then
            status_line "$name" GAP 'private key recovery required; independent components attempted'
        else
            status_line "$name" FAILED "exit=$rc; retry resumes this phase"
        fi
        if [[ $critical == critical ]]; then
            printf 'STOP %s. Check --status; repair the diagnosed prerequisite and rerun --resume (ISO) or restart arch-blueprint-resume.service (target).\n' "$name" >&2
            return "$rc"
        fi
        printf 'CONTINUE independent stages after %s failure (exit=%s)\n' "$name" "$rc" >&2
    fi
}

# A disk write whose success may outlive the process must first leave a durable
# intent. Adopt an exact identity after a crash; never repeat an ambiguous write.
destructive_once() {
    local name=$1 proof=$2 action=$3
    if "$proof"; then checkpoint "$name" "done"; return 0; fi
    [[ ! -e "$STATE_DIR/checkpoints/$name" ]] || fail "$name interrupted or identity drifted; refusing automatic reformat. Preserve the disk and inspect it from the ISO."
    checkpoint "$name" pending
    "$action"
    "$proof" || fail "$name identity proof failed"
    checkpoint "$name" "done"
}

save_config() {
    local key
    for key in INSTALL_ID DISK_GUID ESP_PARTUUID ROOT_PARTUUID ESP_UUID LUKS_UUID ROOT_UUID SOURCE_COMMIT; do
        printf '%s\t%s\n' "$key" "${!key}"
    done | atomic_write "$STATE_DIR/config.tsv"
}
load_config() {
    local key value seen=' ' count=0
    [[ -f "$STATE_DIR/config.tsv" && ! -L "$STATE_DIR/config.tsv" ]] || fail 'installation identity absent; this is not an installer-owned target'
    while IFS=$'\t' read -r key value; do
        [[ $seen != *" $key "* ]] || fail "duplicate state key: $key"
        case $key in
            INSTALL_ID|DISK_GUID|ESP_PARTUUID|ROOT_PARTUUID|LUKS_UUID|ROOT_UUID)
                [[ $value =~ ^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$ ]] || fail "invalid identity: $key" ;;
            ESP_UUID) [[ $value =~ ^[A-F0-9]{4}-[A-F0-9]{4}$ ]] || fail 'invalid ESP UUID' ;;
            SOURCE_COMMIT) [[ $value =~ ^[a-f0-9]{40,64}$ ]] || fail 'invalid source commit' ;;
            *) fail "unexpected state key: $key" ;;
        esac
        printf -v "$key" '%s' "$value"
        seen+="$key "
        count=$((count + 1))
    done < "$STATE_DIR/config.tsv"
    [[ $count == 8 ]] || fail 'incomplete installation identity'
}
lock_state() {
    mkdir -p "$STATE_DIR/checkpoints" "$STATE_DIR/results"
    chmod 0700 "$STATE_DIR"
    exec 9>"$STATE_DIR/lock"
    flock -n 9 || fail 'another installer owns this target'
}
forget_stage() { rm -f -- "$STATE_DIR/checkpoints/$1" "$STATE_DIR/results/$1"; }
# Pure parser used for both idempotent firmware creation and runtime proof.
direct_entry() {
    local uuid=$1
    awk -v uuid="$uuid" 'tolower($0) ~ tolower(uuid) &&
        tolower($0) ~ /file\(\\efi\\linux\\arch-linux\.efi\)/ &&
        /Arch Linux UKI Direct/ {print substr($1,5,4); exit}'
}
manifest_packages() { awk 'NF && $1 !~ /^#/ {print $1}' "$1"; }
as_operator() {
    runuser -u "$INSTALL_USER" -- env HOME="$INSTALL_HOME" USER="$INSTALL_USER" LOGNAME="$INSTALL_USER" \
        XDG_RUNTIME_DIR="/run/user/$INSTALL_UID" DBUS_SESSION_BUS_ADDRESS="unix:path=/run/user/$INSTALL_UID/bus" \
        PATH="$INSTALL_HOME/bin:$INSTALL_HOME/.local/bin:/usr/local/bin:/usr/bin" "$@"
}
plan() {
    cat <<'EOF'
PLAN ONLY — no commands below are executed; no checkpoint is written.
Arch ISO: UEFI/tools/TLS/disk/mount checks -> explicit whole-disk ERASE prompt
-> GPT (1 GiB ESP + remainder LUKS2/ext4; no separate home/disk swap)
-> durable ESP journal and exact generated UUIDs -> native pacstrap
-> canonical asyraf 1000:1000 + interactive root/user passwd -> NetworkManager,
static DNS, zram, native services -> mkinitcpio linux/linux-lts UKIs -> direct
firmware entries and systemd-boot fallback -> install resume unit -> reboot.
First boot: tty9 resume -> network (nmtui if required) -> native/AUR manifests
-> exact shell/Openbox/Alacritty/Neovim/scripts/Drive Sync payloads -> bounded
Howdy PAM activation -> native hardware reconcilers -> NVM/Node/Lazy/Mason,
Codex/Claude providers -> per-component verification -> ordinary TTY login.
Independent failures remain FAILED/GAP; critical storage/boot/password/PAM
failures STOP. Private restore, biometric enrollment, firmware trust and TPM
enrollment have explicit recovery actions. --resume never formats anything.
Final fresh-target behavioral/security proof is required before GREEN.
EOF
}
show_status() {
    local root path
    for root in /var/lib/arch-blueprint /mnt/var/lib/arch-blueprint /mnt/boot/arch-blueprint; do
        [[ -d $root ]] || continue
        printf 'STATE %s\n' "$root"
        for path in "$root"/checkpoints/* "$root"/results/*; do
            [[ -f $path ]] || continue
            printf '%s: ' "${path##*/}"
            cat "$path"
        done
        [[ ! -f $root/report.tsv ]] || cat "$root/report.tsv"
    done
}
