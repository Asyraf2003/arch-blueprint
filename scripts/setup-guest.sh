#!/usr/bin/env bash
# Explicit guest deployment; does not redeploy the operator desktop.
set -euo pipefail
REPO=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)
case ${1:-} in
    apply|verify|rollback)
        [[ $# == 1 ]] || exit 64
        if [[ $1 == apply ]]; then
            for package in python nftables acl pam systemd util-linux networkmanager openbox xorg-xinit polkit bluez-utils dbus; do
                pacman -Q "$package" >/dev/null || {
                    echo "ERROR: missing system package: $package (install with pacman -Syu --needed)" >&2
                    exit 1
                }
            done
        fi
        exec sudo /usr/bin/python3 "$REPO/desired/host/zenbook/guest/manage.py" "$1"
        ;;
    reset)
        [[ $# == 1 ]] || exit 64
        exec sudo /usr/local/libexec/arch-guest-session reset
        ;;
    *) echo 'Usage: bash scripts/setup-guest.sh {apply|verify|reset|rollback}' >&2; exit 64 ;;
esac
