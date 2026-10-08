#!/usr/bin/env bash
# shellcheck disable=SC2016,SC1091
# Read-only target proof; output written only to the installer-owned private state.
set -Eeuo pipefail
STATE_DIR=${1:?state directory required}
REPO=/opt/arch-blueprint
HOST="$REPO/desired/host/zenbook"
source "$REPO/installer/common.sh"
load_config
FAILED=0
GAPS=0
REPORT=$(mktemp "$STATE_DIR/report.XXXXXX")
trap 'rm -f -- "$REPORT"' EXIT
record() {
    printf '%s\t%s\t%s\n' "$1" "$2" "$3" | tee -a "$REPORT"
    case $2 in FAILED) FAILED=$((FAILED+1)) ;; GAP) GAPS=$((GAPS+1)) ;; esac
}
check() {
    local name=$1 detail=$2
    shift 2
    if "$@" >/dev/null 2>&1; then record "$name" PASS "$detail"; else record "$name" FAILED "$detail"; fi
}
file_check() {
    local source=$1 target=$2 mode=$3 owner=$4
    [[ -f $target && ! -L $target ]] && cmp -s "$source" "$target" && \
        [[ $(stat -c '%a:%U:%G' "$target") == "$mode:$owner:$owner" ]]
}
check root-identity 'this installation ext4 UUID mounted as /' test "$(findmnt -nro UUID --mountpoint /)" = "$ROOT_UUID"
check esp-identity 'this installation ESP mounted at /boot' test "$(findmnt -nro UUID --mountpoint /boot)" = "$ESP_UUID"
check luks 'expected LUKS UUID; encrypted-root path' cryptsetup isLuks "/dev/disk/by-uuid/$LUKS_UUID"
check cryptroot-active 'active encrypted root mapping' cryptsetup status cryptroot
check uki-linux 'generated UKI exists; running-kernel comparison follows' test -s /boot/EFI/Linux/arch-linux.efi
check uki-lts 'generated LTS UKI exists' test -s /boot/EFI/Linux/arch-linux-lts.efi
entries=$(efibootmgr -v)
direct=$(direct_entry "$ESP_PARTUUID" <<<"$entries")
check firmware-entry 'direct UKI entry for fresh ESP' test -n "$direct"
current=$(awk '/^BootCurrent:/ {print $2}' <<<"$entries")
check firmware-current 'this boot traversed the expected direct primary UKI' test "${current^^}" = "${direct^^}"
if command -v objcopy >/dev/null && [[ -s /boot/EFI/Linux/arch-linux.efi ]]; then
    embedded=$(objcopy --dump-section .uname=/dev/stdout /boot/EFI/Linux/arch-linux.efi /dev/null 2>/dev/null | tr -d '\000')
    if [[ $(uname -r) == "$embedded" ]]; then record running-kernel PASS 'running primary kernel matches generated UKI'; else record running-kernel GAP 'kernel/UKI differs; reboot primary UKI before proof'; fi
fi
enabled=$(od -An -tu1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-* 2>/dev/null | tr -d ' ' || true)
if [[ $enabled == 1 ]]; then
    check secure-boot 'firmware Secure Boot enabled; registered artifacts signed' sbctl verify
else
    record secure-boot GAP 'disabled; --secure-boot requires explicit firmware enrollment; final security is not GREEN'
fi
record luks-recovery GAP 'off-machine passphrase and actual recovery boot must be tested explicitly'
if cryptsetup luksDump --dump-json-metadata "/dev/disk/by-uuid/$LUKS_UUID" | python3 -c 'import json,sys;sys.exit(not any(t.get("type")=="systemd-tpm2" for t in json.load(sys.stdin).get("tokens",{}).values()))'; then
    record luks-tpm GAP 'TPM token present; real auto-unlock boot remains to be proven'
else
    record luks-tpm GAP 'no TPM enrollment; retain passphrase; --enroll-tpm after Secure Boot reboot proof'
fi
check account 'canonical UID/GID/home/shell' test "$(getent passwd asyraf | cut -d: -f3-4,6-7)" = '1000:1000:/home/asyraf:/bin/bash'
check root-password 'password set; no hash captured' test "$(passwd -S root | awk '{print $2}')" = P
check user-password 'password set; no hash captured' test "$(passwd -S asyraf | awk '{print $2}')" = P
check sudo 'native complete policy validates' visudo -c
check sudo-intent 'accepted unrestricted NOPASSWD policy' file_check "$HOST/sudoers/10-asyraf-nopasswd" /etc/sudoers.d/10-asyraf-nopasswd 440 root
check sudo-capability 'operator can elevate noninteractively' as_operator sudo -n true
while read -r package; do
    check "native-$package" 'canonical manifest package installed' pacman -Q "$package"
done < <(manifest_packages "$HOST/packages/native.txt")
while read -r package; do
    check "aur-$package" 'canonical AUR capability installed' pacman -Q "$package"
done < <(manifest_packages "$HOST/packages/foreign.txt")
for package in steam waydroid waydroid-script-git; do
    if pacman -Q "$package" >/dev/null 2>&1; then record "excluded-$package" FAILED 'excluded state installed'; else record "excluded-$package" PASS 'absent'; fi
done
check network-manager 'enabled service' systemctl is-enabled --quiet NetworkManager.service
check network-active 'active service' systemctl is-active --quiet NetworkManager.service
check wifi 'Wi-Fi network interface exposed' bash -c 'compgen -G "/sys/class/net/*/wireless" >/dev/null'
check dns 'static accepted DNS configuration' bash -c '[[ ! -L /etc/resolv.conf ]] && rg -Fxq "nameserver 8.8.8.8" /etc/resolv.conf && rg -Fxq "nameserver 1.1.1.1" /etc/resolv.conf'
check internet 'DNS/TLS available now' curl -fsS --connect-timeout 10 --max-time 20 https://archlinux.org/
check zram 'zram swap active' bash -c 'swapon --show=NAME --noheadings | rg -q "/dev/zram"'
for service in systemd-timesyncd.service acpid.service; do
    check "$service" 'enabled and active' bash -c 'systemctl is-enabled --quiet "$1" && systemctl is-active --quiet "$1"' _ "$service"
done
check fstrim 'timer enabled' systemctl is-enabled --quiet fstrim.timer
check bluetooth-daemon 'enabled and active; optional radio' bash -c 'systemctl is-enabled --quiet bluetooth && systemctl is-active --quiet bluetooth'
if compgen -G '/sys/class/bluetooth/hci*' >/dev/null; then
    check bluetooth-off 'no implicit radio power-on' bash -c 'timeout 15 bluetoothctl show | rg -q "Powered: no"'
    check bluetooth-rfkill 'software block retained' bash -c 'rfkill --noheadings --output TYPE,SOFT | awk '\''$1=="bluetooth" {n++; if($2!="blocked")bad=1} END {exit(n==0 || bad)}'\'''
else
    record bluetooth-radio GAP 'controller absent; base workstation remains usable'
fi
while IFS='|' read -r source target mode; do
    check "payload-$target" 'canonical bytes/owner/mode' file_check "$REPO/$source" "$INSTALL_HOME/$target" "$mode" asyraf
done <<'EOF'
desired/host/zenbook/bash/bashrc|.bashrc|644
desired/portable/bash/bash_profile|.bash_profile|644
desired/portable/openbox/xinitrc|.xinitrc|644
desired/portable/openbox/openbox-session-start|.local/bin/openbox-session-start|755
desired/portable/alacritty/alacritty.toml|.config/alacritty/alacritty.toml|644
desired/host/zenbook/openbox/autostart|.config/openbox/autostart|755
desired/host/zenbook/openbox/rc.xml|.config/openbox/rc.xml|644
desired/portable/nvim/init.lua|.config/nvim/init.lua|644
desired/portable/nvim/lazy-lock.json|.config/nvim/lazy-lock.json|644
desired/host/zenbook/gesture/touchegg.conf|.config/touchegg/touchegg.conf|644
EOF
for file in "$HOST"/bin/*; do
    dest="bin/${file##*/}"
    case ${file##*/} in ds|secure-launch) dest=".local/bin/${file##*/}" ;; esac
    check "script-${file##*/}" 'canonical bytes/owner/mode' file_check "$file" "$INSTALL_HOME/$dest" 755 asyraf
done
for file in drive-sync.service drive-sync.timer; do
    check "$file" 'canonical user-unit payload' file_check "$HOST/systemd/user/$file" "$INSTALL_HOME/.config/systemd/user/$file" 644 asyraf
done
check drive-script 'canonical root script' file_check "$HOST/libexec/arch-drive-sync" /usr/local/libexec/arch-drive-sync 755 root
check drive-sudo 'canonical dedicated sudo rule' file_check "$HOST/sudoers/arch-drive-sync" /etc/sudoers.d/arch-drive-sync 440 root
check drive-units 'native unit validation' as_operator systemd-analyze --user verify "$INSTALL_HOME/.config/systemd/user/drive-sync.service" "$INSTALL_HOME/.config/systemd/user/drive-sync.timer"
check drive-timer 'disabled before first X session; session wrapper controls it' bash -c '[[ $(runuser -u asyraf -- env XDG_RUNTIME_DIR=/run/user/1000 systemctl --user is-enabled drive-sync.timer) == disabled ]]'
check pipewire 'user sound server active' as_operator systemctl --user is-active --quiet pipewire.socket
check wireplumber 'user session manager active' as_operator systemctl --user is-active --quiet wireplumber.service
record speaker-microphone GAP 'actual playback and record/playback on this target required; Dolby is not implied'
record openbox-session GAP 'TTY login -> startx -> Openbox and shortcuts require --verify-session and behavioral proof'
for spec in input gesture; do
    check "host-$spec" 'persistent reconciler proof; X11 behavior separately required' as_operator bash "$HOST/$spec/reconcile.sh" verify
done
if [[ -f $INSTALL_HOME/.ssh/id_ed25519 ]]; then
    check ssh-tpm 'credential/socket/key autoload proof' as_operator bash "$HOST/ssh-agent/reconcile.sh" verify
    record ssh-remote GAP 'authorized Git/server authentication must be proven against operator remote'
else
    record ssh-private GAP 'restore separate external private key using --recover-private'
fi
for pair in 'root:/root/.config/rclone/rclone.conf' 'asyraf:/home/asyraf/.config/rclone/rclone.conf'; do
    owner=${pair%%:*}; path=${pair#*:}
    if [[ -f $path && ! -L $path && $(stat -c '%a:%U:%G' "$path") == "600:$owner:$owner" ]]; then
        check "rclone-$owner" 'accepted remotes resolve; no tokens logged' bash -c 'rclone listremotes --config "$1" | rg -Fxq "ArchBackupCrypt:"' _ "$path"
    else
        record "rclone-$owner" GAP 'restore this separate private file with mode 0600'
    fi
done
if [[ -f /etc/howdy/config.ini ]]; then
    check howdy-config 'canonical configuration' file_check "$HOST/howdy/config.ini" /etc/howdy/config.ini 644 root
    check browser-pam 'canonical custom service' file_check "$HOST/pam/browser-auth" /etc/pam.d/browser-auth 644 root
    check pam-anchors 'exact Howdy semantic activation and native password anchors' python3 -c 'import sys;from pathlib import Path;sys.path.insert(0,sys.argv[1]);from pam import activate;assert all(activate(Path("/etc/pam.d",s).read_text(),s)==Path("/etc/pam.d",s).read_text() and "pam_howdy.so" in Path("/etc/pam.d",s).read_text() for s in ("sudo","login"))' "$REPO/installer"
fi
record howdy-auth GAP 'IR enrollment, real face auth and password fallback must be tested; password metadata is not behavior proof'
for provider in codex claude; do
    check "provider-$provider" 'executable/version; authentication remains external' as_operator "$provider" --version
    record "auth-$provider" GAP 'authenticate with official provider; no session copied'
done
check nvm-node 'accepted provider Node version' as_operator bash -c 'source "$HOME/.nvm/nvm.sh" && nvm use default >/dev/null && [[ $(node --version) == v24.20.0 ]]'
record development-workflow GAP 'editor language servers and actual project workflow require session proof'
record dolby-atmos GAP 'OEM Windows DSP configuration is reference only; no licensed Linux Atmos implementation proven'
record npu-workload GAP 'amdxdna/accel exposure alone is insufficient; supported runtime + real workload + result proof required'
record oled-color-refresh GAP 'native mode/refresh and color accuracy need session measurement; no Windows ICC redistributed'
record camera-ai GAP 'RGB/IR interfaces do not imply Studio Effects/eye contact/NPU processing'
record hardware-parity GAP 'see docs/26-hardware-feature-parity.md for per-feature classification and backlog'
for result in "$STATE_DIR"/results/*; do
    [[ -f $result ]] || continue
    if rg -q $'\tFAILED\t' "$result"; then
        cat "$result" | tee -a "$REPORT"; FAILED=$((FAILED+1))
    elif rg -q $'\tGAP\t' "$result"; then
        cat "$result" | tee -a "$REPORT"; GAPS=$((GAPS+1))
    fi
done
printf 'SUMMARY\tFAILED=%s GAP=%s\tNo end-to-end GREEN inferred\n' "$FAILED" "$GAPS" | tee -a "$REPORT"
chmod 0600 "$REPORT"
sync -f "$REPORT"
mv -fT "$REPORT" "$STATE_DIR/report.tsv"
sync -f "$STATE_DIR"
((FAILED == 0))
