#!/usr/bin/env bash
# One explicit reconstruction transaction; never run storage code on a live host.
set -Eeuo pipefail
set +x
umask 077
INSTALLER_REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
# shellcheck source=installer/common.sh
source "$INSTALLER_REPO/installer/common.sh"

usage() {
    cat <<'EOF'
Usage: bash install.sh [--dry-run | --resume | --status | --verify |
                        --verify-session | --retry-optional | --recover-private |
                        --secure-boot | --enroll-tpm]
No arguments: fresh destructive installation, only from an Arch ISO and a TTY.
--resume: ISO recovery of an already tagged installation; NEVER formats anything.
--dry-run: read-only plan; requires neither root nor hardware nor internet.
--status: show local checkpoint and reports without changing the target.
Other actions run only on the installed, marked target. --retry-optional retries
failed independent phases; --recover-private prompts for external recovery files.
Firmware enrollment requires its own explicit confirmation on the fresh target.
EOF
}

main() {
    [[ $# -le 1 ]] || { usage >&2; return 64; }
    case ${1:-install} in
        --dry-run) plan ;;
        -h|--help) usage ;;
        --verify-session) bash "$INSTALLER_REPO/installer/session-verify.sh" ;;
        --status) show_status ;;
        install|--resume)
            # shellcheck source=installer/iso.sh
            source "$INSTALLER_REPO/installer/iso.sh"
            iso_main "${1:-install}"
            ;;
        --resume-target|--retry-optional|--recover-private|--secure-boot|--enroll-tpm|--verify|--configure-target)
            # shellcheck source=installer/target.sh
            source "$INSTALLER_REPO/installer/target.sh"
            target_main "$1"
            ;;
        *) usage >&2; return 64 ;;
    esac
}
main "$@"
