#!/usr/bin/env bash
# Run as the actual operator inside the new Openbox session. No live mutation.
set -Eeuo pipefail
[[ $(id -u) == 1000 && $HOME == /home/asyraf && -n ${DISPLAY:-} ]] || {
    echo 'Run as asyraf in the actual X11/Openbox session'; exit 1;
}
REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
report_dir="$HOME/.local/state/arch-blueprint"
mkdir -p "$report_dir"
chmod 0700 "$report_dir"
report=$(mktemp "$report_dir/session.XXXXXX")
trap 'rm -f -- "$report"' EXIT
failed=0
check() {
    local component=$1
    shift
    if "$@"; then printf '%s=PASS\n' "$component" | tee -a "$report"; else printf '%s=FAILED\n' "$component" | tee -a "$report"; failed=$((failed+1)); fi
}
check OPENBOX pgrep -u "$USER" -x openbox
check INPUT bash "$REPO/desired/host/zenbook/input/reconcile.sh" verify
check GESTURE bash "$REPO/desired/host/zenbook/gesture/reconcile.sh" verify
check SSH_TPM bash "$REPO/desired/host/zenbook/ssh-agent/reconcile.sh" verify
check OLED_DPMS bash -c 'xset q | rg -q "Off: 180" && xset q | rg -q "DPMS is Enabled"'
check AUDIO_GRAPH wpctl status
check DISPLAY_MODE xrandr --current
check NATIVE_RENDER bash -c 'compgen -G /dev/dri/renderD* >/dev/null'
printf 'GAP=behavior: shortcuts, NumberPad UX, gesture directions, face/password fallback, speaker/mic, suspend, GPU/video/DRM workloads and private remotes require actual operator proof.\n' | tee -a "$report"
printf 'GAP=NPU workload, Dolby Atmos, color calibration and Studio Effects are not implied by device/service PASS.\n' | tee -a "$report"
chmod 0600 "$report"
mv -fT "$report" "$report_dir/session-report.txt"
printf 'Report: %s/session-report.txt\n' "$report_dir"
((failed == 0))
