#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)

INPUT_RECONCILE="$SCRIPT_DIR/input/reconcile.sh"
SSH_RECONCILE="$SCRIPT_DIR/ssh-agent/reconcile.sh"
GESTURE_RECONCILE="$SCRIPT_DIR/gesture/reconcile.sh"

fail() {
    printf 'ERROR: %s\n' "$*" >&2
    exit 1
}

require_component() {
    [[ -f "$1" ]] || fail "missing canonical component: $1"
}

apply() {
    require_component "$INPUT_RECONCILE"
    require_component "$SSH_RECONCILE"
    require_component "$GESTURE_RECONCILE"

    echo '=== ZENBOOK INPUT ==='
    bash "$INPUT_RECONCILE" apply

    echo
    echo '=== ZENBOOK SSH AGENT ==='
    bash "$SSH_RECONCILE" setup

    echo
    echo '=== OPENBOX GESTURES ==='
    bash "$GESTURE_RECONCILE" apply

    echo
    echo 'ZENBOOK_HOST_RECONCILE=PASS'
}

verify() {
    require_component "$INPUT_RECONCILE"
    require_component "$SSH_RECONCILE"
    require_component "$GESTURE_RECONCILE"

    echo '=== ZENBOOK INPUT VERIFY ==='
    bash "$INPUT_RECONCILE" verify

    echo
    echo '=== ZENBOOK SSH AGENT VERIFY ==='
    bash "$SSH_RECONCILE" verify

    echo
    echo '=== OPENBOX GESTURES VERIFY ==='
    bash "$GESTURE_RECONCILE" verify

    echo
    echo 'ZENBOOK_HOST_VERIFY=PASS'
}

# Installer mode preserves the strict interactive apply/verify contract above,
# while independent optional failures do not suppress later components.
independent() {
    local action=$1 path component rc=0
    for component in input ssh-agent gesture; do
        path="$SCRIPT_DIR/$component/reconcile.sh"
        if [[ "$component" == ssh-agent && ! -f "$HOME/.ssh/id_ed25519" ]]; then
            printf 'HOST_%s=GAP private key recovery required\n' "$component"
            ((rc != 0)) || rc=2
            continue
        fi
        local verb=$action
        [[ "$component" != ssh-agent || "$verb" != apply ]] || verb=setup
        if bash "$path" "$verb"; then
            printf 'HOST_%s=PASS\n' "$component"
        else
            printf 'HOST_%s=FAILED see component diagnosis above\n' "$component"
            rc=1
        fi
    done
    return "$rc"
}

usage() {
    cat <<'USAGE'
Usage:
  bash desired/host/zenbook/reconcile.sh apply
  bash desired/host/zenbook/reconcile.sh verify

apply:
  Converge the already-proven UM3406GA host specializations by delegating to their
  existing idempotent reconcilers. This is intentionally a thin composition layer.

apply-independent / verify-independent:
  Installer composition: run every independent component and report each result.
  Missing private recovery is GAP. Any incomplete component returns nonzero.

verify:
  Run the read-only proof path for each included specialization.

New boundaries belong here only after their own ownership, apply, and proof contracts
are independently GREEN. This file is not a generic configuration-management layer.
USAGE
}

case ${1:-} in
    apply-independent) [[ $# -eq 1 ]] || exit 64; independent apply ;;
    verify-independent) [[ $# -eq 1 ]] || exit 64; independent verify ;;
    apply)
        [[ $# -eq 1 ]] || { usage >&2; exit 64; }
        apply
        ;;
    verify)
        [[ $# -eq 1 ]] || { usage >&2; exit 64; }
        verify
        ;;
    *)
        usage >&2
        exit 64
        ;;
esac
