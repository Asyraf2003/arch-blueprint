#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd -P)
CANONICAL="$REPO_ROOT/desired/portable/alacritty/alacritty.toml"
TARGET="$HOME/.config/alacritty/alacritty.toml"
STATE_ROOT="${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/alacritty"
RECEIPT="$STATE_ROOT/latest-successful.sha256"

sha() { sha256sum -- "$1" | awk '{print $1}'; }

identity() {
    local path=$1
    if [[ -L "$path" ]]; then
        printf 'UNSUPPORTED_SYMLINK\n'
    elif [[ -f "$path" ]]; then
        printf 'sha256:%s\n' "$(sha "$path")"
    elif [[ -e "$path" ]]; then
        printf 'UNSUPPORTED_NONREGULAR\n'
    else
        printf 'ABSENT\n'
    fi
}

require_regular() {
    local path=$1 label=$2
    [[ -f "$path" && ! -L "$path" ]] || {
        printf 'ERROR: %s must be a regular non-symlink file: %s\n' "$label" "$path" >&2
        exit 2
    }
}

validate_candidate() {
    require_regular "$CANONICAL" canonical
    command -v alacritty >/dev/null 2>&1 || {
        printf 'ERROR: alacritty is not available in PATH\n' >&2
        exit 3
    }
    alacritty migrate --dry-run --config-file "$CANONICAL" >/dev/null
}

receipt_identity() {
    local value
    [[ -e "$RECEIPT" ]] || { printf 'NO_RECEIPT\n'; return; }
    [[ -f "$RECEIPT" && ! -L "$RECEIPT" ]] || { printf 'INVALID_RECEIPT\n'; return; }
    IFS= read -r value < "$RECEIPT" || true
    [[ $value =~ ^[0-9a-f]{64}$ ]] || { printf 'INVALID_RECEIPT\n'; return; }
    printf 'sha256:%s\n' "$value"
}

pair_relation() {
    local left=$1 right=$2
    if [[ $left == ABSENT ]]; then
        printf 'LEFT_ABSENT\n'
    elif [[ $right == ABSENT ]]; then
        printf 'RIGHT_ABSENT\n'
    elif [[ $left == "$right" ]]; then
        printf 'MATCH\n'
    else
        printf 'DIFFER\n'
    fi
}

observe() {
    local canonical live receipt
    canonical=$(identity "$CANONICAL")
    live=$(identity "$TARGET")
    receipt=$(receipt_identity)

    printf 'canonical_path=%s\ncanonical=%s\n' "$CANONICAL" "$canonical"
    printf 'receipt_path=%s\nreceipt=%s\n' "$RECEIPT" "$receipt"
    printf 'live_path=%s\nlive=%s\n' "$TARGET" "$live"

    case "$receipt" in
        NO_RECEIPT|INVALID_RECEIPT)
            printf 'canonical_vs_receipt=%s\nreceipt_vs_live=%s\n' "$receipt" "$receipt"
            ;;
        *)
            printf 'canonical_vs_receipt=%s\n' "$(pair_relation "$canonical" "$receipt")"
            printf 'receipt_vs_live=%s\n' "$(pair_relation "$receipt" "$live")"
            ;;
    esac
    printf 'canonical_vs_live=%s\n' "$(pair_relation "$canonical" "$live")"
}

preflight() {
    validate_candidate
    require_regular "$TARGET" live-target

    local canonical live mode
    canonical=$(identity "$CANONICAL")
    live=$(identity "$TARGET")
    mode=$(stat -c '%a' -- "$TARGET")

    printf 'candidate_validation=PASS\n'
    printf 'canonical=%s\nlive=%s\n' "$canonical" "$live"
    printf 'apply_precondition=%s\n' "$live"
    printf 'target_mode_preserved=%s\n' "$mode"
    printf 'rollback_root=%s\nreceipt_path=%s\n' "$STATE_ROOT" "$RECEIPT"
    printf '%s\n' '--- expected content delta ---'
    diff -u --label live:"$TARGET" --label canonical:"$CANONICAL" "$TARGET" "$CANONICAL" || true
}

capture_rollback() {
    local expected=$1 dir=$2 mode
    [[ $(identity "$TARGET") == "$expected" ]] || return 1
    mode=$(stat -c '%a' -- "$TARGET")
    install -m 0600 -- "$TARGET" "$dir/content"
    printf '%s\n' "$mode" > "$dir/mode"
    chmod 0600 -- "$dir/mode"
    [[ $(sha "$dir/content") == "${expected#sha256:}" ]]
    [[ $(<"$dir/mode") == "$mode" ]]
}

restore_rollback() {
    local dir=$1 candidate_hash=$2 mode target_dir tmp
    [[ $(identity "$TARGET") == "sha256:$candidate_hash" ]] || return 1
    mode=$(<"$dir/mode")
    [[ $mode =~ ^[0-7]{3,4}$ ]] || return 1
    target_dir=$(dirname -- "$TARGET")
    tmp=$(mktemp -- "$target_dir/.alacritty.toml.rollback.XXXXXX")
    install -m "$mode" -- "$dir/content" "$tmp"
    [[ $(sha "$tmp") == "$(sha "$dir/content")" ]] || { rm -f -- "$tmp"; return 1; }
    mv -fT -- "$tmp" "$TARGET"
    [[ $(sha "$TARGET") == "$(sha "$dir/content")" ]]
    [[ $(stat -c '%a' -- "$TARGET") == "$mode" ]]
}

update_receipt() {
    local hash=$1 tmp
    mkdir -p -m 0700 -- "$STATE_ROOT" || return 1
    tmp=$(mktemp -- "$STATE_ROOT/.receipt.XXXXXX") || return 1
    printf '%s\n' "$hash" > "$tmp" || { rm -f -- "$tmp"; return 1; }
    chmod 0600 -- "$tmp" || { rm -f -- "$tmp"; return 1; }
    mv -fT -- "$tmp" "$RECEIPT"
}

apply_candidate() {
    local expected=$1 live candidate_hash mode target_dir rollback_dir staged

    validate_candidate
    require_regular "$TARGET" live-target
    live=$(identity "$TARGET")
    [[ $live == "$expected" ]] || {
        printf 'ERROR: stale precondition: expected=%s actual=%s\n' "$expected" "$live" >&2
        exit 30
    }

    target_dir=$(dirname -- "$TARGET")
    [[ -w "$target_dir" ]] || { printf 'ERROR: target directory is not writable\n' >&2; exit 31; }
    mode=$(stat -c '%a' -- "$TARGET")
    candidate_hash=$(sha "$CANONICAL")

    mkdir -p -m 0700 -- "$STATE_ROOT"
    rollback_dir=$(mktemp -d -- "$STATE_ROOT/rollback.pending.XXXXXX")
    chmod 0700 -- "$rollback_dir"

    if ! capture_rollback "$expected" "$rollback_dir"; then
        rm -rf -- "$rollback_dir"
        printf 'ERROR: rollback capture unusable; target not mutated\n' >&2
        exit 32
    fi

    live=$(identity "$TARGET")
    if [[ $live != "$expected" ]]; then
        rm -rf -- "$rollback_dir"
        printf 'ERROR: live changed after rollback capture; target not mutated\n' >&2
        exit 33
    fi

    staged=$(mktemp -- "$target_dir/.alacritty.toml.candidate.XXXXXX")
    install -m "$mode" -- "$CANONICAL" "$staged"
    if [[ $(sha "$staged") != "$candidate_hash" ]]; then
        rm -f -- "$staged"; rm -rf -- "$rollback_dir"
        printf 'ERROR: staged candidate identity mismatch; target not mutated\n' >&2
        exit 34
    fi

    live=$(identity "$TARGET")
    if [[ $live != "$expected" ]]; then
        rm -f -- "$staged"; rm -rf -- "$rollback_dir"
        printf 'ERROR: live changed immediately before materialization; target not mutated\n' >&2
        exit 35
    fi

    mv -fT -- "$staged" "$TARGET"

    if [[ $(identity "$TARGET") != "sha256:$candidate_hash" ]] \
        || ! alacritty migrate --dry-run --config-file "$TARGET" >/dev/null; then
        printf 'ERROR: post-apply proof failed; attempting rollback\n' >&2
        if restore_rollback "$rollback_dir" "$candidate_hash"; then
            rm -rf -- "$rollback_dir"
            printf 'rollback=PASS\n' >&2
            exit 40
        fi
        printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
        exit 41
    fi

    if ! update_receipt "$candidate_hash"; then
        printf 'ERROR: receipt update failed; attempting rollback\n' >&2
        if restore_rollback "$rollback_dir" "$candidate_hash"; then
            rm -rf -- "$rollback_dir"
            printf 'rollback=PASS\n' >&2
            exit 42
        fi
        printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
        exit 43
    fi

    rm -rf -- "$rollback_dir"
    printf 'apply=PASS\npost_apply_proof=PASS\nreceipt=UPDATED\n'
}

usage() {
    cat <<'USAGE'
Usage:
  bash pilot/alacritty.sh observe
  bash pilot/alacritty.sh validate
  bash pilot/alacritty.sh preflight
  bash pilot/alacritty.sh apply --expect-live sha256:<HEX>

observe, validate, and preflight do not mutate the managed live target.
apply mutates the live target and MUST NOT run without explicit Stage 4 operator approval.
USAGE
}

case ${1:-} in
    observe) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; observe ;;
    validate) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; validate_candidate; printf 'candidate_validation=PASS\n' ;;
    preflight) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; preflight ;;
    apply)
        [[ $# -eq 3 && ${2:-} == --expect-live && $3 =~ ^sha256:[0-9a-f]{64}$ ]] || { usage >&2; exit 64; }
        apply_candidate "$3"
        ;;
    *) usage >&2; exit 64 ;;
esac
