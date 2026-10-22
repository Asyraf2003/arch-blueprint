#!/data/data/com.termux/files/usr/bin/bash
# Manual C experiment only. The PC substitutes public test material, never secrets.
set -euo pipefail
umask 077
for provider in sshd ssh-keygen age age-keygen sha256sum; do
    command -v "$provider" >/dev/null || exit 1
done
mkdir -p "$HOME/.cache"
work=$(mktemp -d "$HOME/.cache/arch-blueprint-usb.XXXXXXXX")
mkdir -m 700 "$work/transfer"
printf '%s\n' '@@CLIENT_PUBLIC_KEY@@' > "$work/authorized_keys"
ssh-keygen -q -t ed25519 -N '' -f "$work/host"
age-keygen -o "$work/age.key" 2> "$work/age-keygen.log"
age-keygen -y "$work/age.key" > "$work/transfer/phone-recipient.txt"
printf 'arch-blueprint-phone-origin-v1\n' > "$work/phone-origin.txt"
age -r '@@PC_AGE_RECIPIENT@@' -o "$work/transfer/phone-origin.age" "$work/phone-origin.txt"
cat > "$work/sshd_config" <<EOF
Port 48222
AddressFamily inet
ListenAddress 127.0.0.1
HostKey $work/host
PidFile $work/sshd.pid
AuthorizedKeysFile $work/authorized_keys
AllowUsers $(id -un)
PasswordAuthentication no
KbdInteractiveAuthentication no
UsePAM no
StrictModes yes
DisableForwarding yes
PermitTTY no
PermitUserRC no
Subsystem sftp internal-sftp
ForceCommand internal-sftp -d $work/transfer
EOF
sshd -t -f "$work/sshd_config"
server=
cleanup() {
    # jobs is the shell's own child table; never stop another SSH service.
    if [[ -n "$server" && $(jobs -pr) == "$server" ]]; then
        kill "$server" 2>/dev/null || true
    fi
    if [[ -n "$server" ]]; then wait "$server" 2>/dev/null || true; fi
    printf '\nPHONE_SESSION=CLOSED\n'
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM
sshd -D -e -f "$work/sshd_config" > "$work/sshd.log" 2>&1 &
server=$!
sleep 1
if ! kill -0 "$server" 2>/dev/null; then
    cat "$work/sshd.log"
    exit 1
fi
read -r _bits fingerprint _comment < <(ssh-keygen -lf "$work/host.pub" -E sha256)
printf '\nPHONE_FINGERPRINT=%s\n' "$fingerprint"
printf 'PHONE_USER=%s\nPHONE_SESSION=OPEN\n' "$(id -un)"
printf 'Biarkan Termux terbuka. Ctrl+C menutup sesi; batas otomatis 15 menit.\n'
deadline=$((SECONDS + 900))
processed=false
corrupt_processed=false
while ((SECONDS < deadline)) && kill -0 "$server" 2>/dev/null; do
    [[ ! -e "$work/transfer/STOP" ]] || break
    if [[ "$processed" == false && -f "$work/transfer/pc-origin.age" ]]; then
        if age -d -i "$work/age.key" -o "$work/pc-origin.txt" "$work/transfer/pc-origin.age"; then
            hash=$(sha256sum "$work/pc-origin.txt")
            printf '%s\n' "${hash%% *}" > "$work/transfer/pc-origin.sha256"
        else
            printf 'FAIL\n' > "$work/transfer/pc-origin.sha256"
        fi
        processed=true
    fi
    if [[ "$corrupt_processed" == false && -f "$work/transfer/corrupt.age" ]]; then
        if age -d -i "$work/age.key" -o "$work/corrupt.txt" "$work/transfer/corrupt.age" 2> "$work/corrupt.log"; then
            printf 'FAIL\n' > "$work/transfer/corrupt-result"
        else
            printf 'REFUSED\n' > "$work/transfer/corrupt-result"
        fi
        rm -f "$work/corrupt.txt"
        corrupt_processed=true
    fi
    sleep 1
done
