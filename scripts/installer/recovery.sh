#!/usr/bin/env bash
# Three finite private consumers; no wholesale host configuration replay.
recovery_ready() {
    if [[ ${ARCH_BLUEPRINT_RECOVERY:-0} == 1 ]]; then
        has_step payloads || fail 'Finish files at the recorded source before private recovery'
    fi
}
recovery_dependency() { python3 "$REPO/scripts/installer/recovery.py" dependency "$1"; }
recovery_vault_ready() {
    if [[ ${ARCH_BLUEPRINT_RECOVERY:-0} == 1 && -n $(recovery_dependency any) ]]; then
        has_step vault || fail 'Finish Vault HTTPS/login before consuming its Secure Notes'
    fi
}
recovery_ssh_file() { python3 "$REPO/scripts/installer/recovery.py" restore ssh_key; }
recovery_ssh_agent() {
    bash "$REPO/desired/host/zenbook/ssh-agent/reconcile.sh" setup
    ssh_identity_ok || fail 'Restored SSH fingerprint differs'
}
recovery_ssh_auth() { python3 "$REPO/scripts/installer/recovery.py" probe ssh; }
recovery_user_rclone() {
    python3 "$REPO/scripts/installer/recovery.py" restore user_rclone
    python3 "$REPO/scripts/installer/recovery.py" probe user_rclone
}
recovery_root_rclone() {
    python3 "$REPO/scripts/installer/recovery.py" restore root_rclone
    python3 "$REPO/scripts/installer/recovery.py" probe root_rclone
}
recover() {
    private_artifact_permissions || fail 'Private artifact mode/owner differs'
    done_step recovery
}
recovery_resume() {
    # shellcheck disable=SC2034 # The existing strict dispatcher reads this map.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0 phase
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    for phase in recovery_ready recovery_vault_ready recovery_ssh_file recovery_ssh_agent recovery_ssh_auth recovery_user_rclone recovery_root_rclone recover; do
        run_phase "$phase"
    done
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    # shellcheck disable=SC2034 # The shared abort handler reads this value.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    ((FIRST_PHASE_FAILURE == 0)) || return "$FIRST_PHASE_FAILURE"
    printf 'PRIVATE_RECOVERY=PASS; WORKSTATION=NOT_PROVEN\n'
}
