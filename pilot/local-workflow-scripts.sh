#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd -P)
CANONICAL_DIR="$REPO_ROOT/desired/host/zenbook/bin"
TARGET_DIR="$HOME/bin"
STATE_ROOT="${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/local-workflow-scripts"
RECEIPT="$STATE_ROOT/latest-successful.sha256"
DESIRED_MODE=755
SPECIAL_TARGETS=(ds secure-launch)

in_list() {
    local wanted=$1 item
    shift
    for item in "$@"; do
        [[ "$item" == "$wanted" ]] && return 0
    done
    return 1
}

canonical_names() {
    local path name
    for path in "$CANONICAL_DIR"/*; do
        [[ -e "$path" ]] || continue
        name=${path##*/}
        in_list "$name" "${SPECIAL_TARGETS[@]}" && continue
        printf '%s\n' "$name"
    done
}

mapfile -t NAMES < <(canonical_names)

(( ${#NAMES[@]} > 0 )) || {
    echo 'ERROR: no canonical ~/bin payloads discovered' >&2
    exit 2
}

sha() {
    sha256sum -- "$1" | cut -d' ' -f1
}

require_regular() {
    local path=$1 label=$2
    [[ -f "$path" ]] || { printf 'ERROR: missing file: %s\n' "$path" >&2; exit 2; }
    if [[ -L "$path" ]]; then
        [[ "$path" == "$TARGET_DIR/"* && $(readlink -f "$path") == "$CANONICAL_DIR/${path##*/}" ]] || {
            printf 'ERROR: foreign symlink: %s\n' "$path" >&2; exit 2;
        }
    fi
}

validate_payload() {
    local path=$1 first
    IFS= read -r first < "$path" || true
    case "$first" in
        '#!'*bash*|'#!'*'/sh'*)
            bash -n -- "$path"
            ;;
        '#!'*python*)
            python3 -c 'import ast,sys;from pathlib import Path;ast.parse(Path(sys.argv[1]).read_text())' "$path"
            ;;
        *)
            :
            ;;
    esac
}

manifest_stream() {
    local root=$1 name path mode
    for name in "${NAMES[@]}"; do
        path="$root/$name"
        require_regular "$path" "$name"
        mode=$(stat -Lc '%a' -- "$path")
        printf '%s\tsha256:%s\t%s\n' "$name" "$(sha "$path")" "$mode"
    done
}

batch_identity() {
    local root=$1
    manifest_stream "$root" | sha256sum | cut -d' ' -f1
}

validate_candidate() {
    local name path mode
    command -v bash >/dev/null 2>&1 || {
        printf 'ERROR: bash is not available in PATH\n' >&2
        exit 3
    }

    for name in "${NAMES[@]}"; do
        path="$CANONICAL_DIR/$name"
        require_regular "$path" "canonical:$name"
        mode=$(stat -Lc '%a' -- "$path")
        [[ $mode == "$DESIRED_MODE" ]] || {
            printf 'ERROR: canonical mode for %s is %s, expected %s\n' "$name" "$mode" "$DESIRED_MODE" >&2
            exit 4
        }
        validate_payload "$path"
    done
}

validate_live_targets() {
    local name
    for name in "${NAMES[@]}"; do
        require_regular "$TARGET_DIR/$name" "live:$name"
    done
}

receipt_identity() {
    local value
    [[ -e "$RECEIPT" ]] || { printf 'NO_RECEIPT\n'; return; }
    [[ -f "$RECEIPT" && ! -L "$RECEIPT" ]] || { printf 'INVALID_RECEIPT\n'; return; }
    IFS= read -r value < "$RECEIPT" || true
    [[ $value =~ ^[0-9a-f]{64}$ ]] || { printf 'INVALID_RECEIPT\n'; return; }
    printf 'sha256:%s\n' "$value"
}

observe() {
    validate_candidate
    validate_live_targets

    local canonical live receipt
    canonical=$(batch_identity "$CANONICAL_DIR")
    live=$(batch_identity "$TARGET_DIR")
    receipt=$(receipt_identity)

    printf 'canonical_batch=sha256:%s\n' "$canonical"
    printf 'live_batch=sha256:%s\n' "$live"
    printf 'receipt=%s\n' "$receipt"

    if [[ $canonical == "$live" ]]; then
        printf 'canonical_vs_live=MATCH\n'
    else
        printf 'canonical_vs_live=DIFFER\n'
    fi

    if [[ $receipt =~ ^sha256: ]]; then
        [[ $receipt == "sha256:$canonical" ]] && printf 'canonical_vs_receipt=MATCH\n' || printf 'canonical_vs_receipt=DIFFER\n'
        [[ $receipt == "sha256:$live" ]] && printf 'receipt_vs_live=MATCH\n' || printf 'receipt_vs_live=DIFFER\n'
    else
        printf 'canonical_vs_receipt=%s\nreceipt_vs_live=%s\n' "$receipt" "$receipt"
    fi
}

preflight() {
    validate_candidate
    validate_live_targets

    local canonical live name
    canonical=$(batch_identity "$CANONICAL_DIR")
    live=$(batch_identity "$TARGET_DIR")

    printf 'candidate_validation=PASS\n'
    printf 'canonical_batch=sha256:%s\n' "$canonical"
    printf 'apply_precondition_live_batch=sha256:%s\n' "$live"
    printf 'desired_mode=%s\n' "$DESIRED_MODE"
    printf 'rollback_root=%s\nreceipt_path=%s\n' "$STATE_ROOT" "$RECEIPT"

    printf '\n=== CANONICAL MANIFEST ===\n'
    manifest_stream "$CANONICAL_DIR"

    printf '\n=== LIVE MANIFEST ===\n'
    manifest_stream "$TARGET_DIR"

    printf '\n=== EXPECTED CONTENT DELTAS ===\n'
    for name in "${NAMES[@]}"; do
        printf '\n--- %s ---\n' "$name"
        diff -u             --label "live:$TARGET_DIR/$name"             --label "canonical:$CANONICAL_DIR/$name"             "$TARGET_DIR/$name" "$CANONICAL_DIR/$name" || true
    done
}

capture_rollback() {
    local expected_live=$1 rollback_dir name path mode
    validate_live_targets

    [[ "sha256:$(batch_identity "$TARGET_DIR")" == "$expected_live" ]] || {
        printf 'ERROR: live batch changed since review; rollback not prepared\n' >&2
        exit 30
    }

    mkdir -p -m 0700 -- "$STATE_ROOT"
    rollback_dir=$(mktemp -d -- "$STATE_ROOT/rollback.pending.XXXXXX")
    chmod 0700 -- "$rollback_dir"

    : > "$rollback_dir/manifest.tsv"
    chmod 0600 -- "$rollback_dir/manifest.tsv"

    for name in "${NAMES[@]}"; do
        path="$TARGET_DIR/$name"
        mode=$(stat -Lc '%a' -- "$path")
        install -m 0600 -- "$path" "$rollback_dir/$name"
        printf '%s\tsha256:%s\t%s\n' "$name" "$(sha "$rollback_dir/$name")" "$mode" >> "$rollback_dir/manifest.tsv"
    done

    [[ "sha256:$(sha256sum "$rollback_dir/manifest.tsv" | cut -d' ' -f1)" == "$expected_live" ]] || {
        rm -rf -- "$rollback_dir"
        printf 'ERROR: rollback manifest identity mismatch\n' >&2
        exit 32
    }

    [[ "sha256:$(batch_identity "$TARGET_DIR")" == "$expected_live" ]] || {
        rm -rf -- "$rollback_dir"
        printf 'ERROR: live batch changed during rollback capture\n' >&2
        exit 33
    }

    printf 'rollback_artifact=%s\n' "$rollback_dir"
    printf 'rollback_batch=%s\n' "$expected_live"
}

manifest_meta() {
    local manifest=$1 wanted=$2 name ident mode
    while IFS=$'\t' read -r name ident mode; do
        if [[ $name == "$wanted" ]]; then
            printf '%s\t%s\n' "$ident" "$mode"
            return 0
        fi
    done < "$manifest"
    return 1
}

validate_rollback_artifact() {
    local dir=$1 expected_live=$2 name ident mode actual count=0

    case "$dir" in
        "$STATE_ROOT"/rollback.pending.*) ;;
        *) return 1 ;;
    esac

    [[ -d "$dir" && ! -L "$dir" ]] || return 1
    [[ -f "$dir/manifest.tsv" && ! -L "$dir/manifest.tsv" ]] || return 1
    [[ "sha256:$(sha256sum "$dir/manifest.tsv" | cut -d' ' -f1)" == "$expected_live" ]] || return 1

    for name in "${NAMES[@]}"; do
        IFS=$'\t' read -r ident mode < <(manifest_meta "$dir/manifest.tsv" "$name") || return 1
        [[ $ident =~ ^sha256:[0-9a-f]{64}$ ]] || return 1
        [[ $mode =~ ^[0-7]{3,4}$ ]] || return 1
        [[ -f "$dir/$name" && ! -L "$dir/$name" ]] || return 1
        actual="sha256:$(sha "$dir/$name")"
        [[ $actual == "$ident" ]] || return 1
        ((count += 1))
    done

    [[ $count -eq ${#NAMES[@]} ]]
}

restore_all() {
    local dir=$1 name ident mode tmp

    for name in "${NAMES[@]}"; do
        IFS=$'\t' read -r ident mode < <(manifest_meta "$dir/manifest.tsv" "$name") || return 1
        tmp=$(mktemp -- "$TARGET_DIR/.$name.rollback.XXXXXX")
        install -m "$mode" -- "$dir/$name" "$tmp" || { rm -f -- "$tmp"; return 1; }
        [[ "sha256:$(sha "$tmp")" == "$ident" ]] || { rm -f -- "$tmp"; return 1; }
        mv -fT -- "$tmp" "$TARGET_DIR/$name" || { rm -f -- "$tmp"; return 1; }
    done

    return 0
}

update_receipt() {
    local hash=$1 tmp
    mkdir -p -m 0700 -- "$STATE_ROOT" || return 1
    tmp=$(mktemp -- "$STATE_ROOT/.receipt.XXXXXX") || return 1
    printf '%s\n' "$hash" > "$tmp" || { rm -f -- "$tmp"; return 1; }
    chmod 0600 -- "$tmp" || { rm -f -- "$tmp"; return 1; }
    mv -fT -- "$tmp" "$RECEIPT"
}

record_current() {
    validate_candidate
    validate_live_targets

    local canonical live
    canonical=$(batch_identity "$CANONICAL_DIR")
    live=$(batch_identity "$TARGET_DIR")

    [[ "$canonical" == "$live" ]] || {
        printf 'ERROR: refusing receipt refresh because canonical/live batch differ: canonical=sha256:%s live=sha256:%s\n' "$canonical" "$live" >&2
        exit 48
    }

    update_receipt "$canonical" || {
        echo 'ERROR: receipt refresh failed' >&2
        exit 49
    }

    printf 'proof_only=PASS\n'
    printf 'canonical_batch=sha256:%s\n' "$canonical"
    printf 'live_batch=sha256:%s\n' "$live"
    printf 'receipt=sha256:%s\n' "$canonical"
    printf 'canonical_vs_live=MATCH\ncanonical_vs_receipt=MATCH\nreceipt_vs_live=MATCH\n'
}

apply_candidate() {
    local expected_canonical=$1 expected_live=$2 rollback_dir=$3
    local canonical live name staged mode
    declare -A STAGED=()

    validate_candidate
    validate_live_targets

    canonical="sha256:$(batch_identity "$CANONICAL_DIR")"
    live="sha256:$(batch_identity "$TARGET_DIR")"

    [[ $canonical == "$expected_canonical" ]] || {
        printf 'ERROR: canonical batch changed after review: expected=%s actual=%s\n' "$expected_canonical" "$canonical" >&2
        exit 36
    }

    [[ $live == "$expected_live" ]] || {
        printf 'ERROR: stale live precondition: expected=%s actual=%s\n' "$expected_live" "$live" >&2
        exit 30
    }

    validate_rollback_artifact "$rollback_dir" "$expected_live" || {
        printf 'ERROR: rollback artifact is unusable for reviewed live state\n' >&2
        exit 32
    }

    [[ -w "$TARGET_DIR" ]] || {
        printf 'ERROR: target directory is not writable: %s\n' "$TARGET_DIR" >&2
        exit 31
    }

    cleanup_staged() {
        local n
        for n in "${NAMES[@]}"; do
            [[ -n ${STAGED[$n]:-} ]] && rm -f -- "${STAGED[$n]}" || true
        done
    }

    for name in "${NAMES[@]}"; do
        staged=$(mktemp -- "$TARGET_DIR/.$name.candidate.XXXXXX")
        STAGED[$name]="$staged"
        install -m "$DESIRED_MODE" -- "$CANONICAL_DIR/$name" "$staged"
        [[ "$(sha "$staged")" == "$(sha "$CANONICAL_DIR/$name")" ]] || {
            cleanup_staged
            printf 'ERROR: staged candidate mismatch for %s\n' "$name" >&2
            exit 34
        }
        validate_payload "$staged"
    done

    [[ "sha256:$(batch_identity "$CANONICAL_DIR")" == "$expected_canonical" ]] || {
        cleanup_staged
        printf 'ERROR: canonical batch changed immediately before apply\n' >&2
        exit 37
    }

    [[ "sha256:$(batch_identity "$TARGET_DIR")" == "$expected_live" ]] || {
        cleanup_staged
        printf 'ERROR: live batch changed immediately before apply\n' >&2
        exit 35
    }

    for name in "${NAMES[@]}"; do
        if ! mv -fT -- "${STAGED[$name]}" "$TARGET_DIR/$name"; then
            cleanup_staged
            printf 'ERROR: materialization failed at %s; attempting batch rollback\n' "$name" >&2
            if restore_all "$rollback_dir"; then
                rm -rf -- "$rollback_dir"
                printf 'rollback=PASS\n' >&2
                exit 40
            fi
            printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
            exit 41
        fi
        STAGED[$name]=""
    done

    for name in "${NAMES[@]}"; do
        mode=$(stat -Lc '%a' -- "$TARGET_DIR/$name")
        if [[ "$(sha "$TARGET_DIR/$name")" != "$(sha "$CANONICAL_DIR/$name")" ]] \
            || [[ $mode != "$DESIRED_MODE" ]] \
            || ! validate_payload "$TARGET_DIR/$name"; then
            printf 'ERROR: post-apply proof failed at %s; attempting batch rollback\n' "$name" >&2
            if restore_all "$rollback_dir"; then
                rm -rf -- "$rollback_dir"
                printf 'rollback=PASS\n' >&2
                exit 42
            fi
            printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
            exit 43
        fi
    done

    [[ "sha256:$(batch_identity "$TARGET_DIR")" == "$expected_canonical" ]] || {
        printf 'ERROR: post-apply batch identity mismatch; attempting batch rollback\n' >&2
        if restore_all "$rollback_dir"; then
            rm -rf -- "$rollback_dir"
            printf 'rollback=PASS\n' >&2
            exit 44
        fi
        printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
        exit 45
    }

    if ! update_receipt "${expected_canonical#sha256:}"; then
        printf 'ERROR: receipt update failed; attempting batch rollback\n' >&2
        if restore_all "$rollback_dir"; then
            rm -rf -- "$rollback_dir"
            printf 'rollback=PASS\n' >&2
            exit 46
        fi
        printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
        exit 47
    fi

    rm -rf -- "$rollback_dir"
    printf 'apply=PASS\npost_apply_proof=PASS\nreceipt=UPDATED\n'
    observe
}

usage() {
    cat <<'USAGE'
Usage:
  bash pilot/local-workflow-scripts.sh observe
  bash pilot/local-workflow-scripts.sh validate
  bash pilot/local-workflow-scripts.sh preflight
  bash pilot/local-workflow-scripts.sh record-current
  bash pilot/local-workflow-scripts.sh prepare-rollback --expect-live-batch sha256:<HEX>
  bash pilot/local-workflow-scripts.sh apply --expect-canonical-batch sha256:<HEX> --expect-live-batch sha256:<HEX> --rollback <PATH>

This pilot dynamically manages canonical payloads under desired/host/zenbook/bin
whose live target is ~/bin. ds and secure-launch are excluded because their accepted
live targets are ~/.local/bin and are owned by separate boundaries.

observe, validate, and preflight are read-only.
record-current mutates only the generated receipt after proving canonical/live equality.
prepare-rollback writes only bounded generated recovery state under STATE_ROOT.
apply mutates the discovered canonical ~/bin targets and requires explicit operator approval.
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
    record-current)
        [[ $# -eq 1 ]] || { usage >&2; exit 64; }
        record_current
        ;;
    prepare-rollback)
        [[ $# -eq 3 && ${2:-} == --expect-live-batch && $3 =~ ^sha256:[0-9a-f]{64}$ ]] || {
            usage >&2
            exit 64
        }
        capture_rollback "$3"
        ;;
    apply)
        [[ $# -eq 7 \
            && ${2:-} == --expect-canonical-batch && $3 =~ ^sha256:[0-9a-f]{64}$ \
            && ${4:-} == --expect-live-batch && $5 =~ ^sha256:[0-9a-f]{64}$ \
            && ${6:-} == --rollback && -n ${7:-} ]] || {
            usage >&2
            exit 64
        }
        apply_candidate "$3" "$5" "$7"
        ;;
    *)
        usage >&2
        exit 64
        ;;
esac
