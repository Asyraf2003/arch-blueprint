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
CAMERA_RECONCILE="$SCRIPT_DIR/camera/reconcile.py"
OCR_RECONCILE="$SCRIPT_DIR/ocr/reconcile.py"
CAPTIONS_RECONCILE="$SCRIPT_DIR/captions/reconcile.py"
TASKFIRST_RECONCILE="$SCRIPT_DIR/taskfirst/reconcile.py"
BOOT_RECONCILE="$SCRIPT_DIR/boot/reconcile.py"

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
    if sudo test -f /var/lib/arch-blueprint/boot/current.json; then
        sudo python3 "$BOOT_RECONCILE" reconstruct
    fi
    sudo install -Dm0755 "$SCRIPT_DIR/openbox/autostart-shared" /usr/local/libexec/arch-blueprint-openbox-shared
    require_component "$INPUT_RECONCILE"
    require_component "$SSH_RECONCILE"
    require_component "$GESTURE_RECONCILE"
    require_component "$WIFI_SMART_RECONCILE"
    require_component "$FOKUS_RECONCILE"
    require_component "$AUDIO_RECONCILE"
    require_component "$OLED_RECONCILE"
    require_component "$CAMERA_RECONCILE"
    require_component "$OCR_RECONCILE"
    require_component "$CAPTIONS_RECONCILE"
    require_component "$TASKFIRST_RECONCILE"

    echo '=== NPU USER MEMORY LIMITS ==='
    sudo install -Dm0644 "$SCRIPT_DIR/etc/security/limits.d/90-arch-blueprint-npu.conf" /etc/security/limits.d/90-arch-blueprint-npu.conf
    sudo install -Dm0644 "$SCRIPT_DIR/systemd/system/user@1000.service.d/90-npu-memory.conf" /etc/systemd/system/user@1000.service.d/90-npu-memory.conf
    sudo systemctl daemon-reload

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
    echo '=== CAMERA / LOCAL OCR / CAPTIONS ==='
    python3 "$CAMERA_RECONCILE" apply
    python3 "$OCR_RECONCILE" apply
    python3 "$CAPTIONS_RECONCILE" apply

    echo '=== TASKFIRST ==='
    python3 "$TASKFIRST_RECONCILE" reconstruct
    guest_if_enabled apply

    echo
    echo 'ZENBOOK_HOST_RECONCILE=PASS'
}

verify() {
    if sudo test -f /var/lib/arch-blueprint/boot/current.json; then
        sudo python3 "$BOOT_RECONCILE" verify
    fi
    cmp -s "$SCRIPT_DIR/openbox/autostart-shared" /usr/local/libexec/arch-blueprint-openbox-shared || fail 'shared desktop startup differs'
    require_component "$INPUT_RECONCILE"
    require_component "$SSH_RECONCILE"
    require_component "$GESTURE_RECONCILE"
    require_component "$WIFI_SMART_RECONCILE"
    require_component "$FOKUS_RECONCILE"
    require_component "$AUDIO_RECONCILE"
    require_component "$OLED_RECONCILE"
    require_component "$CAMERA_RECONCILE"
    require_component "$OCR_RECONCILE"
    require_component "$CAPTIONS_RECONCILE"
    require_component "$TASKFIRST_RECONCILE"

    cmp -s "$SCRIPT_DIR/etc/security/limits.d/90-arch-blueprint-npu.conf" /etc/security/limits.d/90-arch-blueprint-npu.conf || fail 'NPU PAM limit differs'
    cmp -s "$SCRIPT_DIR/systemd/system/user@1000.service.d/90-npu-memory.conf" /etc/systemd/system/user@1000.service.d/90-npu-memory.conf || fail 'NPU user manager limit differs'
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
    echo '=== CAMERA / LOCAL OCR / CAPTIONS VERIFY ==='
    python3 "$CAMERA_RECONCILE" verify
    python3 "$OCR_RECONCILE" verify
    python3 "$CAPTIONS_RECONCILE" verify

    echo '=== TASKFIRST VERIFY ==='
    python3 "$TASKFIRST_RECONCILE" verify-auto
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
