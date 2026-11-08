#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
engine=(docker)
if [[ ${1:-status} != validate ]] && ! docker info >/dev/null 2>&1; then
    engine=(sudo docker)
fi
compose=("${engine[@]}" compose -f "$root/compose.yaml")
trust_local_ca() {
    [[ $EUID != 0 ]] || { echo 'Run as asyraf, without sudo, to trust the CA in your browser.' >&2; return 1; }
    local ca_dir="$HOME/.local/share/arch-blueprint/vaultwarden" nss_dir="$HOME/.local/share/pki/nssdb"
    # Chromium146+ defaults to XDG; an existing legacy DB retains precedence.
    if [[ -d "$HOME/.pki/nssdb" ]]; then nss_dir="$HOME/.pki/nssdb"; fi
    mkdir -p -m700 "$ca_dir" "$nss_dir"
    "${compose[@]}" cp caddy:/data/caddy/pki/authorities/local/root.crt "$ca_dir/ca.crt"
    # sudo docker cp can leave even this public certificate root-owned0600.
    sudo chown -- "$(id -u):$(id -g)" "$ca_dir/ca.crt"
    chmod 0644 "$ca_dir/ca.crt"
    openssl x509 -in "$ca_dir/ca.crt" -noout -checkend 86400 >/dev/null
    sudo trust anchor --store "$ca_dir/ca.crt"
    sudo update-ca-trust
    if [[ ! -f "$nss_dir/cert9.db" ]]; then
        certutil -N --empty-password -d "sql:$nss_dir"
    fi
    certutil -A -d "sql:$nss_dir" -n 'Arch Blueprint Vaultwarden local CA' -t 'C,,' -i "$ca_dir/ca.crt"
    echo 'VAULTWARDEN_LOCAL_CA=TRUSTED'
}
verify_https() {
    trust_local_ca
    curl --fail --silent --show-error --retry 12 --retry-connrefused --retry-delay 2 https://localhost:8222/alive
    printf '\nVAULTWARDEN_HTTPS=PASS\n'
}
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
        echo 'Create your account at https://localhost:8222, then run this script with up to close registration.'
    else
        "${compose[@]}" up -d --wait --wait-timeout 120
    fi
    verify_https
    ;;
  trust) verify_https ;;
  status) "${compose[@]}" ps ;;
  stop) "${compose[@]}" stop ;;
  backup)
    # Built-in SQLite online backup; full attachment/key backup remains a separate recovery input.
    "${compose[@]}" exec -T vaultwarden /vaultwarden backup
    ;;
  *) echo "Usage: $0 {validate|up|signup|trust|status|stop|backup}" >&2; exit 2 ;;
esac
