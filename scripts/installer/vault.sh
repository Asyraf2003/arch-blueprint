#!/usr/bin/env bash
# Bounded native Vault phases, using the existing strict dispatcher/report.
vault_ready() {
    if [[ ${ARCH_BLUEPRINT_VAULT:-0} == 1 ]]; then
        has_step packages && has_step services || fail 'Finish packages/services at the recorded source before Vault recovery'
    fi
}
vault_source() { python3 "$REPO/scripts/installer/vault.py" source; }
vault_stage() {
    VAULT_CREDENTIALS_DIR=${ARCH_BLUEPRINT_CREDENTIALS_DIR:-$HOME/projects/arch-credentials} \
        bash "$HOME/projects/vault/scripts/bootstrap.sh" "$1"
}
vault_packages() { vault_stage packages; }
vault_provider() { vault_stage provider; }
vault_restore() { vault_stage restore; }
vault_server() { vault_stage server; }
vault_tailnet() { vault_stage tailnet; }
vault_backup() { vault_stage backup; }
vault_client() { vault_stage client; }
vault_setup() { done_step vault; }
vault_resume() {
    # shellcheck disable=SC2034 # The shared strict dispatcher reads this map.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0 phase
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    for phase in vault_ready vault_source vault_packages vault_provider vault_restore \
        vault_server vault_tailnet vault_backup vault_client vault_setup; do
        run_phase "$phase"
    done
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    # shellcheck disable=SC2034 # The shared abort handler reads this value.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    ((FIRST_PHASE_FAILURE == 0)) || return "$FIRST_PHASE_FAILURE"
    printf 'VAULT=PASS; WORKSTATION=NOT_PROVEN\n'
}
