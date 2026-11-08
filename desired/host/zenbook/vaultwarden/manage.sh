#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
engine=(docker)
if [[ ${1:-status} != validate ]] && ! docker info >/dev/null 2>&1; then
    engine=(sudo docker)
fi
compose=("${engine[@]}" compose -f "$root/compose.yaml")
case ${1:-status} in
  validate) "${compose[@]}" config -q ;;
  up|signup)
    "${engine[@]}" info >/dev/null
    # A previous installation is a recovery branch, not permission for a competing vault.
    foreign=$("${engine[@]}" ps -a --filter name=vaultwarden --format '{{.Names}} {{.Label "com.docker.compose.project"}}' |
        awk '$2 != "arch-vaultwarden" {print $1}')
    [[ -z $foreign ]] || { printf 'Existing Vaultwarden requires review: %s\n' "$foreign" >&2; exit 1; }
    if [[ ${1} == signup ]]; then
        # Explicit compose flag survives sudo's environment filtering.
        signup_config=$(mktemp)
        trap 'rm -f "$signup_config"' EXIT
        printf 'services:\n  vaultwarden:\n    environment:\n      SIGNUPS_ALLOWED: "true"\n' > "$signup_config"
        "${compose[@]}" -f "$signup_config" up -d --wait --wait-timeout 120
        echo 'Create your account at http://localhost:8222, then run this script with up to close registration.'
    else
        "${compose[@]}" up -d --wait --wait-timeout 120
    fi
    curl --fail --silent --show-error --retry 12 --retry-connrefused --retry-delay 2 http://localhost:8222/alive
    printf '\nVAULTWARDEN_HTTP=PASS\n'
    ;;
  status) "${compose[@]}" ps ;;
  stop) "${compose[@]}" stop ;;
  backup)
    # Built-in SQLite online backup; full attachment/key backup remains a separate recovery input.
    "${compose[@]}" exec -T vaultwarden /vaultwarden backup
    ;;
  *) echo "Usage: $0 {validate|up|signup|status|stop|backup}" >&2; exit 2 ;;
esac
