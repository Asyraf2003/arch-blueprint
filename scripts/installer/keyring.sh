#!/usr/bin/env bash
# Import native encrypted data, then use its established recovery/provider owner.
keyring_ready() {
    if [[ ${ARCH_BLUEPRINT_KEYRING:-0} == 1 ]]; then
        has_step packages && has_step payloads || fail 'Finish packages/files at the recorded source before keyring recovery'
    fi
}
keyring_files() { python3 "$REPO/scripts/installer/keyring.py" restore; }
keyring_reseal() {
    if [[ $(python3 "$REPO/scripts/installer/keyring.py" reseal-state) != COMPLETE ]]; then
        python3 "$REPO/desired/host/zenbook/keyring/reconcile.py" recover
        python3 "$REPO/scripts/installer/keyring.py" mark resealed
    fi
}
keyring_activate() {
    python3 "$REPO/scripts/installer/keyring.py" mark ACTIVATING
    if ! python3 "$REPO/desired/host/zenbook/keyring/reconcile.py" verify >/dev/null 2>&1; then
        python3 "$REPO/desired/host/zenbook/keyring/reconcile.py" apply
    fi
    python3 "$REPO/scripts/installer/keyring.py" mark ACTIVATED
}
keyring_complete() { done_step keyring; }
keyring_resume() {
    # shellcheck disable=SC2034 # The shared strict dispatcher reads this map.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0 phase
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    for phase in keyring_ready keyring_files keyring_reseal keyring_activate keyring_complete; do
        run_phase "$phase"
    done
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    # shellcheck disable=SC2034 # The shared abort handler reads this value.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    ((FIRST_PHASE_FAILURE == 0)) || return "$FIRST_PHASE_FAILURE"
    printf 'KEYRING=PASS; WORKSTATION=NOT_PROVEN\n'
}
