#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../../../.." && pwd -P)
MODEL_SUFFIX=UM3406GA
CREDENTIAL_NAME=ssh-id-ed25519-passphrase
CREDENTIAL_FILE="/etc/credstore.encrypted/${CREDENTIAL_NAME}.cred"
ASKPASS_CANONICAL="$REPO_ROOT/desired/host/zenbook/libexec/arch-ssh-askpass"
ASKPASS_LIVE=/usr/local/libexec/arch-ssh-askpass
SERVICE_CANONICAL="$REPO_ROOT/desired/host/zenbook/systemd/user/ssh-key-autoload.service"
SERVICE_LIVE="$HOME/.config/systemd/user/ssh-key-autoload.service"
AGENT_SOCKET=
SSH_KEY="$HOME/.ssh/id_ed25519"
SSH_PUB="$SSH_KEY.pub"
ENABLED_UNITS="$REPO_ROOT/desired/host/zenbook/maintenance/user-enabled-units.json"

fail() {
    printf 'ERROR: %s\n' "$*" >&2
    exit 1
}

require_cmd() {
    command -v "$1" >/dev/null 2>&1 || fail "required command missing: $1"
}

follow_captured_intent() {
    local intent state load unit active
    intent=$(python3 - "$ENABLED_UNITS" <<'PY'
import json, sys
with open(sys.argv[1]) as stream:
    units = json.load(stream)
if not isinstance(units, list) or any(not isinstance(unit, str) for unit in units):
    raise ValueError('captured enabled units must be a list of unit names')
print('enabled' if 'ssh-key-autoload.service' in units else 'disabled')
PY
    ) || fail 'cannot read captured SSH autoload intent'
    if [[ $intent == enabled ]]; then
        "$1"
        return
    fi
    # Disabled autoload needs neither a private key nor a TPM passphrase probe.
    # A failed native query must not be mistaken for an inactive service.
    state=$(systemctl --user show ssh-key-autoload.service \
        --property=LoadState --property=UnitFileState --property=ActiveState) || \
        fail 'cannot read native SSH autoload state'
    load=$(awk -F= '$1=="LoadState" {print $2}' <<<"$state")
    unit=$(awk -F= '$1=="UnitFileState" {print $2}' <<<"$state")
    active=$(awk -F= '$1=="ActiveState" {print $2}' <<<"$state")
    [[ $active == inactive ]] || fail 'SSH autoload is not inactive as captured; preserve live state for review'
    case "$load:$unit" in
        not-found:|loaded:disabled|loaded:linked|loaded:linked-runtime|loaded:static|loaded:indirect|masked:masked|masked:masked-runtime) ;;
        *) fail "SSH autoload is not disabled as captured: $load/$unit" ;;
    esac
    printf 'SSH_KEY_AUTOLOAD=DISABLED; CAPTURED_USER_INTENT=PASS\n'
}

preflight() {
    local product
    [[ -n ${XDG_RUNTIME_DIR:-} ]] || fail 'operator login runtime is required for enabled SSH autoload'
    AGENT_SOCKET="$XDG_RUNTIME_DIR/ssh-agent.socket"
    product=$(cat /sys/class/dmi/id/product_name 2>/dev/null || true)
    [[ "$product" == *"$MODEL_SUFFIX"* ]] || fail "refusing non-$MODEL_SUFFIX host: ${product:-UNKNOWN}"

    for cmd in awk cmp grep install ssh-add ssh-keygen stat sudo systemctl systemd-analyze systemd-creds; do
        require_cmd "$cmd"
    done

    [[ -f "$SSH_KEY" && ! -L "$SSH_KEY" ]] || fail "SSH private key missing: $SSH_KEY"
    [[ $(stat -c '%a' "$SSH_KEY") == 600 ]] || fail "SSH private key must be mode 600"
    systemd-analyze has-tpm2 >/dev/null 2>&1 || fail "TPM2 support unavailable"
    sudo -n true >/dev/null 2>&1 || fail "non-interactive sudo is required by the accepted workstation policy"
}

credential_works() {
    sudo -n test -f "$CREDENTIAL_FILE" >/dev/null 2>&1 || return 1
    sudo -n systemd-creds decrypt \
        --name="$CREDENTIAL_NAME" \
        "$CREDENTIAL_FILE" - >/dev/null 2>&1
}

enroll_credential() {
    local secret tmp
    [[ -t 0 ]] || fail "TPM credential enrollment requires an interactive TTY"

    sudo install -d -o root -g root -m 0700 /etc/credstore.encrypted
    tmp="${CREDENTIAL_FILE}.new"
    sudo rm -f -- "$tmp"

    read -rsp 'SSH key passphrase (TPM enrollment, one time): ' secret
    echo

    if ! printf '%s' "$secret" | sudo systemd-creds encrypt \
        --with-key=tpm2 \
        --name="$CREDENTIAL_NAME" \
        - "$tmp"; then
        unset secret
        sudo rm -f -- "$tmp"
        fail "TPM credential enrollment failed"
    fi
    unset secret

    sudo chown root:root "$tmp"
    sudo chmod 0600 "$tmp"

    if ! sudo -n systemd-creds decrypt \
        --name="$CREDENTIAL_NAME" \
        "$tmp" - >/dev/null 2>&1; then
        sudo rm -f -- "$tmp"
        fail "new TPM credential cannot be decrypted on this host"
    fi

    sudo mv -f -- "$tmp" "$CREDENTIAL_FILE"
    echo 'SSH_TPM_CREDENTIAL=ENROLLED'
}

materialize() {
    sudo install -Dm0755 "$ASKPASS_CANONICAL" "$ASKPASS_LIVE"
    install -Dm0644 "$SERVICE_CANONICAL" "$SERVICE_LIVE"
    systemctl --user daemon-reload
    systemctl --user enable --now ssh-agent.socket
    systemctl --user enable ssh-key-autoload.service
}

start_autoload() {
    systemctl --user reset-failed ssh-key-autoload.service >/dev/null 2>&1 || true
    if ! systemctl --user restart ssh-key-autoload.service; then
        systemctl --user --no-pager --full status ssh-key-autoload.service >&2 || true
        fail "SSH key autoload failed; rerun with 'reenroll' if the stored passphrase is stale"
    fi
}

ensure_public_key() {
    local -a pubs
    [[ -f "$SSH_PUB" ]] && return 0

    mapfile -t pubs < <(SSH_AUTH_SOCK="$AGENT_SOCKET" ssh-add -L)
    ((${#pubs[@]} == 1)) || fail "cannot derive $SSH_PUB safely: agent contains ${#pubs[@]} public keys"
    printf '%s\n' "${pubs[0]}" > "$SSH_PUB"
    chmod 0644 "$SSH_PUB"
    echo 'SSH_PUBLIC_KEY=DERIVED_FROM_AGENT'
}

verify() {
    local expected actual

    preflight
    [[ -f "$SSH_PUB" && ! -L "$SSH_PUB" ]] || fail "SSH public key missing: run setup"
    credential_works || fail "TPM credential missing or not decryptable"
    cmp -s "$ASKPASS_CANONICAL" "$ASKPASS_LIVE" || fail "askpass helper drift"
    cmp -s "$SERVICE_CANONICAL" "$SERVICE_LIVE" || fail "ssh-key-autoload.service drift"

    systemctl --user is-enabled --quiet ssh-agent.socket || fail "ssh-agent.socket is not enabled"
    systemctl --user is-active --quiet ssh-agent.socket || fail "ssh-agent.socket is not active"
    systemctl --user is-enabled --quiet ssh-key-autoload.service || fail "ssh-key-autoload.service is not enabled"
    systemctl --user is-active --quiet ssh-key-autoload.service || fail "ssh-key-autoload.service is not active"
    [[ -S "$AGENT_SOCKET" ]] || fail "ssh-agent socket missing: $AGENT_SOCKET"

    expected=$(ssh-keygen -E sha256 -lf "$SSH_PUB" | awk '{print $2}')
    actual=$(SSH_AUTH_SOCK="$AGENT_SOCKET" ssh-add -E sha256 -l | awk '{print $2}')
    grep -Fxq "$expected" <<<"$actual" || fail "expected SSH key is not loaded in ssh-agent"

    printf 'SSH_AGENT_SOCKET=PASS\n'
    printf 'SSH_TPM_CREDENTIAL=PASS\n'
    printf 'SSH_KEY_AUTOLOAD=PASS\n'
    printf 'SSH_KEY_FINGERPRINT=%s\n' "$expected"
}

setup() {
    preflight
    if ! credential_works; then
        enroll_credential
    else
        echo 'SSH_TPM_CREDENTIAL=REUSED'
    fi
    materialize
    start_autoload
    ensure_public_key
    verify
}

reenroll() {
    preflight
    enroll_credential
    materialize
    start_autoload
    ensure_public_key
    verify
}

usage() {
    cat <<'USAGE'
Usage:
  bash desired/host/zenbook/ssh-agent/reconcile.sh setup
  bash desired/host/zenbook/ssh-agent/reconcile.sh verify
  bash desired/host/zenbook/ssh-agent/reconcile.sh reenroll
  bash desired/host/zenbook/ssh-agent/reconcile.sh reconstruct
  bash desired/host/zenbook/ssh-agent/reconcile.sh verify-intent

setup    Idempotent host setup. Enrolls the SSH passphrase only when the TPM
         credential is absent/unusable, then restores and starts the agent path.
verify   Read-only proof of canonical files, TPM credential, socket/service state,
         and expected SSH key fingerprint loaded in the agent.
reenroll Replace the TPM credential after a passphrase change or credential loss.
reconstruct  Follow captured enabled-unit intent; delegate to setup only when enabled.
verify-intent Follow captured intent; verify inactive/disabled without probing secrets,
              or run strict enabled-agent proof when autoload is desired.
USAGE
}

case ${1:-} in
    setup) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; setup ;;
    verify) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; verify ;;
    reenroll) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; reenroll ;;
    reconstruct) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; follow_captured_intent setup ;;
    verify-intent) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; follow_captured_intent verify ;;
    *) usage >&2; exit 64 ;;
esac
