#!/usr/bin/env bash
# Bounded deployment/recovery for wp, media, Openbox hook and accepted help text.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
repo=$(cd -- "$here/../../../.." && pwd -P)
root="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/wp/deploy"
sources=("$repo/desired/host/zenbook/bin/wp" "$here/mountain.jpg" "$here/black.ppm" "$repo/desired/host/zenbook/openbox/autostart" "$repo/desired/host/zenbook/bin/helpme" "$here/nakal.png")
targets=("$HOME/bin/wp" "$HOME/bin/.wp/mountain.jpg" "$HOME/bin/.wp/black.ppm" "$HOME/.config/openbox/autostart" "$HOME/bin/helpme" "$HOME/bin/.wp/nakal.png")
modes=(755 644 644 755 755 644)
old_autostart=5a7d59243841a9b8a22251d2b039117622ffe0afb92cc63ba2b235667ef68781
first_wp_hook=a2cf8e046c22e756e95de13502b34144f390a9cea00eb759d96e60f35c12e58e
sha() { sha256sum -- "$1" | cut -d' ' -f1; }
fail() { printf 'ERROR: %s\n' "$*" >&2; exit 1; }

validate() {
    local i
    for i in "${!sources[@]}"; do
        [[ -f ${sources[$i]} && ! -L ${sources[$i]} ]] || fail "canonical file missing/nonregular: ${sources[$i]}"
        if [[ -L ${targets[$i]} ]]; then
            [[ $(readlink -f "${targets[$i]}") == "${sources[$i]}" ]] || fail "foreign symlink target: ${targets[$i]}"
        fi
        [[ ! -e ${targets[$i]} || -f ${targets[$i]} ]] || fail "nonregular target: ${targets[$i]}"
    done
    [[ ! -L "$HOME/bin" && ! -L "$HOME/bin/.wp" ]] || fail 'bin/media directory symlink refused'
    bash -n -- "${sources[0]}"
    bash -n -- "${sources[3]}"
}

verify() {
    local i
    validate
    for i in "${!sources[@]}"; do
        cmp -s -- "${sources[$i]}" "${targets[$i]}" || fail "file differs: ${targets[$i]}"
        [[ $(stat -Lc '%a' -- "${targets[$i]}") == "${modes[$i]}" ]] || fail "mode differs: ${targets[$i]}"
    done
    printf 'WALLPAPER_FILES=PASS\nWALLPAPER_VISUAL=REQUIRES_OPERATOR\n'
}

put() {
    local source=$1 target=$2 mode=$3 temporary
    temporary=$(mktemp -- "$(dirname -- "$target")/.wp-deploy.XXXXXXXX") || return 1
    install -m "$mode" -- "$source" "$temporary" || { rm -f -- "$temporary"; return 1; }
    mv -fT -- "$temporary" "$target" || { rm -f -- "$temporary"; return 1; }
}

restore() {
    local backup=$1 i before_mode ident
    while IFS=$'\t' read -r i before_mode ident; do
        if [[ $ident == ABSENT ]]; then
            rm -f -- "${targets[$i]}" || return 1
        else
            put "$backup/$i" "${targets[$i]}" "$before_mode" || return 1
            [[ $(sha "${targets[$i]}") == "$ident" ]] || return 1
        fi
    done < "$backup/before.tsv"
}

case "${1:-}" in
    apply)
        [[ $# == 1 ]] || fail 'usage: reconcile.sh apply'
        validate
        # A fresh target may have no user autostart yet. Existing sessions must
        # match the reviewed baseline or this deployment, never arbitrary drift.
        if [[ -f ${targets[3]} ]]; then
            current=$(sha "${targets[3]}")
            [[ $current == "$old_autostart" || $current == "$first_wp_hook" || $current == "$(sha "${sources[3]}")" ]] || fail 'Openbox autostart changed; review its diff before apply'
        fi
        mkdir -p -- "$root" "$HOME/bin/.wp" "$HOME/.config/openbox"
        backup=$(mktemp -d -- "$root/backup.XXXXXXXX")
        for i in "${!targets[@]}"; do
            if [[ -f ${targets[$i]} ]]; then
                install -m 600 -- "${targets[$i]}" "$backup/$i"
                printf '%s\t%s\t%s\n' "$i" "$(stat -Lc '%a' -- "${targets[$i]}")" "$(sha "$backup/$i")" >> "$backup/before.tsv"
            else
                printf '%s\t-\tABSENT\n' "$i" >> "$backup/before.tsv"
            fi
        done
        for i in "${!targets[@]}"; do
            if [[ -L ${targets[$i]} && $(readlink -f "${targets[$i]}") == "${sources[$i]}" ]]; then continue; fi
            if ! put "${sources[$i]}" "${targets[$i]}" "${modes[$i]}"; then
                restore "$backup" || fail "apply and recovery failed; backup: $backup"
                fail "apply failed; previous files restored; backup: $backup"
            fi
        done
        if ! (verify); then
            restore "$backup" || fail "verification and recovery failed; backup: $backup"
            fail "verification failed; previous files restored; backup: $backup"
        fi
        for i in "${!targets[@]}"; do
            printf '%s\t%s\t%s\n' "$i" "${modes[$i]}" "$(sha "${targets[$i]}")" >> "$backup/after.tsv"
        done
        printf 'WALLPAPER_APPLY=PASS\nBACKUP=%s\n' "$backup"
        printf 'Run wp on from Openbox; no background was changed by deployment.\n'
        ;;
    verify)
        [[ $# == 1 ]] || fail 'usage: reconcile.sh verify'
        verify
        ;;
    rollback)
        [[ $# == 2 ]] || fail 'usage: reconcile.sh rollback BACKUP'
        backup=$2
        [[ $backup == "$root"/backup.* && -d $backup && ! -L $backup ]] || fail 'invalid backup path'
        [[ -f $backup/before.tsv && -f $backup/after.tsv ]] || fail 'incomplete backup'
        validate
        # Check every target and backup before restoring any file.
        indices=("${!targets[@]}")
        # Original five-file receipts predate the additional artwork. Keep its
        # independently managed state intact when restoring that older snapshot.
        [[ $(wc -l < "$backup/after.tsv") != 5 ]] || indices=(0 1 2 3 4)
        for i in "${indices[@]}"; do
            expected=$(awk -F '\t' -v i="$i" '$1==i {print $3}' "$backup/after.tsv")
            [[ $expected =~ ^[0-9a-f]{64}$ && -f ${targets[$i]} ]] || fail 'invalid deployed receipt'
            [[ $(sha "${targets[$i]}") == "$expected" ]] || fail "target changed after apply: ${targets[$i]}"
            [[ $(stat -Lc '%a' -- "${targets[$i]}") == "${modes[$i]}" ]] || fail "target mode changed after apply: ${targets[$i]}"
            before=$(awk -F '\t' -v i="$i" '$1==i {print $3}' "$backup/before.tsv")
            [[ $before == ABSENT || ( $before =~ ^[0-9a-f]{64}$ && -f $backup/$i && $(sha "$backup/$i") == "$before" ) ]] || fail 'invalid backup content'
        done
        restore "$backup" || fail "recovery failed; backup retained: $backup"
        printf 'WALLPAPER_ROLLBACK=PASS\nRestart Openbox session to replay the restored autostart.\n'
        ;;
    *) fail 'usage: reconcile.sh apply | verify | rollback BACKUP' ;;
esac
