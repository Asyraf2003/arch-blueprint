#!/usr/bin/env bash
# Finite feature owners. They keep their native receipts and rollback boundaries.
asset_ready() { has_step packages && has_step payloads || fail 'Finish packages/files at the recorded source first'; }
asset_wallpaper() {
    local owner=$REPO/desired/host/zenbook/wallpaper/reconcile.sh
    if ! bash "$owner" verify >/dev/null 2>&1; then bash "$owner" apply; fi
    bash "$owner" verify
    done_step asset-wallpaper
}
asset_fokus() {
    local owner=$REPO/desired/host/zenbook/fokus/reconcile.py
    if ! python3 "$owner" verify >/dev/null 2>&1; then python3 "$owner" apply; fi
    python3 "$owner" verify
    done_step asset-fokus
}
asset_audio() {
    local owner=$REPO/desired/host/zenbook/audio/reconcile.py
    if ! python3 "$owner" verify >/dev/null 2>&1; then python3 "$owner" apply; fi
    python3 "$owner" verify
    done_step asset-audio
}
asset_ocr() {
    local owner=$REPO/desired/host/zenbook/ocr/reconcile.py
    if ! python3 "$owner" verify >/dev/null 2>&1; then python3 "$owner" apply; fi
    python3 "$owner" verify
    done_step asset-ocr
}
asset_camera() {
    local owner=$REPO/desired/host/zenbook/camera/reconcile.py
    if ! python3 "$owner" verify >/dev/null 2>&1; then python3 "$owner" apply; fi
    python3 "$owner" verify
    done_step asset-camera
}
asset_caption() {
    local owner=$REPO/desired/host/zenbook/captions/reconcile.py
    if ! python3 "$owner" verify >/dev/null 2>&1; then python3 "$owner" apply; fi
    python3 "$owner" verify
    done_step asset-caption
}
asset_resume() {
    local owner=$1
    # shellcheck disable=SC2034 # The shared strict dispatcher reads this map.
    local -A PHASE_RESULTS=()
    local FIRST_PHASE_FAILURE=0
    atomic_value "$STATE/provisioning.tsv" ''
    invalidate_report
    trap 'provisioning_failed "$?"' ERR
    trap 'provisioning_failed 130' INT
    trap 'provisioning_failed 143' TERM
    run_phase asset_ready
    run_phase "asset_$owner"
    record_phase workstation BLOCKED requires:remaining-assembly
    python3 "$REPO/scripts/installer/report.py" /dev/null "$STATE" || :
    # shellcheck disable=SC2034 # The shared abort handler reads this value.
    CURRENT_PHASE=''
    trap - ERR INT TERM
    ((FIRST_PHASE_FAILURE == 0)) || return "$FIRST_PHASE_FAILURE"
    printf 'ASSET=%s PASS; WORKSTATION=NOT_PROVEN\n' "$owner"
}
