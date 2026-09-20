#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/.." && pwd -P)
CANONICAL_DIR="$REPO_ROOT/desired/portable/nvim"
TARGET="$HOME/.config/nvim"
STATE_ROOT="${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/nvim"
RECEIPT="$STATE_ROOT/latest-successful.sha256"
NAMES=(init.lua lazy-lock.json)
DESIRED_MODE=644

sha() { sha256sum -- "$1" | awk '{print $1}'; }

require_regular_file() {
    local path=$1 label=$2
    [[ -f "$path" && ! -L "$path" ]] || {
        printf 'ERROR: %s must be a regular non-symlink file: %s\n' "$label" "$path" >&2
        exit 2
    }
}

manifest_stream() {
    local root=$1 name path mode
    for name in "${NAMES[@]}"; do
        path="$root/$name"
        require_regular_file "$path" "$name"
        mode=$(stat -c '%a' -- "$path")
        printf '%s\tsha256:%s\t%s\n' "$name" "$(sha "$path")" "$mode"
    done
}

batch_identity() {
    local root=$1
    manifest_stream "$root" | sha256sum | awk '{print $1}'
}

validate_tree() {
    local root=$1 mode name

    for name in "${NAMES[@]}"; do
        require_regular_file "$root/$name" "$name"
        mode=$(stat -c '%a' -- "$root/$name")
        [[ $mode == "$DESIRED_MODE" ]] || {
            printf 'ERROR: mode for %s is %s, expected %s\n' "$root/$name" "$mode" "$DESIRED_MODE" >&2
            return 1
        }
    done

    command -v nvim >/dev/null 2>&1 || {
        printf 'ERROR: nvim is not available in PATH\n' >&2
        return 1
    }

    nvim --headless -u NONE -i NONE -n         "+lua assert(loadfile([[$root/init.lua]]))"         +qa >/dev/null

    command -v python >/dev/null 2>&1 || {
        printf 'ERROR: python is not available in PATH\n' >&2
        return 1
    }

    python -c 'import json,sys; json.load(open(sys.argv[1], encoding="utf-8"))'         "$root/lazy-lock.json"
}

validate_candidate() {
    [[ -d "$CANONICAL_DIR" && ! -L "$CANONICAL_DIR" ]] || {
        printf 'ERROR: canonical Neovim root must be a regular directory: %s\n' "$CANONICAL_DIR" >&2
        exit 2
    }
    validate_tree "$CANONICAL_DIR"
}

target_type() {
    if [[ -L "$TARGET" ]]; then
        printf 'SYMLINK\n'
    elif [[ -d "$TARGET" ]]; then
        printf 'DIRECTORY_NON_SYMLINK\n'
    elif [[ -e "$TARGET" ]]; then
        printf 'UNSUPPORTED_OTHER\n'
    else
        printf 'ABSENT\n'
    fi
}

resolved_live_root() {
    local type resolved
    type=$(target_type)
    case "$type" in
        SYMLINK)
            resolved=$(readlink -f -- "$TARGET") || return 1
            [[ -d "$resolved" && ! -L "$resolved" ]] || return 1
            printf '%s\n' "$resolved"
            ;;
        DIRECTORY_NON_SYMLINK)
            printf '%s\n' "$TARGET"
            ;;
        *)
            return 1
            ;;
    esac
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

    local canonical type live_root live receipt link_target
    canonical=$(batch_identity "$CANONICAL_DIR")
    type=$(target_type)
    receipt=$(receipt_identity)

    printf 'canonical_root=%s\ncanonical_batch=sha256:%s\n' "$CANONICAL_DIR" "$canonical"
    printf 'live_path=%s\nlive_type=%s\n' "$TARGET" "$type"

    if [[ $type == SYMLINK ]]; then
        link_target=$(readlink -- "$TARGET")
        printf 'live_link_target=%s\n' "$link_target"
    fi

    if live_root=$(resolved_live_root 2>/dev/null); then
        live=$(batch_identity "$live_root")
        printf 'live_resolved_root=%s\nlive_batch=sha256:%s\n' "$live_root" "$live"
    else
        live=""
        printf 'live_batch=UNAVAILABLE\n'
    fi

    printf 'receipt_path=%s\nreceipt=%s\n' "$RECEIPT" "$receipt"

    if [[ -n "$live" && $canonical == "$live" ]]; then
        printf 'canonical_vs_live=MATCH\n'
    else
        printf 'canonical_vs_live=DIFFER\n'
    fi

    if [[ $receipt == "sha256:$canonical" ]]; then
        printf 'canonical_vs_receipt=MATCH\n'
    else
        printf 'canonical_vs_receipt=DIFFER\n'
    fi

    if [[ -n "$live" && $receipt == "sha256:$live" ]]; then
        printf 'receipt_vs_live=MATCH\n'
    else
        printf 'receipt_vs_live=DIFFER\n'
    fi

    if [[ $type == DIRECTORY_NON_SYMLINK && -n "$live" && $canonical == "$live" ]]; then
        printf 'materialization_state=DESIRED\n'
    elif [[ $type == SYMLINK && -n "$live" && $canonical == "$live" ]]; then
        printf 'materialization_state=SYMLINK_TRANSITION_REQUIRED\n'
    else
        printf 'materialization_state=DIFFER\n'
    fi
}

require_reviewed_symlink() {
    local expected_link=$1 expected_batch=$2 actual_link resolved actual_batch

    [[ -L "$TARGET" ]] || {
        printf 'ERROR: live target is no longer the reviewed symlink\n' >&2
        return 1
    }

    actual_link=$(readlink -- "$TARGET")
    [[ $actual_link == "$expected_link" ]] || {
        printf 'ERROR: symlink target changed: expected=%s actual=%s\n' "$expected_link" "$actual_link" >&2
        return 1
    }

    resolved=$(readlink -f -- "$TARGET") || return 1
    [[ -d "$resolved" && ! -L "$resolved" ]] || return 1

    actual_batch="sha256:$(batch_identity "$resolved")"
    [[ $actual_batch == "$expected_batch" ]] || {
        printf 'ERROR: resolved Neovim state changed: expected=%s actual=%s\n' "$expected_batch" "$actual_batch" >&2
        return 1
    }
}

preflight() {
    validate_candidate

    [[ -L "$TARGET" ]] || {
        printf 'ERROR: Neovim ownership transition expects current live target to be a symlink\n' >&2
        exit 20
    }

    local canonical link_target resolved live
    canonical=$(batch_identity "$CANONICAL_DIR")
    link_target=$(readlink -- "$TARGET")
    resolved=$(readlink -f -- "$TARGET")
    [[ -d "$resolved" && ! -L "$resolved" ]] || {
        printf 'ERROR: live Neovim symlink does not resolve to a regular directory\n' >&2
        exit 21
    }
    validate_tree "$resolved"
    live=$(batch_identity "$resolved")

    printf 'candidate_validation=PASS\n'
    printf 'canonical_batch=sha256:%s\n' "$canonical"
    printf 'live_type=SYMLINK\n'
    printf 'apply_precondition_link_target=%s\n' "$link_target"
    printf 'apply_precondition_live_batch=sha256:%s\n' "$live"
    printf 'desired_target_type=DIRECTORY_NON_SYMLINK\n'
    printf 'desired_file_mode=%s\n' "$DESIRED_MODE"
    printf 'rollback_root=%s\nreceipt_path=%s\n' "$STATE_ROOT" "$RECEIPT"

    printf '\n=== CANONICAL MANIFEST ===\n'
    manifest_stream "$CANONICAL_DIR"

    printf '\n=== LIVE RESOLVED MANIFEST ===\n'
    manifest_stream "$resolved"

    printf '\n=== EXPECTED CONTENT DELTAS ===\n'
    local name
    for name in "${NAMES[@]}"; do
        printf '\n--- %s ---\n' "$name"
        diff -u             --label "live:$resolved/$name"             --label "canonical:$CANONICAL_DIR/$name"             "$resolved/$name" "$CANONICAL_DIR/$name" || true
    done
}

validate_rollback_artifact() {
    local dir=$1 expected_link=$2 expected_batch=$3 type link batch
    case "$dir" in
        "$STATE_ROOT"/rollback.pending.*) ;;
        *) return 1 ;;
    esac

    [[ -d "$dir" && ! -L "$dir" ]] || return 1
    for name in type link-target live-batch; do
        [[ -f "$dir/$name" && ! -L "$dir/$name" ]] || return 1
    done

    IFS= read -r type < "$dir/type" || return 1
    IFS= read -r link < "$dir/link-target" || return 1
    IFS= read -r batch < "$dir/live-batch" || return 1

    [[ $type == SYMLINK ]] || return 1
    [[ $link == "$expected_link" ]] || return 1
    [[ $batch == "$expected_batch" ]] || return 1
}

prepare_rollback() {
    local expected_link=$1 expected_batch=$2 rollback_dir

    require_reviewed_symlink "$expected_link" "$expected_batch" || exit 30

    mkdir -p -m 0700 -- "$STATE_ROOT"
    rollback_dir=$(mktemp -d -- "$STATE_ROOT/rollback.pending.XXXXXX")
    chmod 0700 -- "$rollback_dir"

    printf 'SYMLINK\n' > "$rollback_dir/type"
    printf '%s\n' "$expected_link" > "$rollback_dir/link-target"
    printf '%s\n' "$expected_batch" > "$rollback_dir/live-batch"
    chmod 0600 -- "$rollback_dir/type" "$rollback_dir/link-target" "$rollback_dir/live-batch"

    validate_rollback_artifact "$rollback_dir" "$expected_link" "$expected_batch" || {
        rm -rf -- "$rollback_dir"
        printf 'ERROR: rollback capture unusable; target not mutated\n' >&2
        exit 32
    }

    require_reviewed_symlink "$expected_link" "$expected_batch" || {
        rm -rf -- "$rollback_dir"
        printf 'ERROR: live changed during rollback capture; target not mutated\n' >&2
        exit 33
    }

    printf 'rollback_artifact=%s\n' "$rollback_dir"
    printf 'rollback_type=SYMLINK\n'
    printf 'rollback_link_target=%s\n' "$expected_link"
    printf 'rollback_live_batch=%s\n' "$expected_batch"
}

restore_symlink() {
    local dir=$1 expected_candidate=$2 link resolved

    [[ $(target_type) == DIRECTORY_NON_SYMLINK ]] || return 1
    [[ "sha256:$(batch_identity "$TARGET")" == "$expected_candidate" ]] || return 1

    IFS= read -r link < "$dir/link-target" || return 1
    resolved=$(readlink -f -- "$link") || return 1
    [[ -d "$resolved" && ! -L "$resolved" ]] || return 1

    rm -rf -- "$TARGET" || return 1
    ln -s -- "$link" "$TARGET" || return 1
    [[ -L "$TARGET" ]] || return 1
    [[ $(readlink -- "$TARGET") == "$link" ]]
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
    local expected_canonical=$1 expected_link=$2 expected_live=$3 rollback_dir=$4
    local canonical staged name

    validate_candidate
    canonical="sha256:$(batch_identity "$CANONICAL_DIR")"
    [[ $canonical == "$expected_canonical" ]] || {
        printf 'ERROR: canonical candidate changed after review: expected=%s actual=%s\n'             "$expected_canonical" "$canonical" >&2
        exit 36
    }

    require_reviewed_symlink "$expected_link" "$expected_live" || exit 30
    validate_rollback_artifact "$rollback_dir" "$expected_link" "$expected_live" || {
        printf 'ERROR: supplied rollback artifact is unusable\n' >&2
        exit 32
    }

    [[ $TARGET == "$HOME/.config/nvim" ]] || {
        printf 'ERROR: unexpected target path: %s\n' "$TARGET" >&2
        exit 31
    }

    mkdir -p -- "$(dirname -- "$TARGET")"
    staged=$(mktemp -d -- "$(dirname -- "$TARGET")/.nvim.candidate.XXXXXX")
    chmod 0700 -- "$staged"

    for name in "${NAMES[@]}"; do
        install -m "$DESIRED_MODE" -- "$CANONICAL_DIR/$name" "$staged/$name"
    done

    if ! validate_tree "$staged"         || [[ "sha256:$(batch_identity "$staged")" != "$expected_canonical" ]]; then
        rm -rf -- "$staged"
        printf 'ERROR: staged Neovim candidate failed validation; live target not mutated\n' >&2
        exit 34
    fi

    [[ "sha256:$(batch_identity "$CANONICAL_DIR")" == "$expected_canonical" ]] || {
        rm -rf -- "$staged"
        printf 'ERROR: canonical changed immediately before apply\n' >&2
        exit 37
    }

    require_reviewed_symlink "$expected_link" "$expected_live" || {
        rm -rf -- "$staged"
        printf 'ERROR: live symlink changed immediately before apply\n' >&2
        exit 35
    }

    rm -- "$TARGET"

    if ! mv -- "$staged" "$TARGET"; then
        ln -s -- "$expected_link" "$TARGET" || true
        rm -rf -- "$staged"
        printf 'ERROR: materialization failed; symlink restoration attempted\n' >&2
        exit 40
    fi

    if [[ $(target_type) != DIRECTORY_NON_SYMLINK ]]         || ! validate_tree "$TARGET"         || [[ "sha256:$(batch_identity "$TARGET")" != "$expected_canonical" ]]; then
        printf 'ERROR: post-apply proof failed; attempting symlink rollback\n' >&2
        if restore_symlink "$rollback_dir" "$expected_canonical"; then
            rm -rf -- "$rollback_dir"
            printf 'rollback=PASS\n' >&2
            exit 41
        fi
        printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
        exit 42
    fi

    if ! update_receipt "${expected_canonical#sha256:}"; then
        printf 'ERROR: receipt update failed; attempting symlink rollback\n' >&2
        if restore_symlink "$rollback_dir" "$expected_canonical"; then
            rm -rf -- "$rollback_dir"
            printf 'rollback=PASS\n' >&2
            exit 43
        fi
        printf 'rollback=FAILED\nrollback_artifact=%s\n' "$rollback_dir" >&2
        exit 44
    fi

    rm -rf -- "$rollback_dir"
    printf 'apply=PASS\npost_apply_proof=PASS\nreceipt=UPDATED\n'
    observe
}

usage() {
    cat <<'USAGE'
Usage:
  bash pilot/nvim.sh observe
  bash pilot/nvim.sh validate
  bash pilot/nvim.sh preflight
  bash pilot/nvim.sh prepare-rollback --expect-link-target <PATH> --expect-live-batch sha256:<HEX>
  bash pilot/nvim.sh apply --expect-canonical-batch sha256:<HEX> --expect-link-target <PATH> --expect-live-batch sha256:<HEX> --rollback <PATH>

This pilot is intentionally fixed to init.lua + lazy-lock.json.
It migrates ~/.config/nvim from the reviewed legacy symlink to a regular materialized directory.
Generated Lazy/Mason/plugin/cache state is not copied or managed here.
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
        [[ $# -eq 5             && ${2:-} == --expect-link-target && -n ${3:-}             && ${4:-} == --expect-live-batch && $5 =~ ^sha256:[0-9a-f]{64}$ ]] || {
            usage >&2
            exit 64
        }
        prepare_rollback "$3" "$5"
        ;;
    apply)
        [[ $# -eq 9             && ${2:-} == --expect-canonical-batch && $3 =~ ^sha256:[0-9a-f]{64}$             && ${4:-} == --expect-link-target && -n ${5:-}             && ${6:-} == --expect-live-batch && $7 =~ ^sha256:[0-9a-f]{64}$             && ${8:-} == --rollback && -n ${9:-} ]] || {
            usage >&2
            exit 64
        }
        apply_candidate "$3" "$5" "$7" "$9"
        ;;
    *)
        usage >&2
        exit 64
        ;;
esac
