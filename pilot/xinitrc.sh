#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd -P)
CANONICAL="$REPO_ROOT/desired/portable/openbox/xinitrc"
TARGET="$HOME/.xinitrc"
STATE_ROOT="${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/xinitrc"
RECEIPT="$STATE_ROOT/latest-successful.sha256"
DESIRED_MODE=755

sha() { sha256sum -- "$1" | awk '{print $1}'; }

canonical_identity() {
    if [[ -f "$CANONICAL" && ! -L "$CANONICAL" ]]; then
        printf 'sha256:%s\n' "$(sha "$CANONICAL")"
    elif [[ -L "$CANONICAL" ]]; then
        printf 'UNSUPPORTED_CANONICAL_SYMLINK\n'
    elif [[ -e "$CANONICAL" ]]; then
        printf 'UNSUPPORTED_CANONICAL_TYPE\n'
    else
        printf 'ABSENT\n'
    fi
}

target_type() {
    if [[ -L "$TARGET" ]]; then
        printf 'SYMLINK\n'
    elif [[ -f "$TARGET" ]]; then
        printf 'REGULAR_NON_SYMLINK\n'
    elif [[ -e "$TARGET" ]]; then
        printf 'UNSUPPORTED_NONREGULAR\n'
    else
        printf 'ABSENT\n'
    fi
}

live_content_identity() {
    local type resolved
    type=$(target_type)
    case "$type" in
        SYMLINK)
            resolved=$(readlink -f -- "$TARGET") || { printf 'UNRESOLVED_SYMLINK\n'; return; }
            [[ -f "$resolved" && ! -L "$resolved" ]] || { printf 'UNSUPPORTED_RESOLVED_TYPE\n'; return; }
            printf 'sha256:%s\n' "$(sha "$resolved")"
            ;;
        REGULAR_NON_SYMLINK)
            printf 'sha256:%s\n' "$(sha "$TARGET")"
            ;;
        *)
            printf '%s\n' "$type"
            ;;
    esac
}

live_content_mode() {
    local type resolved
    type=$(target_type)
    case "$type" in
        SYMLINK)
            resolved=$(readlink -f -- "$TARGET") || return 1
            [[ -f "$resolved" && ! -L "$resolved" ]] || return 1
            stat -c '%a' -- "$resolved"
            ;;
        REGULAR_NON_SYMLINK)
            stat -c '%a' -- "$TARGET"
            ;;
        *)
            return 1
            ;;
    esac
}

validate_candidate() {
    [[ -f "$CANONICAL" && ! -L "$CANONICAL" ]] || {
        printf 'ERROR: canonical must be a regular non-symlink file: %s\n' "$CANONICAL" >&2
        exit 2
    }
    command -v bash >/dev/null 2>&1 || {
        printf 'ERROR: bash is not available in PATH\n' >&2
        exit 3
    }
    [[ $DESIRED_MODE =~ ^[0-7]{3,4}$ ]] || {
        printf 'ERROR: invalid desired mode: %s\n' "$DESIRED_MODE" >&2
        exit 4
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
    local canonical receipt type live mode link_target
    canonical=$(canonical_identity)
    receipt=$(receipt_identity)
    type=$(target_type)
    live=$(live_content_identity)

    printf 'canonical_path=%s\ncanonical=%s\n' "$CANONICAL" "$canonical"
    printf 'receipt_path=%s\nreceipt=%s\n' "$RECEIPT" "$receipt"
    printf 'live_path=%s\nlive_type=%s\nlive_content=%s\n' "$TARGET" "$type" "$live"

    if [[ $type == SYMLINK ]]; then
        link_target=$(readlink -- "$TARGET")
        printf 'live_link_target=%s\n' "$link_target"
    fi

    if mode=$(live_content_mode 2>/dev/null); then
        printf 'live_content_mode=%s\n' "$mode"
    else
        mode=UNAVAILABLE
        printf 'live_content_mode=%s\n' "$mode"
    fi

    case "$receipt" in
        NO_RECEIPT|INVALID_RECEIPT)
            printf 'canonical_vs_receipt=%s\nreceipt_vs_live=%s\n' "$receipt" "$receipt"
            ;;
        *)
            printf 'canonical_vs_receipt=%s\n' "$(pair_relation "$canonical" "$receipt")"
            printf 'receipt_vs_live=%s\n' "$(pair_relation "$receipt" "$live")"
            ;;
    esac

    printf 'canonical_vs_live_content=%s\n' "$(pair_relation "$canonical" "$live")"

    if [[ $type == REGULAR_NON_SYMLINK && $live == "$canonical" && $mode == "$DESIRED_MODE" ]]; then
        printf 'materialization_state=DESIRED\n'
    elif [[ $type == SYMLINK && $live == "$canonical" ]]; then
        printf 'materialization_state=SYMLINK_TRANSITION_REQUIRED\n'
    else
        printf 'materialization_state=DIFFER\n'
    fi
}

require_reviewed_symlink() {
    local expected_link=$1 expected_resolved=$2 expected_mode=$3 actual_link resolved actual_resolved actual_mode

    [[ -L "$TARGET" ]] || {
        printf 'ERROR: live target is no longer the reviewed symlink\n' >&2
        return 1
    }

    actual_link=$(readlink -- "$TARGET")
    [[ $actual_link == "$expected_link" ]] || {
        printf 'ERROR: symlink target changed: expected=%s actual=%s\n' "$expected_link" "$actual_link" >&2
        return 1
    }

    resolved=$(readlink -f -- "$TARGET") || {
        printf 'ERROR: reviewed symlink no longer resolves\n' >&2
        return 1
    }
    [[ -f "$resolved" && ! -L "$resolved" ]] || {
        printf 'ERROR: reviewed symlink no longer resolves to a regular non-symlink file\n' >&2
        return 1
    }

    actual_resolved="sha256:$(sha "$resolved")"
    actual_mode=$(stat -c '%a' -- "$resolved")

    [[ $actual_resolved == "$expected_resolved" && $actual_mode == "$expected_mode" ]] || {
        printf 'ERROR: resolved symlink state changed: expected=%s mode=%s actual=%s mode=%s\n' \
            "$expected_resolved" "$expected_mode" "$actual_resolved" "$actual_mode" >&2
        return 1
    }
}

preflight() {
    local canonical link_target resolved live mode
    validate_candidate

    [[ -L "$TARGET" ]] || {
        printf 'ERROR: xinitrc transition preflight expects the current live target to be a symlink\n' >&2
        exit 20
    }

    link_target=$(readlink -- "$TARGET")
    resolved=$(readlink -f -- "$TARGET") || {
        printf 'ERROR: live symlink does not resolve\n' >&2
        exit 21
    }
    [[ -f "$resolved" && ! -L "$resolved" ]] || {
        printf 'ERROR: live symlink does not resolve to a regular non-symlink file\n' >&2
        exit 22
    }

    canonical=$(canonical_identity)
    live="sha256:$(sha "$resolved")"
    mode=$(stat -c '%a' -- "$resolved")

    printf 'candidate_validation=PASS\n'
    printf 'canonical=%s\n' "$canonical"
    printf 'live_type=SYMLINK\n'
    printf 'apply_precondition_link_target=%s\n' "$link_target"
    printf 'apply_precondition_resolved_sha256=%s\n' "$live"
    printf 'apply_precondition_resolved_mode=%s\n' "$mode"
    printf 'desired_target_type=REGULAR_NON_SYMLINK\n'
    printf 'desired_target_mode=%s\n' "$DESIRED_MODE"
    printf 'canonical_vs_live_content=%s\n' "$(pair_relation "$canonical" "$live")"
    printf 'rollback_root=%s\nreceipt_path=%s\n' "$STATE_ROOT" "$RECEIPT"
    printf '%s\n' '--- expected content delta ---'
    diff -u --label live-resolved:"$resolved" --label canonical:"$CANONICAL" "$resolved" "$CANONICAL" || true
}

validate_rollback_artifact() {
    local dir=$1 expected_link=$2 expected_resolved=$3 expected_mode=$4 type link resolved mode

    case "$dir" in
        "$STATE_ROOT"/rollback.pending.*) ;;
        *) return 1 ;;
    esac

    [[ -d "$dir" && ! -L "$dir" ]] || return 1
    for name in type link-target resolved-sha256 resolved-mode; do
        [[ -f "$dir/$name" && ! -L "$dir/$name" ]] || return 1
    done

    IFS= read -r type < "$dir/type" || return 1
    IFS= read -r link < "$dir/link-target" || return 1
    IFS= read -r resolved < "$dir/resolved-sha256" || return 1
    IFS= read -r mode < "$dir/resolved-mode" || return 1

    [[ $type == SYMLINK ]] || return 1
    [[ $link == "$expected_link" ]] || return 1
    [[ $resolved == "$expected_resolved" ]] || return 1
    [[ $mode == "$expected_mode" ]] || return 1
    [[ $mode =~ ^[0-7]{3,4}$ ]] || return 1
}

prepare_rollback() {
    local expected_link=$1 expected_resolved=$2 expected_mode=$3 rollback_dir

    require_reviewed_symlink "$expected_link" "$expected_resolved" "$expected_mode" || exit 30

    mkdir -p -m 0700 -- "$STATE_ROOT"
    rollback_dir=$(mktemp -d -- "$STATE_ROOT/rollback.pending.XXXXXX")
    chmod 0700 -- "$rollback_dir"

    printf '%s\n' 'SYMLINK' > "$rollback_dir/type"
    printf '%s\n' "$expected_link" > "$rollback_dir/link-target"
    printf '%s\n' "$expected_resolved" > "$rollback_dir/resolved-sha256"
    printf '%s\n' "$expected_mode" > "$rollback_dir/resolved-mode"
    chmod 0600 -- "$rollback_dir/type" "$rollback_dir/link-target" \
        "$rollback_dir/resolved-sha256" "$rollback_dir/resolved-mode"

    if ! validate_rollback_artifact "$rollback_dir" "$expected_link" "$expected_resolved" "$expected_mode"; then
        rm -rf -- "$rollback_dir"
        printf 'ERROR: rollback capture unusable; target not mutated\n' >&2
        exit 32
    fi

    if ! require_reviewed_symlink "$expected_link" "$expected_resolved" "$expected_mode"; then
        rm -rf -- "$rollback_dir"
        printf 'ERROR: live changed during rollback capture; target not mutated\n' >&2
        exit 33
    fi

    printf 'rollback_artifact=%s\n' "$rollback_dir"
    printf 'rollback_type=SYMLINK\n'
    printf 'rollback_link_target=%s\n' "$expected_link"
    printf 'rollback_resolved=%s\n' "$expected_resolved"
    printf 'rollback_resolved_mode=%s\n' "$expected_mode"
    printf 'live_type_after_capture=SYMLINK\n'
    printf 'live_link_target_after_capture=%s\n' "$(readlink -- "$TARGET")"
    printf 'live_resolved_after_capture=%s\n' "$(live_content_identity)"
    printf 'live_resolved_mode_after_capture=%s\n' "$(live_content_mode)"
}

restore_symlink_rollback() {
    local dir=$1 candidate_hash=$2 candidate_mode=$3 type link expected_resolved expected_mode tmpdir resolved

    [[ $(target_type) == REGULAR_NON_SYMLINK ]] || return 1
    [[ $(live_content_identity) == "sha256:$candidate_hash" ]] || return 1
    [[ $(stat -c '%a' -- "$TARGET") == "$candidate_mode" ]] || return 1

    IFS= read -r type < "$dir/type" || return 1
    IFS= read -r link < "$dir/link-target" || return 1
    IFS= read -r expected_resolved < "$dir/resolved-sha256" || return 1
    IFS= read -r expected_mode < "$dir/resolved-mode" || return 1

    [[ $type == SYMLINK ]] || return 1
    [[ $link == /* ]] || return 1
    [[ -f "$link" && ! -L "$link" ]] || return 1
    [[ "sha256:$(sha "$link")" == "$expected_resolved" ]] || return 1
    [[ $(stat -c '%a' -- "$link") == "$expected_mode" ]] || return 1

    tmpdir=$(mktemp -d -- "$(dirname -- "$TARGET")/.xinitrc.rollback.XXXXXX")
    if ! ln -s -- "$link" "$tmpdir/link"; then
        rmdir -- "$tmpdir" 2>/dev/null || true
        return 1
    fi

    mv -fT -- "$tmpdir/link" "$TARGET" || {
        rm -f -- "$tmpdir/link"
        rmdir -- "$tmpdir" 2>/dev/null || true
        return 1
    }
    rmdir -- "$tmpdir" 2>/dev/null || true

    [[ -L "$TARGET" ]] || return 1
    [[ $(readlink -- "$TARGET") == "$link" ]] || return 1
    resolved=$(readlink -f -- "$TARGET") || return 1
    [[ -f "$resolved" && ! -L "$resolved" ]] || return 1
    [[ "sha256:$(sha "$resolved")" == "$expected_resolved" ]] || return 1
    [[ $(stat -c '%a' -- "$resolved") == "$expected_mode" ]]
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
    local expected_canonical=$1 expected_link=$2 expected_resolved=$3 expected_mode=$4 rollback_dir=$5
    local canonical candidate_hash target_dir staged

    validate_candidate
    canonical=$(canonical_identity)
    [[ $canonical == "$expected_canonical" ]] || {
        printf 'ERROR: canonical candidate changed after review: expected=%s actual=%s\n' \
            "$expected_canonical" "$canonical" >&2
        exit 36
    }

    require_reviewed_symlink "$expected_link" "$expected_resolved" "$expected_mode" || exit 30

    if ! validate_rollback_artifact "$rollback_dir" "$expected_link" "$expected_resolved" "$expected_mode"; then
        printf 'ERROR: supplied rollback artifact is not usable for the reviewed symlink state\n' >&2
        exit 32
    fi

    target_dir=$(dirname -- "$TARGET")
    [[ -w "$target_dir" ]] || {
        printf 'ERROR: target directory is not writable\n' >&2
        exit 31
    }

    candidate_hash=${expected_canonical#sha256:}
    staged=$(mktemp -- "$target_dir/.xinitrc.candidate.XXXXXX")
    install -m "$DESIRED_MODE" -- "$CANONICAL" "$staged"

    if [[ $(sha "$staged") != "$candidate_hash" ]]; then
        rm -f -- "$staged"
        printf 'ERROR: staged candidate identity mismatch; target not mutated\n' >&2
        exit 34
    fi

    canonical=$(canonical_identity)
    if [[ $canonical != "$expected_canonical" ]]; then
        rm -f -- "$staged"
        printf 'ERROR: canonical candidate changed immediately before materialization; target not mutated\n' >&2
        exit 37
    fi

    if ! require_reviewed_symlink "$expected_link" "$expected_resolved" "$expected_mode"; then
        rm -f -- "$staged"
        printf 'ERROR: live symlink state changed immediately before materialization; target not mutated\n' >&2
        exit 35
    fi

    mv -fT -- "$staged" "$TARGET"

    if [[ $(target_type) != REGULAR_NON_SYMLINK ]] \
        || [[ $(live_content_identity) != "sha256:$candidate_hash" ]] \
        || [[ $(stat -c '%a' -- "$TARGET") != "$DESIRED_MODE" ]] \
        || ! bash -n -- "$TARGET"; then
        printf 'ERROR: post-apply proof failed; attempting symlink rollback\n' >&2
        if restore_symlink_rollback "$rollback_dir" "$candidate_hash" "$DESIRED_MODE"; then
            rm -rf -- "$rollback_dir"
            printf 'rollback=PASS\n' >&2
            exit 40
        fi
        printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
        exit 41
    fi

    if ! update_receipt "$candidate_hash"; then
        printf 'ERROR: receipt update failed; attempting symlink rollback\n' >&2
        if restore_symlink_rollback "$rollback_dir" "$candidate_hash" "$DESIRED_MODE"; then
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
  bash pilot/xinitrc.sh observe
  bash pilot/xinitrc.sh validate
  bash pilot/xinitrc.sh preflight
  bash pilot/xinitrc.sh prepare-rollback --expect-link-target <ABSOLUTE_PATH> --expect-resolved sha256:<HEX> --expect-resolved-mode <MODE>
  bash pilot/xinitrc.sh apply --expect-canonical sha256:<HEX> --expect-link-target <ABSOLUTE_PATH> --expect-resolved sha256:<HEX> --expect-resolved-mode <MODE> --rollback <PATH>

observe, validate, preflight, and prepare-rollback do not mutate the managed live target.
prepare-rollback writes only bounded generated recovery state under STATE_ROOT.
apply intentionally replaces the reviewed live symlink with a regular materialized file and MUST NOT run without explicit Stage 5 slice operator approval.
USAGE
}

case ${1:-} in
    observe)
        [[ $# -eq 1 ]] || { usage >&2; exit 64; }
        observe
        ;;
    validate)
        [[ $# -eq 1 ]] || { usage >&2; exit 64; }
        validate_candidate
        printf 'candidate_validation=PASS\n'
        ;;
    preflight)
        [[ $# -eq 1 ]] || { usage >&2; exit 64; }
        preflight
        ;;
    prepare-rollback)
        [[ $# -eq 7 && ${2:-} == --expect-link-target && $3 == /* \
            && ${4:-} == --expect-resolved && $5 =~ ^sha256:[0-9a-f]{64}$ \
            && ${6:-} == --expect-resolved-mode && $7 =~ ^[0-7]{3,4}$ ]] \
            || { usage >&2; exit 64; }
        prepare_rollback "$3" "$5" "$7"
        ;;
    apply)
        [[ $# -eq 11 && ${2:-} == --expect-canonical && $3 =~ ^sha256:[0-9a-f]{64}$ \
            && ${4:-} == --expect-link-target && $5 == /* \
            && ${6:-} == --expect-resolved && $7 =~ ^sha256:[0-9a-f]{64}$ \
            && ${8:-} == --expect-resolved-mode && $9 =~ ^[0-7]{3,4}$ \
            && ${10:-} == --rollback && -n ${11:-} ]] \
            || { usage >&2; exit 64; }
        apply_candidate "$3" "$5" "$7" "$9" "${11}"
        ;;
    *)
        usage >&2
        exit 64
        ;;
esac
