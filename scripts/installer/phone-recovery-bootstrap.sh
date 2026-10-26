#!/data/data/com.termux/files/usr/bin/bash
# Public code/key metadata only. Raw routine keys travel later through SFTP.
set -euo pipefail
umask 077
for provider in curl sha256sum sshd ssh-keygen age timeout; do
    command -v "$provider" >/dev/null || exit 1
done
missing=()
command -v python >/dev/null || missing+=(python)
command -v git >/dev/null || missing+=(git)
if ((${#missing[@]})); then pkg install -y "${missing[@]}"; fi
mkdir -p "$HOME/.cache"
work=$(mktemp -d "$HOME/.cache/arch-phone-bootstrap.XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
curl -fsS --max-time 20 'http://127.0.0.1:8023/code.zip' -o "$work/code.zip"
printf '%s  %s\n' '@@CODE_SHA256@@' "$work/code.zip" | sha256sum -c - >/dev/null
python - "$work/code.zip" "$work/code" <<'PY'
import sys,zipfile
from pathlib import PurePosixPath
with zipfile.ZipFile(sys.argv[1]) as source:
    for name in source.namelist():
        path=PurePosixPath(name)
        if path.is_absolute() or '..' in path.parts or path.as_posix()!=name:
            raise SystemExit('public code path rejected')
    source.extractall(sys.argv[2])
PY
python "$work/code/scripts/installer/phone_recovery_peer.py" \
    --root "$HOME/.local/share/arch-blueprint/recovery" \
    --client-public-key '@@CLIENT_PUBLIC_KEY@@' \
    --paired-sha256 '@@PAIRED_SHA256@@' --emergency-sha256 '@@EMERGENCY_SHA256@@' \
    --session '@@SESSION@@' --mode '@@MODE@@' --kit-sha256 '@@KIT_SHA256@@'
