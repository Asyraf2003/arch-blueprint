#!/usr/bin/env bash
# Fail-closed host migration: preserve Howdy/PAM, SSH, KDE Connect, CopyQ, VPN.
set -euo pipefail
umask 077

die() { printf 'REFUSED: %s\n' "$*" >&2; exit 1; }
[[ $(id -u) -ne 0 ]] || die 'run as desktop user, not root'
[[ $HOME == /* && -d $HOME ]] || die 'invalid HOME'
for tool in pacman sudo nmcli grep sed install stat bash pgrep find cp \
    mktemp date sha256sum systemctl chmod mv wc; do
  command -v "$tool" >/dev/null 2>&1 || die "missing tool: $tool"
done

live="$HOME/.local/bin/secure-launch"
[[ -f $live && ! -L $live ]] || die 'secure-launch missing or symlink'
[[ -r /etc/pam.d/browser-auth ]] || die 'browser-auth PAM service missing'
grep -Fq 'pam_howdy.so' /etc/pam.d/browser-auth || die 'Howdy PAM missing'
grep -Fq 'pamtester browser-auth "$USER" authenticate' "$live" ||
  die 'face-first gate changed'
grep -Fq 'pamtester system-auth "$USER" authenticate' "$live" ||
  die 'password fallback changed'
[[ $(grep -o -- '--password-store=gnome-libsecret' "$live" | wc -l) -eq 3 ]] ||
  die 'unexpected browser backend; refusing live customization overwrite'
[[ $(grep -cF 'Face ID failed, Input password :' "$live" || :) -eq 1 ]] ||
  die 'one-line terminal fallback absent; reconcile UI first'

for pkg in howdy-git kwallet kio kdeconnect copyq; do
  pacman -Qq "$pkg" >/dev/null 2>&1 || die "needed package missing: $pkg"
done
systemctl --user is-active --quiet ssh-agent.socket ||
  die 'SSH agent socket is not active'
nmcli -t -f NAME,TYPE connection show | grep -Fxq 'proton-wg:wireguard' ||
  die 'NetworkManager proton-wg profile missing'
sudo -n true >/dev/null || die 'accepted sudo policy unavailable'

remove=(gnome-keyring seahorse python-proton-keyring-linux proton-vpn-cli proton-vpn-daemon)
for pkg in "${remove[@]}"; do
  pacman -Qq "$pkg" >/dev/null 2>&1 || die "expected package absent: $pkg"
done
plan_output=$(pacman -R --print "${remove[@]}") ||
  die 'pacman dependency simulation failed'
mapfile -t plan <<< "$plan_output"
[[ ${#plan[@]} -eq ${#remove[@]} ]] ||
  die 'pacman proposed unexpected removal set'
for pkg in "${remove[@]}"; do
  found=0
  for entry in "${plan[@]}"; do [[ $entry == "$pkg"-* ]] && found=1; done
  [[ $found == 1 ]] || die "missing planned removal: $pkg"
done

# Ensure browser SQLite backups are consistent, without killing apps.
if pgrep -u "$(id -u)" -x 'brave|chromium' >/dev/null 2>&1; then
  die 'close Brave/Chromium; retry from a terminal (no changes made)'
fi

ring="$HOME/.local/share/keyrings"
if [[ -e $ring ]]; then
  [[ -d $ring && ! -L $ring ]] || die 'unexpected keyrings path'
  if [[ -e "$ring/default" ]]; then
    [[ -f "$ring/default" && ! -L "$ring/default" ]] ||
      die 'unexpected keyring default file'
    [[ $(stat -c '%s' "$ring/default") == 7 ]] ||
      die 'keyring alias has changed; inspect before migration'
  fi
  while IFS= read -r -d '' item; do
    [[ $item == "$ring/default" ]] ||
      die 'additional keyring data exists; preserve before migration'
  done < <(find "$ring" -mindepth 1 -maxdepth 1 -print0)
fi

state="$HOME/.local/state/arch-blueprint"
install -d -m 0700 "$state"
backup=$(mktemp -d "$state/keyring-retire.XXXXXX")
cp -p "$live" "$backup/secure-launch.before"
pacman -Q "${remove[@]}" > "$backup/removed-package-versions"
printf '%s\n' 'Restore secure-launch.before and reinstall package versions if rollback is needed.' > "$backup/README"

# Backup local browser credential DBs/cookie data and encryption metadata.
# No cache, credentials, or private keys are written to the repository.
for profile in "$HOME/.config/BraveSoftware/Brave-Browser" "$HOME/.config/chromium"; do
  [[ -d $profile && ! -L $profile ]] || continue
  while IFS= read -r -d '' f; do
    relative="${f#"$HOME"/}"
    dest="$backup/browser/$relative"
    install -d -m 0700 "$(dirname "$dest")"
    cp -p -- "$f" "$dest"
  done < <(
    find "$profile" -maxdepth 4 -type f \
      \( -name 'Local State' -o -name 'Login Data' \
      -o -name 'Login Data For Account' -o -name 'Cookies' \
      -o -name 'Web Data' -o -name 'Preferences' \
      -o -name 'Secure Preferences' \) -print0
  )
done

tmp=$(mktemp "$HOME/.local/bin/.secure-launch.retire.XXXXXX")
trap 'rm -f -- "$tmp"' EXIT
sed 's/--password-store=gnome-libsecret/--password-store=basic/g' "$live" > "$tmp"
bash -n "$tmp" || die 'candidate launcher syntax invalid'
[[ $(grep -o -- '--password-store=basic' "$tmp" | wc -l) -eq 3 ]] ||
  die 'browser substitution incomplete'
chmod "$(stat -c %a "$live")" "$tmp"
mv -fT "$tmp" "$live"
if ! sudo -n pacman -R --noconfirm "${remove[@]}"; then
  restore=$(mktemp "$HOME/.local/bin/.secure-launch.restore.XXXXXX")
  cp -p "$backup/secure-launch.before" "$restore"
  mv -fT "$restore" "$live"
  die "package removal failed; launcher restored; backup=$backup"
fi

# Only retire the previously audited seven-byte alias metadata.
if [[ -d $ring && ! -L $ring ]]; then mv -- "$ring" "$backup/keyrings"; fi

bash -n "$live" || die 'post-removal launcher syntax invalid'
for pkg in "${remove[@]}"; do
  if pacman -Qq "$pkg" >/dev/null 2>&1; then
    die "package unexpectedly remains: $pkg"
  fi
done
systemctl --user is-active --quiet ssh-agent.socket || die 'SSH agent inactive'
nmcli -t -f NAME,TYPE connection show | grep -Fxq 'proton-wg:wireguard' ||
  die 'VPN profile missing after removal'
printf 'GNOME_KEYRING=REMOVED\n'
printf 'SEAHORSE_AND_PROTON_CLI=REMOVED\n'
printf 'HOWDY_PAM=UNCHANGED\n'
printf 'BROWSER_BACKEND=BASIC\n'
printf 'KDE_CONNECT_KWALLET_COPYQ=PRESERVED\n'
printf 'VPN_PROFILE=PRESERVED\n'
printf 'SSH_AGENT=ACTIVE\n'
printf 'BACKUP=%s\n' "$backup"
printf 'RELOGIN_REQUIRED=YES\n'
