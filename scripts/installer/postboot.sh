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
# shellcheck source=scripts/installer/vault.sh
source "$REPO/scripts/installer/vault.sh"
# shellcheck source=scripts/installer/recovery.sh
source "$REPO/scripts/installer/recovery.sh"
# shellcheck source=scripts/installer/keyring.sh
source "$REPO/scripts/installer/keyring.sh"
# shellcheck source=scripts/installer/assets.sh
source "$REPO/scripts/installer/assets.sh"
# shellcheck source=scripts/installer/auth.sh
source "$REPO/scripts/installer/auth.sh"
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
    local credentials=${ARCH_BLUEPRINT_CREDENTIALS_DIR:-$HOME/projects/arch-credentials}
    if [[ -f $credentials/recovery-view.json ]]; then
        sudo python3 "$REPO/scripts/installer/paired_boot.py" finish "$credentials" "$device"
    else
        printf 'The existing LUKS opening input remains available in your private recovery snapshot.\n'
        local ok
        read -r -p 'Type TPM to enroll the current encrypted root for automatic unlock: ' ok
        [[ $ok == TPM ]] || fail 'TPM enrollment was not authorized'
        sudo python3 "$REPO/scripts/installer/bootstrap.py" enroll "$credentials" "$device"
    fi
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
    local -a guest_files=(/home/guest/.xinitrc /home/guest/.bash_profile
        /home/guest/.config/openbox/rc.xml /home/guest/.config/openbox/autostart)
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
    # The operator cannot expand a glob inside guest's private0700 home.
    # Pass the four owned paths explicitly; sudo resolves them after elevation.
    sudo chown guest:guest "${guest_files[@]}"
    sudo chown guest:guest /home/guest/.config
    sudo chmod 0700 /home/guest
    sudo chmod 0644 "${guest_files[@]}"
    sudo visudo -c
    done_step guest
}
database() {
    if bash "$REPO/scripts/setup-local-dev-db.sh" verify >/dev/null 2>&1; then return 0; fi
    say 'Restore accepted localhost-only development database'
    bash "$REPO/scripts/setup-local-dev-db.sh" apply
    bash "$REPO/scripts/setup-local-dev-db.sh" verify
    done_step database
}
node_provider() {
    say 'Restore NVM and the accepted Node default'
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
    done_step node_provider
}
codex_provider() {
    say 'Install Codex CLI using the official standalone installer'
    if ! command -v codex >/dev/null 2>&1; then
        curl -fsSL https://chatgpt.com/codex/install.sh | sh
    fi
    command -v codex >/dev/null || fail 'Official Codex installer did not expose codex'
    done_step codex_provider
}
codex_auth() {
    command -v codex >/dev/null || fail 'Codex CLI installation did not complete'
    if ! codex login status >/dev/null 2>&1; then
        say 'Sign in to Codex using the private guide; complete the displayed device flow locally'
        codex login --device-auth
    fi
    codex login status >/dev/null 2>&1 || fail 'Codex sign-in is not complete; rerun resume after signing in'
    done_step codex_auth
}
claude_provider() {
    say "Install Claude Code using Anthropic's official native installer"
    if ! command -v claude >/dev/null 2>&1; then
        curl -fsSL https://claude.ai/install.sh | bash
    fi
    command -v claude >/dev/null || fail 'Official Claude Code installer did not expose claude'
    done_step claude_provider
}
claude_auth() {
    command -v claude >/dev/null || fail 'Claude Code installation did not complete'
    if ! claude auth status --json >/dev/null 2>&1; then
        say 'Sign in to Claude Code using the private guide; complete the browser flow locally'
        claude auth login
    fi
    claude auth status --json >/dev/null 2>&1 || fail 'Claude sign-in is not complete; rerun resume after signing in'
    done_step claude_auth
}
editor_providers() {
    say 'Restore Neovim lock and generated editor providers'
    nvim --headless '+Lazy! restore' "+luafile $REPO/scripts/installer/editor.lua"
    cmp -s "$REPO/desired/portable/nvim/lazy-lock.json" "$HOME/.config/nvim/lazy-lock.json" || fail 'Editor provider restore changed canonical lock'
    done_step editor_providers
}
provider_network() { require_network; }
github_projects() {
    if ! gh auth status -h github.com >/dev/null 2>&1; then
        gh auth login --hostname github.com --git-protocol https --web
    fi
    gh auth setup-git
    local credentials=${ARCH_BLUEPRINT_CREDENTIALS_DIR:-$HOME/projects/arch-credentials}
    if [[ -f $credentials/recovery-view.json ]]; then
        python3 "$REPO/scripts/installer/recovery_consumer.py" --verify-view "$credentials"
    else
    [[ -d $credentials/.git && -f $credentials/inputs/projects.json ]] || fail 'Private project input repo or inputs/projects.json is missing'
    local credential_origin
    credential_origin=$(git -C "$credentials" remote get-url origin)
    case "$credential_origin" in
        https://github.com/Asyraf2003/arch-credentials|https://github.com/Asyraf2003/arch-credentials.git|git@github.com:Asyraf2003/arch-credentials|git@github.com:Asyraf2003/arch-credentials.git) ;;
        *) fail 'Private project input origin mismatch' ;;
    esac
    [[ -z $(git -C "$credentials" status --porcelain) ]] || fail 'Private project input checkout has local changes; preserve them and push through the private guide'
    git -c credential.helper= -c 'credential.helper=!gh auth git-credential' -C "$credentials" \
        fetch https://github.com/Asyraf2003/arch-credentials.git main:refs/remotes/origin/main
    git -C "$credentials" merge --ff-only origin/main
    fi
    python3 "$REPO/scripts/installer/project_inputs.py" "$credentials/inputs/projects.json" "$HOME/.config/arch-blueprint"
    python3 "$REPO/scripts/installer/private.py" projects
    if grep -qvE '^[[:space:]]*(#|$)' "$HOME/.config/arch-blueprint/private-recovery.tsv"; then
        python3 "$REPO/scripts/installer/private.py" apply
    else
        python3 "$REPO/scripts/installer/private.py" none
    fi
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
    local profile=$HOME/.bash_profile bridge=$REPO/scripts/installer/first-login-profile.sh
    local skeleton=/etc/skel/.bash_profile backup=$STATE/first-session-profile.before
    if [[ -e $profile || -L $profile ]]; then
        [[ -f $profile && ! -L $profile && $(stat -c '%u:%g:%a' "$profile") == "$TARGET_UID:$TARGET_GID:644" ]] ||
            fail 'Existing login profile is not a regular selected-user 0644 file; preserved'
        if ! cmp -s -- "$bridge" "$profile"; then
            [[ -f $skeleton && ! -L $skeleton && $(pacman -Qqo -- "$skeleton") == bash &&
               $(stat -c '%a' "$skeleton") == 644 ]] || fail 'Existing login profile differs from the exact native bash skeleton; preserved'
            cmp -s -- "$skeleton" "$profile" || fail 'Existing login profile differs from the exact native bash skeleton; preserved'
            if [[ -e $backup || -L $backup ]]; then
                [[ -f $backup && ! -L $backup && $(stat -c '%u:%g:%a' "$backup") == "$TARGET_UID:$TARGET_GID:600" ]] || fail 'Existing first-session profile backup differs; preserved'
                cmp -s -- "$backup" "$profile" || fail 'Existing first-session profile backup differs; preserved'
            else
                install -m 0600 -- "$profile" "$backup"
            fi
        fi
    fi
    atomic_value "$STATE/first-session.pending" required
    # The bridge is itself a committed source file and supports retry from a
    # normal authenticated TTY until the graphical payload receipt is finalized.
    install -m 0644 "$REPO/scripts/installer/first-login-profile.sh" "$HOME/.bash_profile"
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
        guest_session|database|post_update_snapshot) echo packages ;;
        vault_ready)
            if [[ ${ARCH_BLUEPRINT_VAULT:-0} != 1 ]]; then echo packages; fi
            ;;
        vault_source) echo vault_ready ;;
        vault_packages) echo vault_source ;;
        vault_provider|vault_restore) echo vault_packages ;;
        vault_server) echo vault_restore ;;
        vault_tailnet|vault_backup) echo vault_server ;;
        vault_client) echo 'vault_provider vault_tailnet' ;;
        vault_setup) echo 'vault_backup vault_client' ;;
        input_adapter|gesture_adapter|provider_network|external_dependencies) echo 'packages payloads' ;;
        github_projects) echo 'packages payloads provider_network' ;;
        node_provider|codex_provider|claude_provider|editor_providers) echo 'packages payloads provider_network' ;;
        codex_auth) echo 'provider_network codex_provider' ;;
        claude_auth) echo 'provider_network claude_provider' ;;
        recovery_ready)
            if [[ ${ARCH_BLUEPRINT_RECOVERY:-0} != 1 ]]; then echo payloads; fi
            ;;
        recovery_vault_ready)
            if [[ ${ARCH_BLUEPRINT_RECOVERY:-0} != 1 && -n $(recovery_dependency any) ]]; then echo vault_setup; fi
            ;;
        recovery_ssh_file) echo recovery_ready "$(recovery_dependency ssh_key)" ;;
        recovery_user_rclone) echo recovery_ready "$(recovery_dependency user_rclone)" ;;
        recovery_root_rclone) echo recovery_ready "$(recovery_dependency root_rclone)" ;;
        recovery_ssh_agent) echo recovery_ssh_file ;;
        recovery_ssh_auth) echo recovery_ssh_agent ;;
        recover) echo 'recovery_ssh_auth recovery_user_rclone recovery_root_rclone' ;;
        keyring_ready)
            if [[ ${ARCH_BLUEPRINT_KEYRING:-0} != 1 ]]; then echo 'packages payloads'; fi
            ;;
        keyring_files) echo keyring_ready ;;
        keyring_reseal) echo keyring_files ;;
        keyring_activate) echo keyring_reseal ;;
        keyring_complete) echo keyring_activate ;;
        auth_ready) ;;
        auth_ir)
            if [[ ${ARCH_BLUEPRINT_AUTH:-0} == 1 ]]; then echo auth_ready; else echo asset_camera; fi
            ;;
        auth_preflight) echo auth_ir ;;
        auth_files) echo auth_preflight ;;
        auth_models) echo auth_files ;;
        auth_enroll) echo auth_models ;;
        auth_pam) echo auth_enroll ;;
        howdy_setup) echo auth_pam ;;
        asset_ready) ;;
        asset_*)
            if [[ ${ARCH_BLUEPRINT_ASSET:-0} == 1 ]]; then echo asset_ready; else echo 'packages payloads'; fi
            ;;
        payload_verification) echo payloads ;;
        *) return 1 ;;
    esac
}
phase_category() {
    case "$1" in
        packages|package_*|files_packages_ready|provider_network|node_provider|codex_provider|codex_auth|claude_provider|claude_auth|editor_providers|database|post_update_snapshot) echo PACKAGES ;;
        tpm_enroll|howdy_setup|auth_*|recover|recovery_*|keyring_*) echo SECURITY ;;
        payloads|external_dependencies|payload_verification) echo OPENBOX ;;
        services_ready|service_*) echo FEATURES ;;
        guest_session|foundation_accounts) echo ACCOUNTS ;;
        vault_*) echo VAULT ;;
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
    if software_vm; then
        case "$phase" in
            input_adapter|gesture_adapter|asset_camera|auth_ir|auth_preflight|auth_files|auth_models|auth_enroll|auth_pam|howdy_setup)
                record_phase "$phase" SKIP unavailable:software-vm-physical-device
                return 0 ;;
        esac
    fi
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
    has_step payloads || fail 'Canonical payload phase is not recorded for this source'
    if [[ -f $STATE/pending ]]; then
        python3 "$REPO/scripts/installer/payloads.py" verify
    elif ! python3 "$REPO/scripts/installer/payloads.py" verify-pending >/dev/null 2>&1 && \
         ! python3 "$REPO/scripts/installer/payloads.py" verify >/dev/null 2>&1; then
        fail 'No committed payload receipt matches either side of the first-session handoff'
    fi
    stage_first_session
    done_step provisioned
    rm -f "$STATE/pending"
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
            local start_result
            if startx /usr/bin/bash "$REPO/scripts/installer/first-session.sh"; then
                :
            else
                start_result=$?
                bash "$REPO/install" verify || :
                return "$start_result"
            fi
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
        guest_session database provider_network node_provider codex_provider codex_auth claude_provider claude_auth editor_providers vault_ready vault_source vault_packages \
        vault_provider vault_restore vault_server vault_tailnet vault_backup vault_client vault_setup \
        recovery_ready recovery_vault_ready recovery_ssh_file recovery_ssh_agent recovery_ssh_auth recovery_user_rclone recovery_root_rclone recover \
        keyring_ready keyring_files keyring_reseal keyring_activate keyring_complete \
        asset_wallpaper asset_fokus asset_audio asset_ocr asset_camera asset_caption \
        auth_ir auth_preflight auth_files auth_models auth_enroll auth_pam howdy_setup \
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
    python3 "$REPO/scripts/installer/vault.py" verify >/dev/null || return 1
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
        expected=$(sudo python3 "$REPO/scripts/installer/bootstrap.py" expected-password-status /var/lib/arch-blueprint-install/credentials "$account") || return 1
        [[ $(sudo passwd -S "$account" | awk '{print $2}') == "$expected" ]] || return 1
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
    bash -c 'set +u; source "$HOME/.nvm/nvm.sh"; nvm use default >/dev/null && [[ $(node --version) == v24.20.0 ]]' || return 1
    command -v codex >/dev/null && codex --version >/dev/null && codex login status >/dev/null 2>&1 || return 1
    command -v claude >/dev/null && claude --version >/dev/null && claude auth status --json >/dev/null 2>&1 || return 1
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
        if software_vm; then
            case "$name" in
                PAM_HOWDY_SEMANTICS|NATIVE_AUTH_FILES|HOST_RECONCILE)
                    record "$category" "$name" SKIP; return 0 ;;
            esac
        fi
        if "$@" >/dev/null 2>&1; then record "$category" "$name" PASS
        else record "$category" "$name" FAIL; fi
    }
    pending_check() {
        local category=$1 name=$2; shift 2
        if software_vm; then
            case "$name" in
                ACCEPTED_HARDWARE_BEHAVIOR|AUTH_AND_RECOVERY_BEHAVIOR)
                    record "$category" "$name" SKIP; return 0 ;;
            esac
        fi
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
    check SECURITY NATIVE_AUTH_FILES sudo python3 "$REPO/scripts/installer/auth.py" verify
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
    if software_vm; then
        fail 'Software VM cannot certify physical workstation behavior; use its scoped report'
    fi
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
    resume|verify|foundation|packages|files|files-rollback|services|services-rollback|vault|recovery|keyring|auth|auth-rollback|wallpaper|fokus|audio|ocr|camera|caption)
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
        if [[ $1 == wallpaper || $1 == fokus || $1 == audio || $1 == ocr || $1 == camera || $1 == caption ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            asset_resume "$1"
        elif [[ $1 == auth || $1 == auth-rollback ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            if [[ $1 == auth-rollback ]]; then
                sudo python3 "$REPO/scripts/installer/auth.py" rollback
                rm -f -- "$STATE/howdy.done"
                invalidate_report
            else auth_resume; fi
        elif [[ $1 == keyring ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            keyring_resume
        elif [[ $1 == recovery ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            recovery_resume
        elif [[ $1 == vault ]]; then
            source_clean || fail 'Installer checkout has uncommitted changes'
            vault_resume
        elif [[ $1 == services-rollback ]]; then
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
