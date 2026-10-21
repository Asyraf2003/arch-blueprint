#!/usr/bin/env bash
# Postboot provisioning and read-only proof; runs as the operator, never as root.
set -Eeuo pipefail
set +x
# shellcheck source=scripts/installer/common.sh
source "$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)/common.sh"
REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd -P)
export PATH="$HOME/.local/bin:$HOME/bin:$PATH"
STATE=$HOME/.local/state/arch-blueprint-install
ROOT_STATE=/var/lib/arch-blueprint-install
say() { printf '\n==> %s\n' "$*"; }
fail() {
    printf 'POSTBOOT=FAIL: %s\n' "$*" >&2
    if [[ -n ${CURRENT_PHASE:-} && ${IN_PHASE_WORKER:-0} != 1 ]]; then provisioning_failed 1; fi
    exit 1
}
done_step() { atomic_value "$STATE/$1.done" "$(git -C "$REPO" rev-parse HEAD)"; }
has_step() { [[ -f $STATE/$1.done ]] && [[ $(cat "$STATE/$1.done") == "$(git -C "$REPO" rev-parse HEAD)" ]]; }
target_context() {
    load_operator || return 1
    [[ $EUID -ne 0 && $USER == "$TARGET_USERNAME" && $HOME == "$TARGET_HOME" && $(id -u) == "$TARGET_UID" && $(id -g) == "$TARGET_GID" ]] || return 1
    [[ -f /etc/arch-release && ! -d /run/archiso && -d $REPO/.git ]] || return 1
    [[ $(sudo stat -c '%u:%a' "$ROOT_STATE") == 0:700 ]] || return 1
    local device expected
    device=$(sudo cryptsetup status cryptroot | awk '/^[[:space:]]*device:/ {print $2; exit}')
    [[ -b $device ]] || return 1
    expected=$(sudo cat "$ROOT_STATE/luks-uuid")
    [[ $(sudo cryptsetup luksUUID "$device") == "$expected" ]] || return 1
    [[ $(findmnt -nro UUID /) == "$(sudo cat "$ROOT_STATE/root-uuid")" ]] || return 1
    [[ $(findmnt -nro MAJ:MIN /) == "$(lsblk -dnro MAJ:MIN /dev/mapper/cryptroot)" && $(findmnt -nro FSROOT /) == / ]] || return 1
    [[ $(findmnt -nro PARTUUID /boot) == "$(sudo cat "$ROOT_STATE/esp-partuuid")" ]] || return 1
    [[ $(git -C "$REPO" rev-parse HEAD) == "$(sudo cat "$ROOT_STATE/revision")" ]] || return 1
}
require_network() {
    if getent hosts github.com >/dev/null 2>&1; then return 0; fi
    command -v nmcli >/dev/null 2>&1 || fail 'NetworkManager/nmcli missing'
    say 'Network not connected: interactive Wi-Fi recovery (password is requested securely)'
    sudo nmcli radio wifi on
    nmcli -f IN-USE,SSID,SIGNAL,SECURITY device wifi list --rescan yes || :
    local ssid
    read -r -p 'Wi-Fi SSID (blank to configure connection manually): ' ssid
    if [[ -n $ssid ]]; then
        nmcli --ask device wifi connect "$ssid" || fail 'Wi-Fi authentication failed; retry bash install resume'
    fi
    getent hosts github.com >/dev/null 2>&1 ||
        fail 'GitHub unreachable. Check nmcli connection, network and DNS, then resume'
}
# shellcheck source=scripts/installer/packages.sh
source "$REPO/scripts/installer/packages.sh"
tpm_enroll() {
    if tpm_token_ok; then
        if [[ ! -f $STATE/tpm-enrollment-boot-id ]]; then
            cat /proc/sys/kernel/random/boot_id > "$STATE/tpm-enrollment-boot-id"
        fi
        done_step tpm
        return 0
    fi
    say 'TPM2 LUKS auto-unlock enrollment (after first real encrypted boot)'
    secure_boot_active || fail 'Secure Boot is not active; enable it in UEFI, boot with LUKS password, then resume'
    local device
    device=$(sudo cryptsetup status cryptroot | awk '/^[[:space:]]*device:/ {print $2; exit}')
    [[ -b $device ]] || fail 'Cannot identify the active encrypted root partition'
    [[ $(sudo blkid -s TYPE -o value "$device") == crypto_LUKS ]] || fail 'Refusing non-LUKS TPM enrollment'
    printf 'The existing LUKS passphrase remains available in your private recovery repository.\n'
    local ok
    read -r -p 'Type TPM to enroll the current encrypted root for automatic unlock: ' ok
    [[ $ok == TPM ]] || fail 'TPM enrollment was not authorized'
    sudo python3 "$REPO/scripts/installer/bootstrap.py" enroll "$HOME/projects/arch-credentials" "$device"
    sudo cryptsetup luksDump "$device" | grep -q systemd-tpm2 || fail 'TPM token missing after enrollment'
    cat /proc/sys/kernel/random/boot_id > "$STATE/tpm-enrollment-boot-id"
    done_step tpm
    printf 'TPM_ENROLLED=PASS; reboot and prove automatic unlock before final READY.\n'
}
payloads() {

    say 'Materialize canonical workstation payloads'
    bash "$REPO/pilot/local-workflow-scripts.sh" validate
    bash "$REPO/pilot/secure-launch.sh" validate
    python3 "$REPO/scripts/installer/payloads.py" apply
    bash "$REPO/pilot/local-workflow-scripts.sh" record-current
    bash "$REPO/pilot/secure-launch.sh" record-current
    done_step payloads
}

files_resume() {
    # shellcheck disable=SC2034 # Shared strict dispatcher reads the local map.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    # Package deployment has its own native receipts; do not repeat Syu/builds.
    run_phase files_packages_ready
    run_phase payloads
    run_phase payload_verification
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    # shellcheck disable=SC2034 # Shared abort handler reads this value.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    ((FIRST_PHASE_FAILURE == 0)) || return "$FIRST_PHASE_FAILURE"
    printf 'FILES=PASS; WORKSTATION=NOT_PROVEN\n'
}
files_packages_ready() {
    has_step packages || fail 'Finish ./start packages at the recorded source before file deployment'
}
services_ready() {
    has_step packages && has_step payloads || fail 'Finish packages and files at the recorded source before services'
}
service_component() { python3 "$REPO/scripts/installer/services.py" apply "$1"; }
service_network() { service_component network; }
service_time() { service_component time; }
service_storage() { service_component storage; }
service_power() { service_component power; }
service_radio() { service_component radio; }
service_audio() { service_component audio; }
services_resume() {
    # shellcheck disable=SC2034 # Shared dispatcher reads the local result map.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0 component
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    run_phase services_ready
    for component in network time storage power radio audio; do
        run_phase "service_$component" service_component "$component"
    done
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    # shellcheck disable=SC2034 # Shared abort handler reads this value.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    ((FIRST_PHASE_FAILURE == 0)) || return "$FIRST_PHASE_FAILURE"
    done_step services
    printf 'SERVICES=PASS; WORKSTATION=NOT_PROVEN\n'
}
services_rollback() {
    local component result=0
    for component in audio radio power storage time network; do
        python3 "$REPO/scripts/installer/services.py" rollback "$component" || result=1
    done
    rm -f "$STATE/services.done"
    return "$result"
}
input_adapter() { bash "$REPO/desired/host/zenbook/input/reconcile.sh" apply; }
gesture_adapter() { bash "$REPO/desired/host/zenbook/gesture/reconcile.sh" apply; }
external_dependencies() { python3 "$REPO/scripts/installer/external.py" apply; }
payload_verification() { python3 "$REPO/scripts/installer/payloads.py" verify; }
post_update_snapshot() {
    pacman -Q | sha256sum | cut -d ' ' -f1 > "$STATE/post-update-packages.sha256"
    cat /proc/sys/kernel/random/boot_id > "$STATE/post-update-boot-id"
}
guest_session() {

    say 'Minimal guest GUI: no sudo, separate private home, Brave and Thunar launchers'
    sudo install -d -m 0700 -o guest -g guest /home/guest/.config/openbox
    sudo tee /home/guest/.xinitrc >/dev/null <<'INIT'
exec /usr/bin/openbox-session
INIT
    sudo tee /home/guest/.bash_profile >/dev/null <<'GUEST'
# Login at a TTY starts a minimal graphical session, never an administrator shell.
if [[ -z $DISPLAY && $(tty 2>/dev/null) == /dev/tty* ]]; then
    exec /usr/bin/startx
fi
GUEST
    sudo tee /home/guest/.config/openbox/rc.xml >/dev/null <<'XML'
<?xml version="1.0" encoding="UTF-8"?>
<openbox_config xmlns="http://openbox.org/3.4/rc">
  <keyboard>
    <keybind key="W-b"><action name="Execute"><command>brave</command></action></keybind>
    <keybind key="W-e"><action name="Execute"><command>thunar</command></action></keybind>
  </keyboard>
</openbox_config>
XML
    sudo tee /home/guest/.config/openbox/autostart >/dev/null <<'AUTOSTART'
brave >/dev/null 2>&1 &
thunar >/dev/null 2>&1 &
AUTOSTART
    if command -v xmllint >/dev/null 2>&1; then
        sudo xmllint --noout /home/guest/.config/openbox/rc.xml || fail 'Invalid guest Openbox XML'
    fi
    sudo chown guest:guest /home/guest/.xinitrc /home/guest/.bash_profile /home/guest/.config/openbox/*
    sudo chown guest:guest /home/guest/.config
    sudo chmod 0700 /home/guest
    sudo chmod 0644 /home/guest/.xinitrc /home/guest/.bash_profile /home/guest/.config/openbox/*
    sudo visudo -c
    done_step guest
}
howdy_setup() {
    if has_step howdy && howdy_semantics; then return 0; fi
    say 'Enroll Howdy face biometrics and insert bounded native PAM rules'
    if ! has_step face; then
        printf 'Face enrollment opens the camera; password fallback must remain usable.\n'
        sudo howdy add
        done_step face
    fi
    # Preflight all PAM anchors before changing either package-owned file.
    # Keep a root-only recovery copy and change only the specific auth rule.
    sudo python3 - <<'PY'
import os, pathlib, re, shutil, tempfile
root = pathlib.Path("/var/lib/arch-blueprint-install/pam-backup")
root.mkdir(parents=True, exist_ok=True, mode=0o700)
specs = [
    (pathlib.Path("/etc/pam.d/sudo"), "system-auth"),
    (pathlib.Path("/etc/pam.d/login"), "system-local-login"),
]
changes = []
for path, included in specs:
    original = path.read_text()
    lines = original.splitlines(keepends=True)
    anchor = re.compile(r"^\s*auth\s+include\s+" + re.escape(included) + r"\s*$")
    where = [i for i, line in enumerate(lines) if anchor.fullmatch(line.rstrip("\n"))]
    if len(where) != 1:
        raise SystemExit(f"Refuse ambiguous PAM anchor: {path}")
    existing = [i for i, line in enumerate(lines) if re.search(r"^\s*auth\s+sufficient\s+pam_howdy\.so\s*$", line)]
    if path.name == "login":
        gates = [i for i, line in enumerate(lines) if re.search(r"^\s*auth\s+required\s+pam_nologin\.so(?:\s|$)", line)]
        if len(gates) != 1 or gates[0] >= where[0] or (existing and gates[0] >= existing[0]):
            raise SystemExit("Refuse login PAM change: invalid pam_nologin gate")
    if existing:
        if len(existing) != 1 or existing[0] >= where[0]:
            raise SystemExit(f"Refuse unexpected pre-existing Howdy PAM position: {path}")
        continue
    if path.name == "login" and not any("pam_nologin.so" in x for x in lines[:where[0]]):
        raise SystemExit("Refuse login PAM change: missing pam_nologin gate")
    lines.insert(where[0], "auth        sufficient      pam_howdy.so\n")
    changes.append((path, original, "".join(lines)))
for path, original, replacement in changes:
    backup = root / (path.name + ".before-blueprint")
    if not backup.exists():
        shutil.copy2(path, backup)
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix=".blueprint-", delete=False) as tmp:
        os.fchmod(tmp.fileno(), path.stat().st_mode & 0o777)
        tmp.write(replacement.encode())
        tmp.flush()
        os.fsync(tmp.fileno())
        candidate = pathlib.Path(tmp.name)
    os.replace(candidate, path)
PY
    done_step howdy
}
database() {
    if bash "$REPO/scripts/setup-local-dev-db.sh" verify >/dev/null 2>&1; then return 0; fi
    say 'Restore accepted localhost-only development database'
    bash "$REPO/scripts/setup-local-dev-db.sh" apply
    bash "$REPO/scripts/setup-local-dev-db.sh" verify
    done_step database
}
providers() {
    require_network
    say 'Restore NVM and the accepted Node default'
    if has_step providers && provider_runtime; then return 0; fi
    if [[ ! -d $HOME/.nvm/.git ]]; then
        git clone https://github.com/nvm-sh/nvm.git "$HOME/.nvm"

    fi
    [[ $(git -C "$HOME/.nvm" remote get-url origin) == https://github.com/nvm-sh/nvm.git ]] || fail 'Unexpected NVM origin'
    [[ -z $(git -C "$HOME/.nvm" status --porcelain) ]] || fail 'NVM checkout has local changes'
    git -C "$HOME/.nvm" checkout --detach f0b0c6bb0b281ceeb106c8cf9ab8fde141215092
    set +u
    # shellcheck source=/dev/null
    source "$HOME/.nvm/nvm.sh"
    set -u
    nvm install 24.20.0
    nvm alias default 24.20.0
    say 'Install Codex CLI through the documented official source'
    if ! command -v codex >/dev/null 2>&1; then
        npm install -g @openai/codex
    fi
    command -v codex >/dev/null || fail 'Official Codex installer did not expose codex'
    if ! codex login status >/dev/null 2>&1; then
        say 'Authenticate Codex (browser/device flow; never paste a token into Git)'
        codex login --device-auth
    fi
    say 'Restore Neovim lock and generated editor providers'
    nvim --headless '+Lazy! restore' "+luafile $REPO/scripts/installer/editor.lua"
    cmp -s "$REPO/desired/portable/nvim/lazy-lock.json" "$HOME/.config/nvim/lazy-lock.json" || fail 'Editor provider restore changed canonical lock'
    done_step providers
}
vault_setup() {
    if has_step vault && vault_health; then return 0; fi
    say 'Recover private Vaultwarden server (Asyraf2003/vault)'
    require_network
    if ! gh auth status -h github.com >/dev/null 2>&1; then
        say 'Authenticate GitHub for private recovery repositories'
        gh auth login --hostname github.com --git-protocol https --web
    fi
    gh auth setup-git
    local path=$HOME/projects/vault remote confirm
    if [[ ! -e $path ]]; then
        gh repo clone Asyraf2003/vault "$path"
    fi
    [[ -d $path/.git ]] || fail "Vault path exists but is not a Git checkout"
    remote=$(git -C "$path" remote get-url origin)
    case "$remote" in
        https://github.com/Asyraf2003/vault|https://github.com/Asyraf2003/vault.git|git@github.com:Asyraf2003/vault|git@github.com:Asyraf2003/vault.git) ;;
        *) fail 'Vault origin is not the approved private recovery repository' ;;
    esac
    [[ -f $path/scripts/bootstrap.sh ]] || fail "Vault bootstrap missing"
    bash -n "$path/scripts/bootstrap.sh" || fail "Vault bootstrap syntax invalid"
    echo 'Vault restore requires a USB age recovery key, its passphrase, and Tailscale login.'
    echo 'The OLD vault server must be OFF to prevent divergent password databases.'
    echo 'No existing Vaultwarden database or container may already be running here.'
    read -r -p "Type RESTORE_VAULT only if the old server is OFF and recovery USB is available: " confirm
    [[ $confirm == RESTORE_VAULT ]] || fail 'Vault recovery deferred; resume after recovery prerequisites are ready'
    if [[ -f $STATE/vault-started && -d $HOME/vaultwarden-data ]]; then
        if vault_health; then done_step vault; return 0; fi
        fail 'Partial Vault recovery: official bootstrap refuses existing data. Preserve it; finish official Vault recovery before resume.'
    fi
    atomic_value "$STATE/vault-started" authorized
    bash "$path/scripts/bootstrap.sh"
    vault_health || fail 'Vault bootstrap returned without independent health proof'
    command -v vault >/dev/null 2>&1 || fail 'Vault bootstrap returned but vault command is missing'
    done_step vault
}
restore_note() {
    local destination=$1 owner=$2 source temporary line complete=0
    if [[ $owner == root ]]; then
        if sudo test -s "$destination"; then return 0; fi
    elif [[ -s $destination ]]; then return 0; fi
    if [[ $owner == root ]]; then
        sudo test ! -L /root/.config || fail 'Unsafe root config path'
        sudo test ! -L /root/.config/rclone || fail 'Unsafe root rclone path'
        sudo test ! -L "$destination" || fail 'Unsafe root secret path'
    else
        python3 - "$destination" <<'PYSAFE'
from pathlib import Path
import sys
p=Path(sys.argv[1])
if any(x.is_symlink() for x in (p,*p.parents)): sys.exit(1)
PYSAFE
    fi
    say "Restore Bitwarden Secure Note for $destination"
    read -r -p 'Existing recovery file path (blank to paste securely here): ' source
    temporary=$(mktemp "$STATE/recovery.XXXXXXXX")
    if [[ -n $source ]]; then
        [[ -f $source && ! -L $source ]] || { rm -f "$temporary"; fail 'Recovery input must be a regular file'; }
        cat -- "$source" > "$temporary"
    else
        printf 'Paste the exact Secure Note, then type END on a separate line. Input is hidden.\n'
        while IFS= read -rs line; do
            if [[ $line == END ]]; then complete=1; break; fi
            printf '%s\n' "$line" >> "$temporary"
        done
        unset line
        printf '\n'
        ((complete == 1)) || { rm -f "$temporary"; fail 'Recovery input interrupted'; }
    fi
    [[ -s $temporary ]] || { rm -f "$temporary"; fail 'Empty recovery artifact'; }
    if [[ $owner == root ]]; then
        sudo install -d -m 0700 -o root -g root /root/.config/rclone
        sudo install -m 0600 -o root -g root "$temporary" "$destination"
    else
        install -d -m 0700 "$(dirname "$destination")"
        install -m 0600 "$temporary" "$destination"
    fi
    rm -f "$temporary"
}
recover() {
    restore_note "$HOME/.ssh/id_ed25519" "$TARGET_USERNAME"
    restore_note "$HOME/.config/rclone/rclone.conf" "$TARGET_USERNAME"
    restore_note /root/.config/rclone/rclone.conf root
    private_artifact_permissions || fail 'Private artifact ownership/mode or path invalid'
    # Exact rclone restore identities are authoritative only before provider token refresh.
    if ! has_step recovery; then
        [[ $(sha256sum "$HOME/.config/rclone/rclone.conf" | cut -d ' ' -f1) == "$(recovery_hash home)" ]] || fail 'User rclone differs from accepted recovery artifact'
        [[ $(sudo sha256sum /root/.config/rclone/rclone.conf | cut -d ' ' -f1) == "$(recovery_hash root)" ]] || fail 'Root rclone differs from accepted recovery artifact'
    fi
    bash "$REPO/desired/host/zenbook/ssh-agent/reconcile.sh" setup
    ssh_identity_ok || fail 'Restored SSH fingerprint differs from canonical recovery contract'
    bash "$REPO/desired/host/zenbook/reconcile.sh" apply
    done_step recovery
}
github_projects() {
    require_network
    if ! gh auth status -h github.com >/dev/null 2>&1; then
        gh auth login --hostname github.com --git-protocol https --web
    fi
    gh auth setup-git
    local list=$HOME/.config/arch-blueprint/projects.list entry
    if [[ ! -f $list ]]; then
        printf '# One explicit owner/repository per line\n' > "$list"
    fi
    if ! grep -qvE '^[[:space:]]*(#|$)' "$list"; then
        say 'Enter required project repositories; the list remains resumable'
        while :; do
            read -r -p 'Project owner/repo (blank to finish): ' entry
            [[ -n $entry ]] || break
            printf '%s\n' "$entry" >> "$list"
        done
    fi
    local maps=$HOME/.config/arch-blueprint/private-recovery.tsv answer source path dest
    [[ -f $maps ]] || printf '# owner/repo<TAB>source/path<TAB>projects/target/.env\n' > "$maps"
    python3 "$REPO/scripts/installer/private.py" projects
    if ! grep -qvE '^[[:space:]]*(#|$)' "$maps" && ! python3 "$REPO/scripts/installer/private.py" verify >/dev/null 2>&1; then
        read -r -p 'Type NONE if no private environment files are needed, or MAP to enter sources: ' answer
        case "$answer" in
            NONE) python3 "$REPO/scripts/installer/private.py" none ;;
            MAP)
                while :; do
                    read -r -p 'Private source owner/repo (blank to finish): ' source
                    [[ -n $source ]] || break
                    read -r -p 'Committed source path: ' path
                    read -r -p 'Destination projects/name/path (must be Git-ignored): ' dest
                    printf '%s\t%s\t%s\n' "$source" "$path" "$dest" >> "$maps"
                done
                ;;
            *) fail 'Private recovery input pending; resume when the explicit source is available' ;;
        esac
    fi
    python3 "$REPO/scripts/installer/private.py" apply
    local maintenance=$HOME/projects/arch-blueprint-main
    if [[ ! -e $maintenance ]]; then
        git -C "$REPO" fetch origin main
        if git -C "$REPO" show-ref --verify --quiet refs/heads/main; then
            git -C "$REPO" worktree add "$maintenance" main
        else
            git -C "$REPO" worktree add -b main "$maintenance" origin/main
        fi
    fi
    env -u ARCH_BLUEPRINT_REPO "$HOME/bin/update-pc" --repo-preflight
    done_step projects
}
stage_first_session() {
    atomic_value "$STATE/first-session.pending" required
    # This temporary profile survives a failed startx and is replaced by the exact
    # canonical profile from the successfully started X client, before final proof.
    cat > "$HOME/.bash_profile" <<'PROFILE'
# One-time Blueprint verification after a normal authenticated TTY login.
REPO=$HOME/projects/arch/arch-blueprint
[[ -f $REPO/desired/portable/bash/bash_profile ]] && . "$REPO/desired/portable/bash/bash_profile"
if [[ -z ${DISPLAY:-} && $(tty 2>/dev/null) == /dev/tty* && -f $HOME/.local/state/arch-blueprint-install/first-session.pending ]]; then
    bash "$REPO/install" resume
fi
PROFILE
    chmod 0644 "$HOME/.bash_profile"
}
phase_dependencies() {
    case "$1" in
        # TPM tooling is already installed by the ISO foundation (ISO_EXTRA).
        packages|package_native|files_packages_ready|services_ready|foundation_boot|foundation_accounts|foundation_private) ;;
        service_*)
            if [[ ${ARCH_BLUEPRINT_SERVICES:-0} == 1 ]]; then echo services_ready; else echo 'packages payloads'; fi
            ;;
        package_yay|package_local_*|package_kernel) echo package_native ;;
        package_aur_howdy_git) echo 'package_native package_yay package_aur_python_dlib' ;;
        package_aur_*) echo 'package_native package_yay' ;;
        tpm_enroll)
            if [[ ${ARCH_BLUEPRINT_FOUNDATION:-0} == 1 ]]; then echo 'foundation_boot foundation_private'; fi
            ;;
        payloads)
            if [[ ${ARCH_BLUEPRINT_FILES:-0} == 1 ]]; then echo files_packages_ready; else echo packages; fi
            ;;
        guest_session|howdy_setup|database|vault_setup|post_update_snapshot) echo packages ;;
        input_adapter|gesture_adapter|providers|github_projects|external_dependencies) echo 'packages payloads' ;;
        recover) echo 'payloads vault_setup' ;;
        payload_verification) echo payloads ;;
        *) return 1 ;;
    esac
}
phase_category() {
    case "$1" in
        packages|package_*|files_packages_ready|providers|database|post_update_snapshot) echo PACKAGES ;;
        tpm_enroll|howdy_setup|recover) echo SECURITY ;;
        payloads|external_dependencies|payload_verification) echo OPENBOX ;;
        services_ready|service_*) echo FEATURES ;;
        guest_session|foundation_accounts) echo ACCOUNTS ;;
        vault_setup) echo VAULT ;;
        github_projects) echo PROJECTS ;;
        handoff|foundation_boot|foundation_private) echo BOOT ;;
        *) echo FEATURES ;;
    esac
}
record_phase() {
    local phase=$1 status=$2 reason=$3 previous
    PHASE_RESULTS[$phase]=$status
    previous=$(cat "$STATE/provisioning.tsv")
    atomic_value "$STATE/provisioning.tsv" "${previous:+$previous$'\n'}$(phase_category "$phase")"$'\t'"PROVISIONING_$phase"$'\t'"$status"$'\t'"$reason"
    printf 'PHASE=%s STATUS=%s REASON=%s\n' "$phase" "$status" "$reason"
}
run_phase() {
    local phase=$1 dependency blocked='' result dependencies
    shift
    CURRENT_PHASE=$phase
    CURRENT_CATEGORY=$(phase_category "$phase")
    dependencies=$(phase_dependencies "$phase")
    for dependency in $dependencies; do
        if [[ ${PHASE_RESULTS[$dependency]:-UNVERIFIED} != PASS ]]; then
            blocked+=${blocked:+,}$dependency
        fi
    done
    if [[ -n $blocked ]]; then
        record_phase "$phase" BLOCKED "requires:$blocked"
        return 0
    fi
    # No if/! context: a fresh strict subshell must retain errexit inside the
    # phase. Only the parent collects its status and continues independent work.
    trap - ERR
    set +e
    (
        trap - INT TERM
        set -Eeuo pipefail
        IN_PHASE_WORKER=1
        # Optional native package handler/arguments keep package jobs in this
        # same strict dispatcher and durable report, without eval or a new runner.
        if (($#)); then "$@"; else "$phase"; fi
    )
    result=$?
    set -e
    trap 'provisioning_failed "$?"' ERR
    if ((result == 130 || result == 143)); then provisioning_failed "$result"; fi
    if ((result)); then
        record_phase "$phase" FAIL "exit:$result"
        if ((FIRST_PHASE_FAILURE == 0)); then FIRST_PHASE_FAILURE=$result; fi
    else
        record_phase "$phase" PASS complete
    fi
}
provisioning_failed() {
    local result=$1 findings
    trap - ERR INT TERM
    set +e
    findings=$(mktemp "$STATE/findings.XXXXXXXX")
    printf '%s\tPROVISIONING_ABORT_%s\tFAIL\n' "${CURRENT_CATEGORY:-FEATURES}" "${CURRENT_PHASE:-UNKNOWN}" > "$findings"
    python3 "$REPO/scripts/installer/report.py" "$findings" "$STATE"
    rm -f "$findings"
    printf 'PROVISIONING=FAILED PHASE=%s; preserve the target and run bash install resume.\n' "${CURRENT_PHASE:-UNKNOWN}" >&2
    exit "$result"
}
finish_handoff() {
    CURRENT_PHASE=handoff
    CURRENT_CATEGORY=BOOT
    stage_first_session
    done_step provisioned
    rm -f "$STATE/pending" "$HOME/.bash_profile.canonical"
    sudo bash -c 'printf "POSTBOOT\n" > /var/lib/arch-blueprint-install/phase'
    printf 'PROVISIONING=PASS; log in as %s after reboot. Openbox and verification will open automatically once.\n' "$TARGET_USERNAME"
    CURRENT_PHASE=reboot
    sudo systemctl reboot
    trap - ERR INT TERM
}
install_resume() {
    # Resume a crash between successful provisioning and the atomic handoff files.
    # This branch only completes login/reboot staging; it cannot format storage.
    if has_step handoff-ready && [[ -f $STATE/pending || ! -f $STATE/provisioned.done ]]; then
        trap 'provisioning_failed "$?"' ERR
        trap 'provisioning_failed 130' INT
        trap 'provisioning_failed 143' TERM
        finish_handoff
        return
    fi
    if [[ -f $STATE/provisioned.done ]]; then
        if [[ -f $STATE/first-session.pending && -z ${DISPLAY:-} ]]; then
            if ! tpm_reboot_observed; then
                say 'Provisioning is complete; retry the required post-enrollment reboot'
                sudo systemctl reboot
                return
            fi
            # The verifier runs inside this X session and acquires its own lock.
            # Release our fd before starting X; otherwise it remains held for the
            # entire desktop lifetime (and is inherited by its processes).
            exec 9>&-
            trap - EXIT
            startx /usr/bin/bash "$REPO/scripts/installer/first-session.sh"
            return
        fi
        verify_report
        return
    fi
    [[ -f $STATE/pending ]] || fail 'No active first-boot installation'
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0 phase
    atomic_value "$STATE/provisioning.tsv" ''
    # Invalidate stale READY before any target mutation, including on interruption.
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    for phase in packages tpm_enroll payloads service_network service_time service_storage service_power service_radio service_audio input_adapter gesture_adapter \
        guest_session howdy_setup database providers vault_setup recover \
        github_projects external_dependencies payload_verification post_update_snapshot; do
        run_phase "$phase"
    done
    if ((FIRST_PHASE_FAILURE)); then
        record_phase handoff BLOCKED requires:complete-provisioning
    fi
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    if ((FIRST_PHASE_FAILURE)); then
        printf 'PROVISIONING=PARTIAL; independent work finished. Pending state retained for resume.\n' >&2
        CURRENT_PHASE=''
        trap - ERR INT TERM
        return "$FIRST_PHASE_FAILURE"
    fi
    say 'Provisioning complete; reboot for TPM and real Openbox proof'
    # A durable prepared checkpoint makes interrupted finalization resumable.
    done_step handoff-ready
    finish_handoff
}
secure_boot_active() {
    local p
    p=$(compgen -G '/sys/firmware/efi/efivars/SecureBoot-*' | head -n1 || :)
    [[ -n $p ]] || return 1
    [[ $(sudo od -An -tu1 -j4 -N1 "$p" | tr -d '[:space:]') == 1 ]]
}
tpm_reboot_observed() {
    [[ -f $STATE/tpm-enrollment-boot-id ]] || return 1
    local original current
    IFS= read -r original < "$STATE/tpm-enrollment-boot-id"
    IFS= read -r current < /proc/sys/kernel/random/boot_id
    [[ -n $original && -n $current && $original != "$current" ]]
}
manifest_ok() {
    local kind=$1 file pkg
    if [[ $kind == native ]]; then
        file=$REPO/desired/host/zenbook/packages/native.txt
    else
        file=$REPO/desired/host/zenbook/packages/foreign.txt
    fi
    while IFS= read -r pkg; do
        [[ -z $pkg || $pkg == \#* ]] && continue
        if [[ $kind == native ]]; then
            pacman -Qq -- "$pkg" >/dev/null 2>&1 || return 1
        else
            pacman -Qq -- "$pkg" >/dev/null 2>&1 || return 1
        fi
    done < "$file"
}
tpm_token_ok() {
    local device
    device=$(sudo cryptsetup status cryptroot | awk '/^[[:space:]]*device:/ {print $2; exit}') || return 1
    [[ -b $device ]] || return 1
    sudo cryptsetup luksDump --dump-json-metadata "$device" | python3 -c '
import json,sys
m=json.load(sys.stdin)
valid=any(t.get("type")=="systemd-tpm2" and t.get("tpm2-pcrs")==[7] and t.get("keyslots") for t in m.get("tokens",{}).values())
sys.exit(0 if valid and m.get("keyslots") else 1)'
}
howdy_semantics() { python3 "$REPO/scripts/installer/runtime.py" pam; }
recovery_hash() {
    python3 - "$REPO/docs/19-private-recovery.md" "$1" <<'PY'
import pathlib,re,sys
text=pathlib.Path(sys.argv[1]).read_text()
match=re.search(re.escape(sys.argv[2])+r' rclone sha256:\s*`([0-9a-f]{64})`', text)
if not match: sys.exit(1)
print(match[1])
PY
}
private_artifact_permissions() {
    [[ ! -L $HOME/.ssh && ! -L $HOME/.config && ! -L $HOME/.config/rclone ]] || return 1
    [[ -f $HOME/.ssh/id_ed25519 && ! -L $HOME/.ssh/id_ed25519 && $(stat -c '%u:%g:%a' "$HOME/.ssh/id_ed25519") == "$TARGET_UID:$TARGET_GID:600" ]] || return 1
    [[ -f $HOME/.config/rclone/rclone.conf && ! -L $HOME/.config/rclone/rclone.conf && $(stat -c '%u:%g:%a' "$HOME/.config/rclone/rclone.conf") == "$TARGET_UID:$TARGET_GID:600" ]] || return 1
    sudo test ! -L /root/.config/rclone || return 1
    sudo test ! -L /root/.config/rclone/rclone.conf || return 1
    [[ $(sudo stat -c '%u:%g:%a' /root/.config/rclone/rclone.conf) == 0:0:600 ]]
}
ssh_identity_ok() {
    local expected actual
    expected=$(sed -n 's/.*`\(SHA256:[A-Za-z0-9+/]*\)`.*/\1/p' "$REPO/docs/19-private-recovery.md")
    [[ -n $expected ]] || return 1
    actual=$(ssh-keygen -E sha256 -lf "$HOME/.ssh/id_ed25519.pub" | awk '{print $2}') || return 1
    [[ $expected == "$actual" ]]
}
vault_health() {
    local path=$HOME/projects/vault fqdn ip
    [[ -d $path/.git && $(stat -c '%u:%a' "$path/.env") == "$TARGET_UID:600" ]] || return 1
    [[ $(gh repo view Asyraf2003/vault --json visibility --jq .visibility) == PRIVATE ]] || return 1
    [[ $(sudo docker container inspect --format '{{.State.Running}}' vaultwarden) == true ]] || return 1
    [[ $(stat -c '%u:%a' "$HOME/vaultwarden-data") == "$TARGET_UID:700" ]] || return 1
    [[ $(sudo sqlite3 -readonly "$HOME/vaultwarden-data/db.sqlite3" 'PRAGMA integrity_check;') == ok ]] || return 1
    systemctl is-active --quiet tailscaled.service || return 1
    systemctl is-enabled --quiet vaultwarden-backup.timer || return 1
    systemctl is-active --quiet vaultwarden-backup.timer || return 1
    [[ $(sudo stat -c '%u:%a' /etc/systemd/system/vaultwarden-backup.service) =~ ^0:(600|644)$ ]] || return 1
    fqdn=$(tailscale status --json | python3 -c 'import json,sys; s=json.load(sys.stdin); assert s["BackendState"]=="Running"; print(s["Self"]["DNSName"].rstrip("."))') || return 1
    [[ $fqdn == *.ts.net ]] || return 1
    ip=$(tailscale ip -4 | head -n1) || return 1
    curl --fail --silent --show-error --max-time 30 --resolve "$fqdn:443:$ip" "https://$fqdn/alive" >/dev/null
}
accounts_ok() {
    local account
    [[ $(getent passwd "$TARGET_USERNAME" | cut -d: -f3-4,6-7) == "$TARGET_UID:$TARGET_GID:$TARGET_HOME:$TARGET_SHELL" ]] || return 1
    [[ $(sudo stat -c '%u:%g:%a' "/etc/sudoers.d/10-$TARGET_USERNAME-nopasswd") == 0:0:440 ]] || return 1
    local expected actual
    expected=$(python3 "$REPO/scripts/installer/identity.py" sudoers 10-asyraf-nopasswd) || return 1
    actual=$(sudo cat "/etc/sudoers.d/10-$TARGET_USERNAME-nopasswd") || return 1
    [[ $actual == "$expected" ]] || return 1
    sudo visudo -c || return 1
    sudo -n true || return 1
    id -nG "$TARGET_USERNAME" | grep -Eq '(^| )wheel( |$)' || return 1
    for account in root "$TARGET_USERNAME" guest; do
        [[ $(sudo passwd -S "$account" | awk '{print $2}') == P ]] || return 1
    done
    [[ $(stat -c '%u:%g:%a' "$HOME") == "$TARGET_UID:$TARGET_GID:700" ]]
}
guest_account_ok() {
    local groups uid gid listing
    groups=$(id -nG guest) || return 1
    [[ $groups != '' ]] || return 1
    if grep -Eq '(^| )(wheel|sudo|docker|disk|storage)( |$)' <<< "$groups"; then return 1; fi
    # Native sudo 1.9.17p2 can return 0 while listing no permission for another
    # user. Require its explicit negative policy result, not that exit status.
    listing=$(sudo env LC_ALL=C sudo -l -U guest 2>&1) || :
    [[ $listing == "User guest is not allowed to run sudo on $TARGET_HOSTNAME." ]] || return 1
    uid=$(id -u guest) || return 1
    gid=$(id -g guest) || return 1
    [[ $(sudo stat -c '%u:%g:%a' /home/guest) == "$uid:$gid:700" ]] || return 1
    sudo -u guest test ! -r "$TARGET_HOME/.ssh/id_ed25519" || return 1
    sudo -u guest test ! -r /root/.config/rclone/rclone.conf
}
guest_no_sudo() {
    guest_account_ok || return 1
    [[ $(sudo stat -c '%u:%g:%a' /home/guest/.config/openbox/rc.xml) == "$(id -u guest):$(id -g guest):644" ]]
}
source_clean() {
    local status
    status=$(git -C "$REPO" status --porcelain) || return 1
    [[ -z $status ]]
}
graphical_session() { [[ -n ${DISPLAY:-} ]] && pgrep -u "$USER" -x openbox >/dev/null; }
provider_runtime() {
    [[ -f $HOME/.nvm/nvm.sh ]] || return 1
    bash -c 'set +u; source "$HOME/.nvm/nvm.sh"; nvm use default >/dev/null && [[ $(node --version) == v24.20.0 ]] && codex --version >/dev/null && codex login status >/dev/null' || return 1
    python3 "$REPO/scripts/installer/runtime.py" editor "$REPO" || return 1
}
acceptance_current() {
    [[ -f $STATE/runtime-accepted.sha256 ]] || return 1
    local current
    current=$(python3 "$REPO/scripts/installer/runtime.py" fingerprint "$REPO") || return 1
    [[ $(cat "$STATE/runtime-accepted.sha256") == "$current" ]]
}
update_observed() {
    [[ -f $STATE/post-update-packages.sha256 && -f $STATE/post-update-boot-id ]] || return 1
    [[ $(pacman -Q | sha256sum | cut -d ' ' -f1) == "$(cat "$STATE/post-update-packages.sha256")" ]] || return 1
    [[ $(cat /proc/sys/kernel/random/boot_id) != "$(cat "$STATE/post-update-boot-id")" ]] || return 1
    python3 "$REPO/scripts/installer/runtime.py" signing-hooks || return 1
    acceptance_current
}
invalidate_report() {
    local findings
    findings=$(mktemp "$STATE/findings.XXXXXXXX")
    python3 "$REPO/scripts/installer/report.py" "$findings" "$STATE" >/dev/null || :
    rm -f "$findings"
}
verify_with_acceptance() {
    # Acceptance is interactive and may be cancelled before runtime checks begin.
    invalidate_report
    accept_runtime
    verify_report
}
verify_report() {
    local findings context status=0
    findings=$(mktemp "$STATE/findings.XXXXXXXX")
    context=$(mktemp "$STATE/context.XXXXXXXX")
    # Invalidate an older READY before starting external runtime checks. A killed
    # verifier leaves an explicit incomplete assessment, never the previous PASS.
    python3 "$REPO/scripts/installer/report.py" "$findings" "$STATE" >/dev/null || :
    python3 "$REPO/scripts/installer/runtime.py" context "$REPO" > "$context"
    python3 "$REPO/scripts/installer/report.py" "$findings" "$STATE" "$context" >/dev/null || :
    record() { printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$findings"; }
    check() {
        local category=$1 name=$2; shift 2
        if "$@" >/dev/null 2>&1; then record "$category" "$name" PASS
        else record "$category" "$name" FAIL; fi
    }
    pending_check() {
        local category=$1 name=$2; shift 2
        if "$@" >/dev/null 2>&1; then record "$category" "$name" PASS
        else record "$category" "$name" UNVERIFIED; fi
    }
    check BOOT TARGET_IDENTITY target_context
    check BOOT ROOT_LUKS sudo cryptsetup status cryptroot
    check BOOT DIRECT_UKI_BOOT python3 "$REPO/scripts/installer/runtime.py" boot-path
    check BOOT UKI_KERNEL_MATCH python3 "$REPO/scripts/installer/runtime.py" uki
    check SECURITY SECURE_BOOT_ENABLED secure_boot_active
    check SECURITY SIGNED_BOOT_ARTIFACTS python3 "$REPO/scripts/installer/runtime.py" signatures
    check SECURITY TPM_ENROLLMENT tpm_token_ok
    pending_check SECURITY TPM_REBOOTED tpm_reboot_observed
    check SECURITY PAM_HOWDY_SEMANTICS howdy_semantics
    check SECURITY PRIVATE_PERMISSIONS private_artifact_permissions
    pending_check SECURITY AUTH_AND_RECOVERY_BEHAVIOR acceptance_current
    check ACCOUNTS ACCOUNT_POLICY accounts_ok
    check ACCOUNTS GUEST_NOSUDO guest_no_sudo
    pending_check ACCOUNTS GUEST_DESKTOP_BEHAVIOR acceptance_current
    check PACKAGES INSTALLER_DEPENDENCIES pacman -Qq zram-generator tpm2-tss systemd-ukify openssh acpid unzip
    check PACKAGES NATIVE_MANIFEST manifest_ok native
    check PACKAGES AUR_MANIFEST manifest_ok foreign
    check PACKAGES DEVELOPER_PROVIDERS provider_runtime
    check PACKAGES DEV_DATABASE bash "$REPO/scripts/setup-local-dev-db.sh" verify
    check OPENBOX EXTERNAL_DEPENDENCIES python3 "$REPO/scripts/installer/external.py" verify
    check OPENBOX CANONICAL_PAYLOADS python3 "$REPO/scripts/installer/payloads.py" verify
    pending_check OPENBOX GRAPHICAL_SESSION graphical_session
    check FEATURES SOURCE_CLEAN source_clean
    check FEATURES HOST_RECONCILE bash "$REPO/desired/host/zenbook/reconcile.sh" verify
    check FEATURES SSH_IDENTITY ssh_identity_ok
    pending_check FEATURES ACCEPTED_HARDWARE_BEHAVIOR acceptance_current
    check VAULT VAULT_RESTORE_CHECKPOINT has_step vault
    check VAULT VAULT_HEALTH vault_health
    check PROJECTS GITHUB_AUTH gh auth status -h github.com
    check PROJECTS PROJECT_RECOVERY python3 "$REPO/scripts/installer/private.py" verify-projects
    check PROJECTS MAINTENANCE_WORKTREE env -u ARCH_BLUEPRINT_REPO "$HOME/bin/update-pc" --repo-preflight
    check PRIVATE_ENV PRIVATE_RECOVERY python3 "$REPO/scripts/installer/private.py" verify
    pending_check UPDATE_COMPATIBILITY POST_UPDATE_RUNTIME update_observed
    if python3 "$REPO/scripts/installer/report.py" "$findings" "$STATE" "$context"; then status=0; else status=1; fi
    rm -f "$findings" "$context"
    printf 'REPORT_FILE=%s\nREPORT_JSON=%s\n' "$STATE/installation-report.txt" "$STATE/installation-report.json"
    return "$status"
}
accept_runtime() {
    graphical_session || fail 'Run acceptance from a real startx/Openbox terminal'
    tpm_reboot_observed || fail 'Reboot after TPM enrollment before accepting runtime proof'
    [[ -f $STATE/provisioned.done && ! -f $STATE/pending ]] || fail 'Complete provisioning before acceptance'
    local answer
    printf 'Confirm each tested contract; leave any unproven item pending with Ctrl+C.\n'
    read -r -p 'Type AUTO if this reboot unlocked LUKS automatically without a password: ' answer
    [[ $answer == AUTO ]] || fail 'TPM auto-unlock pending'
    printf 'Test LUKS recovery passphrase, Howdy face success AND password fallback for login/browser.\n'
    read -r -p 'Type AUTH if all authentication and off-machine recovery checks passed: ' answer
    [[ $answer == AUTH ]] || fail 'Authentication proof pending'
    printf 'Log in as guest: Brave and Thunar work; guest cannot read operator/root private files or sudo.\n'
    read -r -p 'Type GUEST if these guest behavior checks passed: ' answer
    [[ $answer == GUEST ]] || fail 'Guest behavior pending'
    printf 'Test canonical shortcuts/autostart, Brave F11, audio, network, touchpad, NumberPad, gestures, keyboard and accepted hardware controls.\n'
    printf 'Test the developer environment, editor tools and recovered projects/environment. This acceptance applies to the current package set after the installer update.\n'
    read -r -p 'Type ACCEPT only if every accepted canonical behavior passed: ' answer
    [[ $answer == ACCEPT ]] || fail 'Behavioral proof pending'
    local fingerprint
    fingerprint=$(python3 "$REPO/scripts/installer/runtime.py" fingerprint "$REPO")
    atomic_value "$STATE/runtime-accepted.sha256" "$fingerprint"
}
# Sourcing exposes functions for isolated tests only and performs no target actions.
if [[ ${BASH_SOURCE[0]} != "$0" ]]; then return 0; fi
# shellcheck source=scripts/installer/foundation.sh
source "$REPO/scripts/installer/foundation.sh"
# Refuse unrelated installed machines before creating state, locks, or invoking adapters.
target_context || fail 'Not the recorded encrypted installation target (identity/context mismatch)'
case ${1:-} in
    check)
        [[ $# -eq 1 ]] || fail 'Usage: bash install check'
        printf 'TARGET_CONTEXT=PASS\n'
        ;;
    resume|verify|foundation|packages|files|files-rollback|services|services-rollback)
        [[ $# -eq 1 || ( $1 == verify && $# -eq 2 && $2 == --accept ) ]] || fail 'Invalid arguments'
        python3 - "$STATE" <<'PYSAFE'
from pathlib import Path
import sys
p=Path(sys.argv[1])
if any(x.is_symlink() for x in (p,*p.parents)): sys.exit(1)
PYSAFE
        mkdir -p "$STATE"
        [[ $(stat -c '%u:%g:%a' "$STATE") == "$TARGET_UID:$TARGET_GID:700" ]] || fail 'State must be owned privately by the operator'
        [[ ! -L $STATE ]] || fail 'State directory cannot be a symlink'
        installer_lock "$STATE/installer.lock"
        trap 'rm -f -- "$STATE"/recovery.* "$STATE"/findings.* "$STATE"/context.*' EXIT
        if [[ $1 == services-rollback ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            services_rollback
        elif [[ $1 == services ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            services_resume
        elif [[ $1 == files-rollback ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            python3 "$REPO/scripts/installer/payloads.py" rollback
            rm -f "$STATE/payloads.done"
        elif [[ $1 == files ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            files_resume
        elif [[ $1 == packages ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            packages_resume
        elif [[ $1 == foundation ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            foundation_resume
        elif [[ $1 == resume ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            install_resume
        else
            if [[ ${2:-} == --accept ]]; then verify_with_acceptance
            else verify_report; fi
        fi
        ;;
    *) fail 'Usage: bash install [check|resume|verify [--accept]]' ;;
esac
