#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd -P)
CANONICAL="$REPO_ROOT/desired/host/zenbook/bin/secure-launch"
TARGET="$HOME/.local/bin/secure-launch"
STATE_ROOT="${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/secure-launch"
RECEIPT="$STATE_ROOT/latest-successful.sha256"
DESIRED_MODE=711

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
    command -v bash >/dev/null 2>&1 || {
        printf 'ERROR: bash is not available in PATH\n' >&2
        exit 3
    }
    bash -n -- "$CANONICAL"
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
    printf 'apply_precondition_sha256=%s\n' "$live"
    printf 'apply_precondition_mode=%s\n' "$mode"
    printf 'desired_target_mode=%s\n' "$DESIRED_MODE"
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

validate_rollback_artifact() {
    local dir=$1 expected=$2 expected_mode=$3 mode
    case "$dir" in
        "$STATE_ROOT"/rollback.pending.*) ;;
        *) return 1 ;;
    esac
    [[ -d "$dir" && ! -L "$dir" ]] || return 1
    [[ -f "$dir/content" && ! -L "$dir/content" ]] || return 1
    [[ -f "$dir/mode" && ! -L "$dir/mode" ]] || return 1
    mode=$(<"$dir/mode")
    [[ $mode =~ ^[0-7]{3,4}$ ]] || return 1
    [[ $mode == "$expected_mode" ]] || return 1
    [[ $(sha "$dir/content") == "${expected#sha256:}" ]]
}

prepare_rollback() {
    local expected=$1 expected_mode=$2 live mode rollback_dir

    require_regular "$TARGET" live-target
    live=$(identity "$TARGET")
    mode=$(stat -c '%a' -- "$TARGET")
    [[ $live == "$expected" && $mode == "$expected_mode" ]] || {
        printf 'ERROR: stale reviewed state before rollback capture: expected=%s mode=%s actual=%s mode=%s\n' \
            "$expected" "$expected_mode" "$live" "$mode" >&2
        exit 30
    }

    # shellcheck disable=SC2174 # Only this owner's state directory requires 0700.
    mkdir -p -m 0700 -- "$STATE_ROOT"
    rollback_dir=$(mktemp -d -- "$STATE_ROOT/rollback.pending.XXXXXX")
    chmod 0700 -- "$rollback_dir"

    if ! capture_rollback "$expected" "$rollback_dir" \
        || ! validate_rollback_artifact "$rollback_dir" "$expected" "$expected_mode"; then
        rm -rf -- "$rollback_dir"
        printf 'ERROR: rollback capture unusable; target not mutated\n' >&2
        exit 32
    fi

    live=$(identity "$TARGET")
    mode=$(stat -c '%a' -- "$TARGET")
    if [[ $live != "$expected" || $mode != "$expected_mode" ]]; then
        rm -rf -- "$rollback_dir"
        printf 'ERROR: live changed during rollback capture; target not mutated\n' >&2
        exit 33
    fi

    printf 'rollback_artifact=%s\n' "$rollback_dir"
    printf 'rollback_content=%s\n' "$expected"
    printf 'rollback_mode=%s\n' "$expected_mode"
    printf 'live_after_capture=%s\n' "$live"
    printf 'live_mode_after_capture=%s\n' "$mode"
}

restore_rollback() {
    local dir=$1 candidate_hash=$2 candidate_mode=$3 mode target_dir tmp
    [[ $(identity "$TARGET") == "sha256:$candidate_hash" ]] || return 1
    [[ $(stat -c '%a' -- "$TARGET") == "$candidate_mode" ]] || return 1
    mode=$(<"$dir/mode")
    [[ $mode =~ ^[0-7]{3,4}$ ]] || return 1
    target_dir=$(dirname -- "$TARGET")
    tmp=$(mktemp -- "$target_dir/.secure-launch.rollback.XXXXXX")
    install -m "$mode" -- "$dir/content" "$tmp"
    [[ $(sha "$tmp") == "$(sha "$dir/content")" ]] || { rm -f -- "$tmp"; return 1; }
    mv -fT -- "$tmp" "$TARGET"
    [[ $(sha "$TARGET") == "$(sha "$dir/content")" ]]
    [[ $(stat -c '%a' -- "$TARGET") == "$mode" ]]
}

update_receipt() {
    local hash=$1 tmp
    # shellcheck disable=SC2174 # Only this owner's state directory requires 0700.
    mkdir -p -m 0700 -- "$STATE_ROOT" || return 1
    tmp=$(mktemp -- "$STATE_ROOT/.receipt.XXXXXX") || return 1
    printf '%s\n' "$hash" > "$tmp" || { rm -f -- "$tmp"; return 1; }
    chmod 0600 -- "$tmp" || { rm -f -- "$tmp"; return 1; }
    mv -fT -- "$tmp" "$RECEIPT"
}

apply_candidate() {
    local expected_canonical=$1 expected_live=$2 expected_mode=$3 rollback_dir=$4 canonical live mode candidate_hash target_dir staged

    [[ $DESIRED_MODE =~ ^[0-7]{3,4}$ ]] || {
        printf 'ERROR: invalid desired mode: %s\n' "$DESIRED_MODE" >&2
        exit 38
    }

    validate_candidate
    canonical=$(identity "$CANONICAL")
    [[ $canonical == "$expected_canonical" ]] || {
        printf 'ERROR: canonical candidate changed after review: expected=%s actual=%s\n' \
            "$expected_canonical" "$canonical" >&2
        exit 36
    }

    require_regular "$TARGET" live-target
    live=$(identity "$TARGET")
    mode=$(stat -c '%a' -- "$TARGET")
    [[ $live == "$expected_live" && $mode == "$expected_mode" ]] || {
        printf 'ERROR: stale precondition: expected=%s mode=%s actual=%s mode=%s\n' \
            "$expected_live" "$expected_mode" "$live" "$mode" >&2
        exit 30
    }

    if ! validate_rollback_artifact "$rollback_dir" "$expected_live" "$expected_mode"; then
        printf 'ERROR: supplied rollback artifact is not usable for the reviewed state\n' >&2
        exit 32
    fi

    target_dir=$(dirname -- "$TARGET")
    [[ -w "$target_dir" ]] || { printf 'ERROR: target directory is not writable\n' >&2; exit 31; }
    candidate_hash=${expected_canonical#sha256:}

    staged=$(mktemp -- "$target_dir/.secure-launch.candidate.XXXXXX")
    install -m "$DESIRED_MODE" -- "$CANONICAL" "$staged"
    if [[ $(sha "$staged") != "$candidate_hash" ]]; then
        rm -f -- "$staged"
        printf 'ERROR: staged candidate identity mismatch; target not mutated\n' >&2
        exit 34
    fi

    canonical=$(identity "$CANONICAL")
    live=$(identity "$TARGET")
    mode=$(stat -c '%a' -- "$TARGET")
    if [[ $canonical != "$expected_canonical" ]]; then
        rm -f -- "$staged"
        printf 'ERROR: canonical candidate changed immediately before materialization; target not mutated\n' >&2
        exit 37
    fi
    if [[ $live != "$expected_live" || $mode != "$expected_mode" ]]; then
        rm -f -- "$staged"
        printf 'ERROR: live changed immediately before materialization; target not mutated\n' >&2
        exit 35
    fi

    mv -fT -- "$staged" "$TARGET"

    if [[ $(identity "$TARGET") != "sha256:$candidate_hash" ]] \
        || [[ $(stat -c '%a' -- "$TARGET") != "$DESIRED_MODE" ]] \
        || ! bash -n -- "$TARGET"; then
        printf 'ERROR: post-apply proof failed; attempting rollback\n' >&2
        if restore_rollback "$rollback_dir" "$candidate_hash" "$DESIRED_MODE"; then
            rm -rf -- "$rollback_dir"
            printf 'rollback=PASS\n' >&2
            exit 40
        fi
        printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
        exit 41
    fi

    if ! update_receipt "$candidate_hash"; then
        printf 'ERROR: receipt update failed; attempting rollback\n' >&2
        if restore_rollback "$rollback_dir" "$candidate_hash" "$DESIRED_MODE"; then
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

record_current() {
    validate_candidate
    require_regular "$TARGET" live-target
    [[ $(sha "$CANONICAL") == "$(sha "$TARGET")" && $(stat -c '%a' -- "$TARGET") == "$DESIRED_MODE" ]] || {
        echo 'ERROR: canonical/live differs; receipt preserved' >&2
        exit 48
    }
    # shellcheck disable=SC2174 # Only this owner's state directory requires 0700.
    mkdir -p -m 0700 -- "$STATE_ROOT"
    local temporary
    temporary=$(mktemp -- "$STATE_ROOT/.receipt.XXXXXX")
    printf '%s\n' "$(sha "$TARGET")" > "$temporary"
    chmod 0600 -- "$temporary"
    mv -fT -- "$temporary" "$RECEIPT"
    printf 'proof_only=PASS\nreceipt=UPDATED\n'
}

usage() {
    cat <<'USAGE'
Usage:
  bash pilot/secure-launch.sh observe
  bash pilot/secure-launch.sh validate
  bash pilot/secure-launch.sh preflight
  bash pilot/secure-launch.sh record-current
  bash pilot/secure-launch.sh prepare-rollback --expect-live sha256:<HEX> --expect-mode <MODE>
  bash pilot/secure-launch.sh apply --expect-canonical sha256:<HEX> --expect-live sha256:<HEX> --expect-mode <MODE> --rollback <PATH>

observe, validate, preflight, and prepare-rollback do not mutate the managed live target. prepare-rollback writes only bounded generated recovery state under STATE_ROOT. apply mutates the live target and MUST NOT run without explicit Stage 5 slice operator approval.
USAGE
}

case ${1:-} in
    observe) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; observe ;;
    validate) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; validate_candidate; printf 'candidate_validation=PASS\n' ;;
    preflight) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; preflight ;;
    record-current) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; record_current ;;
    prepare-rollback)
        [[ $# -eq 5 && ${2:-} == --expect-live && $3 =~ ^sha256:[0-9a-f]{64}$ \
            && ${4:-} == --expect-mode && $5 =~ ^[0-7]{3,4}$ ]] || { usage >&2; exit 64; }
        prepare_rollback "$3" "$5"
        ;;
    apply)
        [[ $# -eq 9 && ${2:-} == --expect-canonical && $3 =~ ^sha256:[0-9a-f]{64}$ \
            && ${4:-} == --expect-live && $5 =~ ^sha256:[0-9a-f]{64}$ \
            && ${6:-} == --expect-mode && $7 =~ ^[0-7]{3,4}$ \
            && ${8:-} == --rollback && -n ${9:-} ]] || { usage >&2; exit 64; }
        apply_candidate "$3" "$5" "$7" "$9"
        ;;
    *) usage >&2; exit 64 ;;
esac
