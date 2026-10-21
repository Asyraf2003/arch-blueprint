#!/usr/bin/env bash
# Face enrollment is local provider state; never copy old biometric models.
auth_ready() { has_step packages && has_step payloads || fail 'Finish packages/files before native authentication'; }
auth_ir() { python3 "$REPO/desired/host/zenbook/camera/reconcile.py" verify; }
auth_preflight() { sudo python3 "$REPO/scripts/installer/auth.py" plan; }
auth_files() { sudo python3 "$REPO/scripts/installer/auth.py" config; }
auth_models() { sudo python3 "$REPO/scripts/installer/auth.py" models; }
auth_enroll() {
    local code=0
    sudo python3 "$REPO/scripts/installer/auth.py" enrolled || code=$?
    if ((code == 3)); then
        [[ -t 0 ]] || fail 'Local face enrollment requires your target TTY; follow the private README'
        printf 'Look at the IR camera for the new local Howdy model; accept the default label with Enter.\n'
        sudo howdy --user "$TARGET_USERNAME" add
    elif ((code)); then
        return "$code"
    fi
    sudo python3 "$REPO/scripts/installer/auth.py" enrolled
    done_step face
}
auth_pam() { sudo python3 "$REPO/scripts/installer/auth.py" pam; }
howdy_setup() {
    sudo python3 "$REPO/scripts/installer/auth.py" verify
    done_step howdy
}
auth_resume() {
    # shellcheck disable=SC2034 # Shared strict phase dispatcher reads this map.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0 phase
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    for phase in auth_ready auth_ir auth_preflight auth_files auth_models auth_enroll auth_pam howdy_setup; do
        run_phase "$phase"
    done
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    # shellcheck disable=SC2034 # Shared abort handler reads this value.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    ((FIRST_PHASE_FAILURE == 0)) || return "$FIRST_PHASE_FAILURE"
    printf 'NATIVE_AUTH=CONNECTED; FACE_PASSWORD_ACCEPTANCE=NOT_PROVEN\n'
}
