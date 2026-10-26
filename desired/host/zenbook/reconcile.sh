#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)

INPUT_RECONCILE="$SCRIPT_DIR/input/reconcile.sh"
SSH_RECONCILE="$SCRIPT_DIR/ssh-agent/reconcile.sh"
GESTURE_RECONCILE="$SCRIPT_DIR/gesture/reconcile.sh"
GUEST_RECONCILE="$SCRIPT_DIR/guest/manage.py"
WIFI_SMART_RECONCILE="$SCRIPT_DIR/wifi-smart/reconcile.py"
FOKUS_RECONCILE="$SCRIPT_DIR/fokus/reconcile.py"
AUDIO_RECONCILE="$SCRIPT_DIR/audio/reconcile.py"
OLED_RECONCILE="$SCRIPT_DIR/../../../pilot/oled-shift.py"

guest_if_enabled() {
    # First provisioning is explicit, because it needs external password input.
    # Later applies regenerate the baseline directly from canonical shared state.
    if [[ -e /etc/arch-blueprint/guest-features.json ]]; then
        sudo /usr/bin/python3 "$GUEST_RECONCILE" "$1"
    fi
}

fail() {
    printf 'ERROR: %s\n' "$*" >&2
    exit 1
}

require_component() {
    [[ -f "$1" ]] || fail "missing canonical component: $1"
}

apply() {
    sudo install -Dm0755 "$SCRIPT_DIR/openbox/autostart-shared" /usr/local/libexec/arch-blueprint-openbox-shared
    require_component "$INPUT_RECONCILE"
    require_component "$SSH_RECONCILE"
    require_component "$GESTURE_RECONCILE"
    require_component "$WIFI_SMART_RECONCILE"
    require_component "$FOKUS_RECONCILE"
    require_component "$AUDIO_RECONCILE"
    require_component "$OLED_RECONCILE"

    echo '=== ZENBOOK INPUT ==='
    bash "$INPUT_RECONCILE" apply

    echo
    echo '=== ZENBOOK SSH AGENT ==='
    bash "$SSH_RECONCILE" setup

    echo
    echo '=== OPENBOX GESTURES ==='
    bash "$GESTURE_RECONCILE" apply

    echo
    echo '=== TARGET MODE FILES ==='
    python3 "$FOKUS_RECONCILE" apply

    echo
    echo '=== OEM SPEAKER TUNING FILES ==='
    python3 "$AUDIO_RECONCILE" apply

    echo
    echo '=== OLED PANEL PROTECTION ==='
    python3 "$OLED_RECONCILE" reconstruct

    echo
    echo '=== SMART WI-FI V2 ==='
    python3 "$WIFI_SMART_RECONCILE" reconstruct
    guest_if_enabled apply

    echo
    echo 'ZENBOOK_HOST_RECONCILE=PASS'
}

verify() {
    cmp -s "$SCRIPT_DIR/openbox/autostart-shared" /usr/local/libexec/arch-blueprint-openbox-shared || fail 'shared desktop startup differs'
    require_component "$INPUT_RECONCILE"
    require_component "$SSH_RECONCILE"
    require_component "$GESTURE_RECONCILE"
    require_component "$WIFI_SMART_RECONCILE"
    require_component "$FOKUS_RECONCILE"
    require_component "$AUDIO_RECONCILE"
    require_component "$OLED_RECONCILE"

    echo '=== ZENBOOK INPUT VERIFY ==='
    bash "$INPUT_RECONCILE" verify

    echo
    echo '=== ZENBOOK SSH AGENT VERIFY ==='
    bash "$SSH_RECONCILE" verify

    echo
    echo '=== OPENBOX GESTURES VERIFY ==='
    bash "$GESTURE_RECONCILE" verify

    echo
    echo '=== TARGET MODE FILES VERIFY ==='
    python3 "$FOKUS_RECONCILE" verify

    echo
    echo '=== OEM SPEAKER TUNING FILES VERIFY ==='
    python3 "$AUDIO_RECONCILE" verify

    echo
    echo '=== OLED PANEL PROTECTION VERIFY ==='
    python3 "$OLED_RECONCILE" verify

    echo
    echo '=== SMART WI-FI V2 VERIFY ==='
    python3 "$WIFI_SMART_RECONCILE" verify
    guest_if_enabled verify

    echo
    echo 'ZENBOOK_HOST_VERIFY=PASS'
}

usage() {
    cat <<'USAGE'
Usage:
  bash desired/host/zenbook/reconcile.sh apply
  bash desired/host/zenbook/reconcile.sh verify

apply:
  Converge the already-proven UM3406GA host specializations by delegating to their
  existing idempotent reconcilers. This is intentionally a thin composition layer.

verify:
  Run the read-only proof path for each included specialization.

New boundaries belong here only after their own ownership, apply, and proof contracts
are independently GREEN. This file is not a generic configuration-management layer.
USAGE
}

case ${1:-} in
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
