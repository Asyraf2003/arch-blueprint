#!/usr/bin/env bash
# Shared foundation package ownership; loading this file has no side effects.
FOUNDATION_PACKAGES=(zram-generator tpm2-tss systemd-ukify openssh acpid unzip)

package_native() {
    require_network
    sudo python3 "$REPO/scripts/installer/package_lock.py" /
    local manifest
    local -a native
    manifest=$(python3 "$REPO/scripts/installer/packages.py" list native)
    mapfile -t native <<< "$manifest"
    sudo pacman -Syu --needed --noconfirm -- "${native[@]}" "${FOUNDATION_PACKAGES[@]}"
    pacman -Q -- "${native[@]}" "${FOUNDATION_PACKAGES[@]}" >/dev/null
}
package_yay() {
    if ! pacman -Qq yay >/dev/null 2>&1; then
        local build=$STATE/packages/yay/source
        mkdir -p "${build%/*}"
        if [[ ! -e $build ]]; then git clone https://aur.archlinux.org/yay.git "$build"; fi
        [[ $(git -C "$build" remote get-url origin) == https://aur.archlinux.org/yay.git ]] || fail 'Unexpected yay source; preserved'
        [[ -z $(git -C "$build" status --porcelain --untracked-files=no) ]] || fail 'Modified yay recipe; preserved'
        (cd "$build" && makepkg --syncdeps --install --needed --noconfirm)
    fi
    [[ $(pacman -Qqo -- "$(command -v yay)") == yay ]] || fail 'yay executable is not owned by the selected native package'
    python3 "$REPO/scripts/installer/packages.py" record-aur yay "$STATE"
}
package_aur() {
    local name=$1
    if python3 "$REPO/scripts/installer/packages.py" aur-ready "$name" "$STATE"; then
        python3 "$REPO/scripts/installer/packages.py" record-aur "$name" "$STATE"
        printf 'PACKAGE_REUSED=%s\n' "$name"
        return
    fi
    if [[ $name == python-dlib ]]; then
        python3 "$REPO/scripts/installer/packages.py" cpu-dlib "$STATE"
    else
        yay -S --rebuild --noconfirm -- "$name"
    fi
    python3 "$REPO/scripts/installer/packages.py" record-aur "$name" "$STATE"
}
package_local() { python3 "$REPO/scripts/installer/packages.py" local "$1" "$STATE"; }
package_kernel() {
    sudo python3 "$REPO/scripts/installer/packages.py" kernels
    sudo python3 "$REPO/scripts/installer/runtime.py" signatures
}
packages() {
    # Reuse the existing strict phase dispatcher for each independent package job.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0 manifest name job
    python3 "$REPO/scripts/installer/packages.py" plan >/dev/null
    run_phase package_native
    run_phase package_yay
    manifest=$(python3 "$REPO/scripts/installer/packages.py" list aur)
    while IFS= read -r name; do
        [[ -n $name ]] || continue
        job=${name//[^a-zA-Z0-9_]/_}
        run_phase "package_aur_$job" package_aur "$name"
    done <<< "$manifest"
    manifest=$(python3 "$REPO/scripts/installer/packages.py" list local)
    while IFS= read -r name; do
        [[ -n $name ]] || continue
        job=${name//[^a-zA-Z0-9_]/_}
        run_phase "package_local_$job" package_local "$name"
    done <<< "$manifest"
    run_phase package_kernel
    ((FIRST_PHASE_FAILURE == 0)) || return "$FIRST_PHASE_FAILURE"
    done_step packages
}
packages_resume() {
    # shellcheck disable=SC2034 # Read through postboot's strict phase dispatcher.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    run_phase packages
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    # shellcheck disable=SC2034 # Shared postboot abort handler reads this state.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    if ((FIRST_PHASE_FAILURE)); then
        printf 'PACKAGES=PARTIAL; independent jobs finished; follow the private guide to resume.\n'
        return "$FIRST_PHASE_FAILURE"
    fi
    printf 'PACKAGES=PASS; WORKSTATION=NOT_PROVEN\n'
}
