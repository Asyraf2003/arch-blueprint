#!/usr/bin/env bash
# shellcheck disable=SC2016
HOST_PAYLOAD="$INSTALLER_REPO/desired/host/zenbook"
PORTABLE_PAYLOAD="$INSTALLER_REPO/desired/portable"

target_guard() {
    [[ $EUID == 0 && -f /etc/arch-release ]] || fail 'root on Arch required'
    load_config
    [[ $(findmnt -nro UUID --mountpoint /) == "$ROOT_UUID" ]] || fail 'root filesystem is not this installation'
    [[ $(findmnt -nro UUID --mountpoint /boot) == "$ESP_UUID" ]] || fail 'ESP is not this installation'
    [[ $(cryptsetup luksUUID "/dev/disk/by-uuid/$LUKS_UUID") == "$LUKS_UUID" ]] || fail 'LUKS identity missing'
    # Refuse snapshot substitution on continuation. Fresh source comes from git archive.
    [[ -f /opt/arch-blueprint/installer/target.sh ]] || fail 'installed source snapshot absent'
    INSTALLER_REPO=/opt/arch-blueprint
    HOST_PAYLOAD="$INSTALLER_REPO/desired/host/zenbook"
    PORTABLE_PAYLOAD="$INSTALLER_REPO/desired/portable"
    require_cmds flock sync python3 pacman runuser
    lock_state
}
validate_account_intent() {
    python3 - "$HOST_PAYLOAD/account/operator.conf" <<'PY'
from pathlib import Path
import sys
expected = dict(USER='asyraf', UID='1000', GID='1000', HOME='/home/asyraf',
                SHELL='/bin/bash', SUPPLEMENTARY_GROUPS='wheel',
                PASSWORD_STATE='required-external')
actual = dict(line.split('=',1) for line in Path(sys.argv[1]).read_text().splitlines()
              if line and not line.startswith('#'))
if actual != expected:
    raise SystemExit('Canonical account changed; this exact-host installer must be adapted explicitly before account mutation')
PY
}

configure_base() {
    validate_account_intent
    local actual
    if getent passwd "$INSTALL_USER" >/dev/null; then
        actual=$(getent passwd "$INSTALL_USER" | cut -d: -f3-4,6-7)
        [[ $actual == '1000:1000:/home/asyraf:/bin/bash' ]] || fail 'account identity conflict'
    else
        ! getent passwd 1000 >/dev/null || fail 'UID 1000 is occupied'
        if getent group asyraf >/dev/null; then
            [[ $(getent group asyraf | cut -d: -f3) == 1000 ]] || fail 'asyraf GID conflict'
        else
            ! getent group 1000 >/dev/null || fail 'GID 1000 is occupied'
            groupadd -g1000 asyraf
        fi
        useradd -m -u1000 -g1000 -Gwheel -s /bin/bash asyraf
    fi
    usermod -aG wheel asyraf
    # Provider passwd prompts directly: no password variable, file, argv or log.
    local account
    for account in root asyraf; do
        if [[ $(passwd -S "$account" | awk '{print $2}') != P ]]; then
            printf 'Set %s password (never stored by installer):\n' "$account"
            passwd "$account"
        fi
        [[ $(passwd -S "$account" | awk '{print $2}') == P ]] || fail "$account password not usable"
    done
    visudo -cf "$HOST_PAYLOAD/sudoers/10-asyraf-nopasswd"
    install -Dm0440 "$HOST_PAYLOAD/sudoers/10-asyraf-nopasswd" /etc/sudoers.d/10-asyraf-nopasswd
    visudo -c
    printf 'arch\n' > /etc/hostname
    cat > /etc/hosts <<'EOF'
127.0.0.1 localhost
::1 localhost
127.0.0.1 arch.localdomain arch
127.0.0.1 school.local commerce.local
EOF
    ln -sf /usr/share/zoneinfo/Asia/Makassar /etc/localtime
    hwclock --systohc
    sed -i 's/^#en_US.UTF-8 UTF-8/en_US.UTF-8 UTF-8/' /etc/locale.gen
    locale-gen
    printf 'LANG=en_US.UTF-8\n' > /etc/locale.conf
    printf 'KEYMAP=us\nXKBLAYOUT=us\nXKBMODEL=pc105+inet\nXKBOPTIONS=terminate:ctrl_alt_bksp\n' > /etc/vconsole.conf
    install -d /etc/NetworkManager/conf.d
    printf '[main]\ndns=none\n' > /etc/NetworkManager/conf.d/90-dns-none.conf
    # Package/systemd resolv.conf symlink is not the selected static DNS owner.
    rm -f /etc/resolv.conf
    printf 'nameserver 8.8.8.8\nnameserver 1.1.1.1\n' > /etc/resolv.conf
    chmod 0644 /etc/resolv.conf
    systemctl disable systemd-resolved.service || true
    systemctl enable NetworkManager.service systemd-timesyncd.service fstrim.timer acpid.service
    systemctl set-default multi-user.target
    # Explicit bounded reconstruction defaults; no disk swap/hibernate invented.
    printf '[zram0]\nzram-size = ram / 2\ncompression-algorithm = zstd\nswap-priority = 100\n' > /etc/systemd/zram-generator.conf
}

configure_boot() {
    install -d /etc/kernel /boot/EFI/Linux
    cat > /etc/mkinitcpio.conf <<'EOF'
MODULES=()
BINARIES=()
FILES=()
HOOKS=(base systemd autodetect microcode modconf kms keyboard sd-vconsole block sd-encrypt filesystems fsck)
EOF
    printf 'rd.luks.name=%s=cryptroot root=/dev/mapper/cryptroot rw rd.luks.options=%s=tpm2-device=auto\n' \
        "$LUKS_UUID" "$LUKS_UUID" > /etc/kernel/cmdline
    local kernel
    for kernel in linux linux-lts; do
        cat > "/etc/mkinitcpio.d/$kernel.preset" <<EOF
ALL_config="/etc/mkinitcpio.conf"
ALL_kver="/boot/vmlinuz-$kernel"
PRESETS=('default')
default_uki="/boot/EFI/Linux/arch-$kernel.efi"
EOF
    done
    mkinitcpio -P
    [[ -s /boot/EFI/Linux/arch-linux.efi && -s /boot/EFI/Linux/arch-linux-lts.efi ]] || fail 'UKI generation proof failed'
    # Fallback owns no primary boot selection. Direct entries are generated below.
    bootctl --esp-path=/boot --no-variables install
    local disk entries
    disk="/dev/$(lsblk -dnro PKNAME "/dev/disk/by-partuuid/$ESP_PARTUUID")"
    entries=$(efibootmgr -v)
    if [[ -z $(direct_entry "$ESP_PARTUUID" <<<"$entries") ]]; then
        efibootmgr --create --disk "$disk" --part 1 --label 'Arch Linux UKI Direct' --loader '\EFI\Linux\arch-linux.efi'
    fi
    entries=$(efibootmgr -v)
    local bootnum
    bootnum=$(direct_entry "$ESP_PARTUUID" <<<"$entries")
    [[ $bootnum =~ ^[0-9A-Fa-f]{4}$ ]] || fail 'direct UKI firmware entry missing; no reboot'
    # Preserve other firmware entries while giving the new primary first priority.
    local order
    order=$(awk '/^BootOrder:/ {print $2}' <<<"$entries")
    order=$(tr ',' '\n' <<<"$order" | awk -v n="$bootnum" 'toupper($0)!=toupper(n)' | paste -sd,)
    efibootmgr --bootorder "$bootnum${order:+,$order}"
    efibootmgr --bootnext "$bootnum"
    install -Dm0644 "$INSTALLER_REPO/installer/arch-blueprint-resume.service" /etc/systemd/system/arch-blueprint-resume.service
    systemctl enable arch-blueprint-resume.service
}

network_ready() {
    nmcli radio wifi on
    if ! curl -fsS --connect-timeout 10 --max-time 20 https://archlinux.org/ >/dev/null; then
        printf 'Internet is required. Configure NetworkManager in nmtui; Wi-Fi secret remains local.\n'
        [[ -t 0 ]] || fail 'internet unavailable; run nmtui, then restart resume service'
        nmtui
    fi
    curl -fsS --connect-timeout 10 --max-time 20 https://archlinux.org/ >/dev/null || fail 'network/DNS/TLS failed after connection setup'
    # Critical Wi-Fi requires a kernel/network interface, never a DMI string.
    compgen -G '/sys/class/net/*/wireless' >/dev/null || fail 'Wi-Fi interface absent; check firmware/kernel/device'
    systemctl start user@1000.service
    [[ -S /run/user/1000/bus ]] || fail 'operator user manager unavailable'
}
native_packages() {
    local -a packages
    mapfile -t packages < <(manifest_packages "$HOST_PAYLOAD/packages/native.txt")
    # Repository transaction was refreshed through system-update. If a single
    # nonessential package disappeared, still attempt the other manifest entries.
    if ! pacman -S --needed --noconfirm "${packages[@]}"; then
        local package
        for package in "${packages[@]}"; do
            run_stage "native-$package" optional native_one "$package"
        done
    fi
    pacman -Q "${packages[@]}" >/dev/null
    # Kernel package updates have native mkinitcpio/sbctl lifecycle ownership.
    [[ -s /boot/EFI/Linux/arch-linux.efi ]] || fail 'UKI absent after package transaction'
}
native_one() { pacman -S --needed --noconfirm "$1"; pacman -Q "$1" >/dev/null; }
desktop_dependencies() {
    pacman -Q openbox xorg-server xorg-xinit alacritty pipewire-pulse wireplumber \
        networkmanager sudo python imagemagick ripgrep xorg-xset xprintidle >/dev/null
    visudo -c
}
aur_packages() {
    if ! pacman -Q yay >/dev/null 2>&1; then
        as_operator bash -c '
            set -euo pipefail
            directory=$(mktemp -d)
            trap '\''rm -rf -- "$directory"'\'' EXIT
            git clone https://aur.archlinux.org/yay.git "$directory/yay"
            cd "$directory/yay"
            makepkg --syncdeps --install --needed --noconfirm
        '
    fi
    local package
    # Per-package checkpoints let independent application failures continue.
    for package in $(manifest_packages "$HOST_PAYLOAD/packages/foreign.txt"); do
        run_stage "aur-$package" optional aur_one "$package"
    done
    # Parent phase must remain retryable until ALL canonical targets exist.
    local -a packages
    mapfile -t packages < <(manifest_packages "$HOST_PAYLOAD/packages/foreign.txt")
    pacman -Q "${packages[@]}" >/dev/null
}
aur_one() { as_operator yay -S --needed --noconfirm "$1"; pacman -Q "$1" >/dev/null; }

materialize_user() {
    local from=$1 to=$2 mode=${3:-0644}
    [[ ! -L $to ]] || fail "unexpected target symlink: $to"
    install -D -o asyraf -g asyraf -m "$mode" "$from" "$to"
    cmp -s "$from" "$to" || fail "payload proof failed: $to"
}
payloads() {
    install -d -o asyraf -g asyraf "$INSTALL_HOME/.config" "$INSTALL_HOME/.local" \
        "$INSTALL_HOME/.local/bin" "$INSTALL_HOME/bin" "$INSTALL_HOME/.config/systemd" "$INSTALL_HOME/.config/systemd/user" \
        "$INSTALL_HOME/.config/openbox" "$INSTALL_HOME/.config/alacritty" \
        "$INSTALL_HOME/.config/nvim" "$INSTALL_HOME/.config/touchegg"
    materialize_user "$HOST_PAYLOAD/bash/bashrc" "$INSTALL_HOME/.bashrc"
    materialize_user "$PORTABLE_PAYLOAD/bash/bash_profile" "$INSTALL_HOME/.bash_profile"
    materialize_user "$PORTABLE_PAYLOAD/openbox/xinitrc" "$INSTALL_HOME/.xinitrc"
    materialize_user "$PORTABLE_PAYLOAD/openbox/openbox-session-start" "$INSTALL_HOME/.local/bin/openbox-session-start" 0755
    materialize_user "$HOST_PAYLOAD/openbox/autostart" "$INSTALL_HOME/.config/openbox/autostart" 0755
    materialize_user "$HOST_PAYLOAD/openbox/rc.xml" "$INSTALL_HOME/.config/openbox/rc.xml"
    materialize_user "$PORTABLE_PAYLOAD/alacritty/alacritty.toml" "$INSTALL_HOME/.config/alacritty/alacritty.toml"
    local filename
    for filename in init.lua lazy-lock.json; do
        materialize_user "$PORTABLE_PAYLOAD/nvim/$filename" "$INSTALL_HOME/.config/nvim/$filename"
    done
    for filename in "$HOST_PAYLOAD"/bin/*; do
        local dest="$INSTALL_HOME/bin/${filename##*/}"
        case ${filename##*/} in ds|secure-launch) dest="$INSTALL_HOME/.local/bin/${filename##*/}" ;; esac
        materialize_user "$filename" "$dest" 0755
    done
    for filename in drive-sync.service drive-sync.timer; do
        materialize_user "$HOST_PAYLOAD/systemd/user/$filename" "$INSTALL_HOME/.config/systemd/user/$filename"
    done
    materialize_user "$HOST_PAYLOAD/gesture/touchegg.conf" "$INSTALL_HOME/.config/touchegg/touchegg.conf"
    install -Dm0755 "$HOST_PAYLOAD/libexec/arch-drive-sync" /usr/local/libexec/arch-drive-sync
    install -Dm0440 "$HOST_PAYLOAD/sudoers/arch-drive-sync" /etc/sudoers.d/arch-drive-sync
    visudo -c
    # Canonical black wallpaper referenced by autostart was formerly untracked
    # personal data. Generate black pixels locally; no Windows asset is copied.
    local wallpaper="$INSTALL_HOME/downloads/Telegram Desktop/Pure OLED Black.png"
    if [[ ! -f $wallpaper ]]; then
        as_operator mkdir -p "$(dirname "$wallpaper")"
        as_operator magick -size 1x1 xc:black "$wallpaper"
    fi
    as_operator systemctl --user daemon-reload
    as_operator systemctl --user disable drive-sync.timer || true
    as_operator systemctl --user enable --now pipewire.socket pipewire-pulse.socket wireplumber.service
    # Existing pilot refresh is proof-only and does not replay deployment gates.
    as_operator bash "$INSTALLER_REPO/pilot/local-workflow-scripts.sh" record-current
}
howdy_pam() {
    # No partial or unrecognized auth stack is silently accepted.
    if ! pacman -Q howdy-git >/dev/null 2>&1; then
        status_line howdy GAP 'AUR package absent; password authentication retained; retry optional packages'
        forget_stage howdy-pam
        return 0
    fi
    [[ -f /usr/lib/security/pam_howdy.so ]] || fail 'Howdy package installed without PAM module'
    # Validate the IR identity before binding the canonical /dev/video2 config.
    if [[ ! -c /dev/video2 ]] || ! udevadm info -q property -n /dev/video2 | rg -q '^ID_V4L_PRODUCT=.*IR'; then
        status_line howdy GAP 'canonical video2 IR identity not proven; PAM left on native password path'
        forget_stage howdy-pam
        return 0
    fi
    python3 "$INSTALLER_REPO/installer/pam.py" /etc/pam.d
    install -Dm0644 "$HOST_PAYLOAD/howdy/config.ini" /etc/howdy/config.ini
    install -Dm0644 "$HOST_PAYLOAD/pam/browser-auth" /etc/pam.d/browser-auth
    # Installed config proof cannot assert biometric or password behavior.
    status_line howdy GAP 'PAM/config installed; face enrollment and password-fallback test required'
}
bluetooth_policy() {
    python3 - <<'PY'
from pathlib import Path
import configparser
p = Path('/etc/bluetooth/main.conf')
c = configparser.ConfigParser(strict=False)
c.optionxform = str
if p.exists(): c.read(p)
if not c.has_section('Policy'): c.add_section('Policy')
for key in list(c['Policy']):
    if key.lower() == 'autoenable': c.remove_option('Policy', key)
c.set('Policy', 'AutoEnable', 'false')
with p.open('w') as f: c.write(f, space_around_delimiters=False)
PY
    systemctl enable --now bluetooth.service
    install -Dm0644 "$INSTALLER_REPO/installer/arch-blueprint-bluetooth-off.service" /etc/systemd/system/arch-blueprint-bluetooth-off.service
    systemctl daemon-reload
    systemctl enable arch-blueprint-bluetooth-off.service
    rfkill block bluetooth
    timeout 15 bluetoothctl power off || true
    systemctl is-active --quiet bluetooth.service
}
host_reconcile() {
    # Existing composition now exposes independent mode; strict modes unchanged.
    as_operator bash "$HOST_PAYLOAD/reconcile.sh" apply-independent
}
development() {
    as_operator bash "$INSTALLER_REPO/installer/development.sh"
}
providers() {
    local provider=$1 url
    case $provider in
        codex) url=https://chatgpt.com/codex/install.sh ;;
        claude) url=https://claude.ai/install.sh ;;
        *) fail 'unknown provider' ;;
    esac
    as_operator bash -c '
        set -euo pipefail
        payload=$(mktemp)
        trap '\''rm -f -- "$payload"'\'' EXIT
        curl -fLSs --connect-timeout 20 --max-time 180 "$1" -o "$payload"
        bash "$payload"
        "$2" --version
    ' _ "$url" "$provider"
}

restore_private() {
    [[ -t 0 ]] || fail 'private recovery requires a TTY'
    local label dest owner source
    while IFS='|' read -r label dest owner <&3; do
        printf 'Recover %s from its own Bitwarden note. Do not place secrets in this repository.\n' "$label"
        read -r -p 'Absolute path to an external recovered file (empty = skip): ' source
        [[ -n $source ]] || continue
        [[ $source == /* && -f $source && ! -L $source ]] || fail 'recovery input must be an absolute regular file'
        case $source in /opt/arch-blueprint/*|"$INSTALL_HOME/projects/arch/arch-blueprint/"*) fail 'secret input cannot be inside the repository' ;; esac
        install -d -m0700 -o "$owner" -g "$owner" "$(dirname "$dest")"
        install -m0600 -o "$owner" -g "$owner" "$source" "$dest"
        printf 'Restored %s; source remains external and must be secured by operator.\n' "$label"
    done 3<<EOF
root-rclone|/root/.config/rclone/rclone.conf|root
user-rclone|$INSTALL_HOME/.config/rclone/rclone.conf|asyraf
SSH-key|$INSTALL_HOME/.ssh/id_ed25519|asyraf
EOF
    if [[ -f $INSTALL_HOME/.ssh/id_ed25519 ]]; then
        run_stage ssh-recovery optional as_operator bash "$HOST_PAYLOAD/ssh-agent/reconcile.sh" setup
    fi
    if command -v howdy >/dev/null && [[ -f /etc/howdy/config.ini ]]; then
        local answer
        read -r -p 'Re-enroll face now with Howdy? [y/N]: ' answer
        if [[ $answer == y ]]; then howdy add --user asyraf; fi
    fi
    if [[ -f /root/.config/rclone/rclone.conf && -f $INSTALL_HOME/.config/rclone/rclone.conf && -f $INSTALL_HOME/.ssh/id_ed25519 ]]; then
        status_line private-inputs PASS 'three separate private files present; functional remote proof remains separate'
    else
        status_line private-inputs GAP 'one or more private files still absent; per-file verification follows'
    fi
}
private_recovery_gate() {
    local answer
    if [[ ! -t 0 ]]; then
        status_line private-recovery GAP 'interactive external recovery deferred; use --recover-private'
        return 0
    fi
    read -r -p 'Restore external private files/re-enroll face now? [y/N]: ' answer
    if [[ $answer == y ]]; then
        restore_private
    else
        status_line private-inputs GAP 'external recovery deferred explicitly; use --recover-private'
    fi
}
secure_boot() {
    local answer setup
    [[ -t 0 ]] || fail 'firmware enrollment requires a TTY'
    printf 'Firmware trust mutation on this marked target. Retain recovery media and firmware key-reset access.\n'
    read -r -p 'Type ENROLL to generate fresh keys, retain Microsoft trust and enroll firmware: ' answer
    [[ $answer == ENROLL ]] || fail 'Secure Boot enrollment not authorized'
    setup=$(od -An -tu1 -j4 -N1 /sys/firmware/efi/efivars/SetupMode-* | tr -d ' ')
    [[ $setup == 1 ]] || fail 'firmware not in Setup Mode. Enter firmware setup and clear/reset keys explicitly; installer will not force it'
    [[ -d /var/lib/sbctl/keys ]] || sbctl create-keys
    # Only an initrd phase with its own signed policy may unlock root via TPM.
    # Native ukify/mkinitcpio own regeneration; no installer signing daemon.
    if systemd-cryptenroll --help | rg -q -- '--tpm2-public-key-policyref='; then
        require_cmds ukify
        cat > /etc/kernel/uki.conf <<'EOF'
[UKI]
PCRBanks=sha256
[PCRSignature:initrd]
PCRPrivateKey=/etc/kernel/pcr-initrd.key
PCRPublicKey=/etc/kernel/pcr-initrd.pem
Phases=enter-initrd
PolicyRef=initrd
EOF
        if [[ ! -f /etc/kernel/pcr-initrd.key && ! -f /etc/kernel/pcr-initrd.pem ]]; then
            ukify genkey --config=/etc/kernel/uki.conf
            chmod 0600 /etc/kernel/pcr-initrd.key
            chmod 0644 /etc/kernel/pcr-initrd.pem
        fi
        [[ -s /etc/kernel/pcr-initrd.key && -s /etc/kernel/pcr-initrd.pem ]] || fail 'PCR key pair incomplete; preserve existing keys and repair explicitly'
        mkinitcpio -P
    else
        status_line luks-tpm GAP 'native initrd-specific signed policy unavailable; password boot retained; upgrade systemd/ukify before TPM enrollment'
    fi
    local artifact
    for artifact in /boot/EFI/Linux/arch-linux{,-lts}.efi /boot/EFI/systemd/systemd-bootx64.efi /boot/EFI/BOOT/BOOTX64.EFI; do
        [[ -s $artifact ]] || fail "boot artifact absent: $artifact"
        sbctl sign -s "$artifact"
    done
    sbctl verify
    sbctl enroll-keys --microsoft
    status_line secure-boot GAP 'signed/enrolled; enable Secure Boot in firmware and prove a reboot before TPM enrollment'
    printf 'Enable Secure Boot in firmware, reboot, then run --verify and --enroll-tpm. No firmware reboot forced here.\n'
}
enroll_tpm() {
    local enabled answer device="/dev/disk/by-uuid/$LUKS_UUID"
    [[ -t 0 ]] || fail 'LUKS TPM enrollment requires a TTY'
    enabled=$(od -An -tu1 -j4 -N1 /sys/firmware/efi/efivars/SecureBoot-* | tr -d ' ')
    [[ $enabled == 1 ]] || fail 'Secure Boot must be enabled and reboot-proven before TPM convenience'
    sbctl verify
    systemd-analyze has-tpm2 >/dev/null || fail 'TPM2 unavailable'
    systemd-cryptenroll --help | rg -q -- '--tpm2-public-key-policyref=' || fail 'native initrd-specific TPM policy unsupported; keep passphrase boot'
    [[ -f /etc/kernel/pcr-initrd.pem && -f /run/systemd/tpm2-pcr-signature.json ]] || fail 'signed initrd PCR policy absent from this boot; run --secure-boot and reboot its UKI before enrollment'
    printf 'Test the off-machine recovery passphrase; it is never removed.\n'
    cryptsetup open --test-passphrase "$device"
    read -r -p 'Type TPM to enroll auto-unlock bound to PCR7 + signed PCR11 initrd policy: ' answer
    [[ $answer == TPM ]] || fail 'TPM enrollment not authorized'
    if cryptsetup luksDump --dump-json-metadata "$device" | python3 -c 'import json,sys;sys.exit(not any(t.get("type")=="systemd-tpm2" for t in json.load(sys.stdin).get("tokens",{}).values()))'; then
        printf 'Existing TPM token retained.\n'
    else
        systemd-cryptenroll --tpm2-device=auto --tpm2-pcrs=7 \
            --tpm2-public-key=/etc/kernel/pcr-initrd.pem --tpm2-public-key-pcrs=11 \
            --tpm2-public-key-policyref=initrd "$device"
    fi
    status_line luks-tpm GAP 'enrollment present; auto-unlock and retained-passphrase boot proof required; native signed PCR policy owns kernel updates'
}

verify_target() {
    bash "$INSTALLER_REPO/installer/verify.sh" "$STATE_DIR"
}
target_main() {
    target_guard
    case $1 in
        --configure-target)
            run_stage base critical configure_base
            run_stage boot critical configure_boot
            ;;
        --verify) verify_target ;;
        --secure-boot) secure_boot ;;
        --enroll-tpm) enroll_tpm ;;
        --recover-private)
            network_ready
            restore_private
            forget_stage howdy-pam
            run_stage howdy-pam critical howdy_pam
            run_stage host optional host_reconcile
            verify_target
            ;;
        --resume-target|--retry-optional)
            [[ ! -d /run/archiso ]] || fail 'target continuation requires a real boot, not the ISO chroot'
            network_ready
            run_stage system-update critical pacman -Syu --noconfirm
            run_stage native optional native_packages
            run_stage aur optional aur_packages
            # Howdy package may have been missing on a prior completed pass.
            if [[ ! -f /etc/howdy/config.ini ]]; then forget_stage howdy-pam; fi
            run_stage desktop-dependencies critical desktop_dependencies
            run_stage payloads critical payloads
            run_stage howdy-pam critical howdy_pam
            run_stage bluetooth optional bluetooth_policy
            run_stage private-recovery optional private_recovery_gate
            run_stage host optional host_reconcile
            run_stage development optional development
            run_stage codex optional providers codex
            run_stage claude optional providers claude
            # A report containing GAP/FAILED does not become global GREEN.
            local result=0
            verify_target || result=$?
            printf 'automation finished; end-state proof is recorded in report.tsv\n' | atomic_write "$STATE_DIR/complete"
            systemctl disable arch-blueprint-resume.service
            printf 'Login on tty1 as asyraf, run startx, then bash /opt/arch-blueprint/install.sh --verify-session. Report: %s/report.tsv\n' "$STATE_DIR"
            return "$result"
            ;;
    esac
}
