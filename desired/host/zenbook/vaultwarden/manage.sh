#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
if [[ ${1:-status} == validate ]]; then
    docker compose -f "$root/compose.yaml" config -q
    exit
fi
env_file="$HOME/.config/arch-blueprint/vaultwarden/tailscale.env"
[[ -f $env_file && ! -L $env_file ]] || {
    echo 'Run python3 scripts/setup-vaultwarden-tailscale.py first.' >&2; exit 1;
}
domain=$(python3 - "$env_file" <<'PY'
from pathlib import Path
import re,sys
p=Path(sys.argv[1])
if p.stat().st_mode & 0o077: raise SystemExit('Runtime env must be private0600')
values=dict(line.split('=',1) for line in p.read_text().splitlines() if line)
if set(values)-{'VAULTWARDEN_DOMAIN','VAULTWARDEN_DATA_DIR','VAULTWARDEN_IMAGE'}:
    raise SystemExit('Unknown runtime environment field; preserved')
s=values.get('VAULTWARDEN_DOMAIN','')
if not re.fullmatch(r'https://[a-z0-9-]+\.[a-z0-9.-]+\.ts\.net',s):
    raise SystemExit('Invalid Tailscale server URL')
if values.get('VAULTWARDEN_DATA_DIR') not in (None,str(Path.home()/'projects/infrastructure/vaultwarden/data')):
    raise SystemExit('Unreviewed vault data path; preserved')
if values.get('VAULTWARDEN_IMAGE') not in (None,'vaultwarden/server@sha256:efb3cde962015fcc036b2ea625242248611943b27212ebf4392841fb30fad055'):
    raise SystemExit('Unreviewed archive image; preserved')
print(s)
PY
)
engine=(docker)
if ! docker info >/dev/null 2>&1; then engine=(sudo docker); fi
compose=("${engine[@]}" compose --env-file "$env_file" -f "$root/compose.yaml")
case ${1:-status} in
  up|signup)
    "${engine[@]}" info >/dev/null
    foreign=$("${engine[@]}" ps -a --filter name=vaultwarden --format '{{.Names}} {{.Label "com.docker.compose.project"}}' |
        awk '$2 != "arch-vaultwarden" {print $1}')
    [[ -z $foreign ]] || { printf 'Existing Vaultwarden requires review: %s\n' "$foreign" >&2; exit 1; }
    if [[ $1 == signup ]]; then
        signup_config=$(mktemp)
        trap 'rm -f "$signup_config"' EXIT
        printf 'services:\n  vaultwarden:\n    environment:\n      SIGNUPS_ALLOWED: "true"\n' > "$signup_config"
        "${compose[@]}" -f "$signup_config" up -d --remove-orphans --wait --wait-timeout 120
        printf 'Create account at %s; then run manage.sh up to close registration.\n' "$domain"
    else
        "${compose[@]}" up -d --remove-orphans --wait --wait-timeout 120
    fi
    curl --fail --silent --show-error --retry 12 --retry-connrefused --retry-delay 2 http://127.0.0.1:8222/alive
    printf '\nVAULTWARDEN_BACKEND=PASS\nSERVER_URL=%s\n' "$domain"
    ;;
  verify)
    curl --fail --silent --show-error --retry 12 --retry-delay 2 "$domain/alive"
    printf '\nVAULTWARDEN_HTTPS=PASS\nSERVER_URL=%s\n' "$domain"
    ;;
  status) "${compose[@]}" ps; printf 'SERVER_URL=%s\n' "$domain" ;;
  stop) "${compose[@]}" stop ;;
  backup) "${compose[@]}" exec -T vaultwarden /vaultwarden backup ;;
  *) echo "Usage: $0 {validate|up|signup|verify|status|stop|backup}" >&2; exit 2 ;;
esac
