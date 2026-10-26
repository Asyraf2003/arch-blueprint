#!/usr/bin/env bash
# Loaded by the existing postboot dispatcher. No package or feature mutation here.
foundation_boot() {
    python3 "$REPO/scripts/installer/runtime.py" boot-path
    python3 "$REPO/scripts/installer/runtime.py" uki
    python3 "$REPO/scripts/installer/runtime.py" signatures
    secure_boot_active
}
foundation_accounts() {
    accounts_ok
    guest_account_ok
}
foundation_private() {
    python3 "$REPO/scripts/installer/bootstrap.py" check "${ARCH_BLUEPRINT_CREDENTIALS_DIR:-$HOME/projects/arch-credentials}"
}
foundation_resume() {
    # shellcheck disable=SC2034 # Dynamically scoped into postboot's run_phase.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0 phase findings check
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    for phase in foundation_boot foundation_accounts foundation_private tpm_enroll; do run_phase "$phase"; done
    findings=$(mktemp "$STATE/findings.XXXXXXXX")
    if [[ ${PHASE_RESULTS[foundation_boot]} == PASS ]]; then
        for check in TARGET_IDENTITY ROOT_LUKS DIRECT_UKI_BOOT UKI_KERNEL_MATCH; do
            printf 'BOOT\t%s\tPASS\n' "$check" >> "$findings"
        done
        for check in SECURE_BOOT_ENABLED SIGNED_BOOT_ARTIFACTS; do
            printf 'SECURITY\t%s\tPASS\n' "$check" >> "$findings"
        done
    fi
    if [[ ${PHASE_RESULTS[foundation_accounts]} == PASS ]]; then
        printf 'ACCOUNTS\tACCOUNT_POLICY\tPASS\nACCOUNTS\tGUEST_ACCOUNT_POLICY\tPASS\n' >> "$findings"
    fi
    if [[ ${PHASE_RESULTS[tpm_enroll]} == PASS ]]; then
        printf 'SECURITY\tTPM_ENROLLMENT\tPASS\n' >> "$findings"
    fi
    if tpm_reboot_observed && tpm_token_ok; then
        printf 'SECURITY\tTPM_REBOOTED\tPASS\n' >> "$findings"
    else
        printf 'SECURITY\tTPM_REBOOTED\tUNVERIFIED\n' >> "$findings"
    fi
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" "$findings" "$STATE" || :
    rm -f "$findings"
    # shellcheck disable=SC2034 # Read by postboot's shared abort handler.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    if ((FIRST_PHASE_FAILURE)); then
        printf 'FOUNDATION=PARTIAL; independent checks finished; resume preserves this target.\n'
        return "$FIRST_PHASE_FAILURE"
    fi
    if ! tpm_reboot_observed; then
        printf 'FOUNDATION=BOOTED; reboot once, then log in again to check TPM unlock.\n'
        printf 'Follow the remaining reboot/verification steps in the private README.\n'
    else
        printf 'FOUNDATION=BOOT_CHECKS_PASS; WORKSTATION=NOT_PROVEN\n'
    fi
}
