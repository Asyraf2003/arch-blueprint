#!/usr/bin/env bash
# Postboot provisioning and read-only proof; runs as the operator, never as root.
set -Eeuo pipefail
umask 077
REPO=$(cd -- "$(dirname -- "$0")/../.." && pwd -P)
export PATH="$HOME/.local/bin:$HOME/bin:$PATH"
STATE=$HOME/.local/state/arch-blueprint-install
ROOT_STATE=/var/lib/arch-blueprint-install
mkdir -p "$STATE"
[[ $EUID -ne 0 && $USER == asyraf ]] || { echo 'POSTBOOT=REFUSED (login as asyraf)' >&2; exit 2; }
say() { printf '\n==> %s\n' "$*"; }
fail() { printf 'POSTBOOT=FAIL: %s\n' "$*" >&2; exit 1; }
done_step() { touch "$STATE/$1.done"; }
has_step() { [[ -f $STATE/$1.done ]]; }
require_network() {
    if getent hosts github.com >/dev/null 2>&1; then return 0; fi
    command -v nmcli >/dev/null 2>&1 || fail 'NetworkManager/nmcli missing'
    say 'Network not connected: interactive Wi-Fi recovery (password is requested securely)'
    sudo nmcli radio wifi on
    nmcli -f IN-USE,SSID,SIGNAL,SECURITY device wifi list --rescan yes || :
    local ssid
    read -r -p 'Wi-Fi SSID (blank to configure connection manually): ' ssid
    if [[ -n $ssid ]]; then
        nmcli --ask device wifi connect "$ssid" || fail 'Wi-Fi authentication failed; retry bash install resume'
    fi
    getent hosts github.com >/dev/null 2>&1 ||
        fail 'GitHub unreachable. Check nmcli connection, network and DNS, then resume'
}
packages() {
    has_step packages && return 0
    require_network
    if ! command -v yay >/dev/null 2>&1; then
        say 'Build yay from native AUR source as an unprivileged user'
        local src
        src=$(mktemp -d "$STATE/yay.XXXXXXXX")
        git clone --depth 1 https://aur.archlinux.org/yay.git "$src"
        (cd "$src" && makepkg -si --noconfirm)
        rm -rf -- "$src"
    fi
    mapfile -t FOREIGN < <(sed '/^[[:space:]]*#/d; /^[[:space:]]*$/d' "$REPO/desired/host/zenbook/packages/foreign.txt" | sed '/^yay$/d')
    if [[ -n ${FOREIGN[0]:-} ]]; then
        yay -S --needed --noconfirm -- "${FOREIGN[@]}"
    fi
    done_step packages
}
tpm_enroll() {
    has_step tpm && return 0
    say 'TPM2 LUKS auto-unlock enrollment (after first real encrypted boot)'
    secure_boot_active || fail 'Secure Boot is not active; enable it in UEFI, boot with LUKS password, then resume'
    local device
    device=$(sudo cryptsetup status cryptroot | awk '/^[[:space:]]*device:/ {print $2; exit}')
    [[ -b $device ]] || fail 'Cannot identify the active encrypted root partition'
    [[ $(sudo blkid -s TYPE -o value "$device") == crypto_LUKS ]] || fail 'Refusing non-LUKS TPM enrollment'
    printf 'The existing LUKS passphrase remains your offline recovery method.\n'
    local ok
    read -r -p 'Type TPM to enroll the current encrypted root for automatic unlock: ' ok
    [[ $ok == TPM ]] || fail 'TPM enrollment was not authorized'
    sudo systemd-cryptenroll --tpm2-device=auto --tpm2-pcrs=7 "$device"
    sudo cryptsetup luksDump "$device" | grep -q systemd-tpm2 || fail 'TPM token missing after enrollment'
    cat /proc/sys/kernel/random/boot_id > "$STATE/tpm-enrollment-boot-id"
    done_step tpm
    printf 'TPM_ENROLLED=PASS; reboot and prove automatic unlock before final READY.\n'
}
payloads() {
    has_step payloads && return 0
    say 'Materialize canonical workstation payloads'
    install -Dm0644 "$REPO/desired/portable/bash/bash_profile" "$HOME/.bash_profile.canonical"
    install -Dm0644 "$REPO/desired/host/zenbook/bash/bashrc" "$HOME/.bashrc"
    install -Dm0644 "$REPO/desired/portable/alacritty/alacritty.toml" "$HOME/.config/alacritty/alacritty.toml"
    install -Dm0644 "$REPO/desired/host/zenbook/openbox/rc.xml" "$HOME/.config/openbox/rc.xml"
    install -Dm0755 "$REPO/desired/host/zenbook/openbox/autostart" "$HOME/.config/openbox/autostart"
    install -Dm0755 "$REPO/desired/portable/openbox/openbox-session-start" "$HOME/.local/bin/openbox-session-start"
    install -Dm0644 "$REPO/desired/portable/openbox/xinitrc" "$HOME/.xinitrc"
    install -Dm0644 "$REPO/desired/host/zenbook/dunst/dunstrc" "$HOME/.config/dunst/dunstrc"
    install -Dm0644 "$REPO/desired/portable/nvim/init.lua" "$HOME/.config/nvim/init.lua"
    install -Dm0644 "$REPO/desired/portable/nvim/lazy-lock.json" "$HOME/.config/nvim/lazy-lock.json"
    mkdir -p "$HOME/bin"
    for src in "$REPO"/desired/host/zenbook/bin/*; do
        [[ -f $src ]] || continue
        install -m 0755 "$src" "$HOME/bin/$(basename "$src")"
    done
    say 'Reconcile packages, input devices and guest desktop separately'
    bash "$REPO/desired/host/zenbook/input/reconcile.sh" apply
    bash "$REPO/desired/host/zenbook/gesture/reconcile.sh" apply
    install -Dm0644 "$REPO/desired/host/zenbook/pam/browser-auth" "$STATE/browser-auth.candidate"
    sudo install -Dm0644 "$STATE/browser-auth.candidate" /etc/pam.d/browser-auth
    sudo install -Dm0644 "$REPO/desired/host/zenbook/howdy/config.ini" /etc/howdy/config.ini
    # Do not replace the package-owned sudo/login PAM stacks before face enrollment.
    sudo install -Dm0644 "$REPO/desired/host/zenbook/etc/X11/xorg.conf.d/30-touchpad.conf" /etc/X11/xorg.conf.d/30-touchpad.conf
    say 'Materialize Drive Sync with native systemd and sudo ownership'
    install -Dm0644 "$REPO/desired/host/zenbook/systemd/user/drive-sync.service" "$HOME/.config/systemd/user/drive-sync.service"
    install -Dm0644 "$REPO/desired/host/zenbook/systemd/user/drive-sync.timer" "$HOME/.config/systemd/user/drive-sync.timer"
    sudo install -Dm0755 "$REPO/desired/host/zenbook/libexec/arch-drive-sync" /usr/local/libexec/arch-drive-sync
    sudo install -Dm0440 "$REPO/desired/host/zenbook/sudoers/arch-drive-sync" /etc/sudoers.d/arch-drive-sync
    sudo visudo -cf /etc/sudoers.d/arch-drive-sync
    systemctl --user daemon-reload
    install -d "$HOME/.config/arch-blueprint"
    done_step payloads
}
guest_session() {
    has_step guest && return 0
    say 'Minimal guest GUI: no sudo, separate private home, Brave and Thunar launchers'
    sudo install -d -m 0700 -o guest -g guest /home/guest/.config/openbox
    sudo tee /home/guest/.xinitrc >/dev/null <<'INIT'
exec /usr/bin/openbox-session
INIT
    sudo tee /home/guest/.bash_profile >/dev/null <<'GUEST'
# Login at a TTY starts a minimal graphical session, never an administrator shell.
if [[ -z $DISPLAY && $(tty 2>/dev/null) == /dev/tty* ]]; then
    exec /usr/bin/startx
fi
GUEST
    sudo tee /home/guest/.config/openbox/rc.xml >/dev/null <<'XML'
<?xml version="1.0" encoding="UTF-8"?>
<openbox_config xmlns="http://openbox.org/3.4/rc">
  <keyboard>
    <keybind key="W-b"><action name="Execute"><command>brave</command></action></keybind>
    <keybind key="W-e"><action name="Execute"><command>thunar</command></action></keybind>
  </keyboard>
</openbox_config>
XML
    sudo tee /home/guest/.config/openbox/autostart >/dev/null <<'AUTOSTART'
brave >/dev/null 2>&1 &
thunar >/dev/null 2>&1 &
AUTOSTART
    if command -v xmllint >/dev/null 2>&1; then
        sudo xmllint --noout /home/guest/.config/openbox/rc.xml || fail 'Invalid guest Openbox XML'
    fi
    sudo chown guest:guest /home/guest/.xinitrc /home/guest/.bash_profile /home/guest/.config/openbox/*
    sudo chmod 0700 /home/guest
    sudo chmod 0644 /home/guest/.xinitrc /home/guest/.bash_profile /home/guest/.config/openbox/*
    sudo visudo -c
    done_step guest
}
howdy_setup() {
    has_step howdy && return 0
    say 'Enroll Howdy face biometrics and insert bounded native PAM rules'
    if ! has_step face; then
        printf 'Face enrollment opens the camera; password fallback must remain usable.\n'
        sudo howdy add
        done_step face
    fi
    # Preflight all PAM anchors before changing either package-owned file.
    # Keep a root-only recovery copy and change only the specific auth rule.
    sudo python3 - <<'PY'
import os, pathlib, re, shutil, tempfile
root = pathlib.Path("/var/lib/arch-blueprint-install/pam-backup")
root.mkdir(parents=True, exist_ok=True, mode=0o700)
specs = [
    (pathlib.Path("/etc/pam.d/sudo"), "system-auth"),
    (pathlib.Path("/etc/pam.d/login"), "system-local-login"),
]
changes = []
for path, included in specs:
    original = path.read_text()
    lines = original.splitlines(keepends=True)
    anchor = re.compile(r"^\s*auth\s+include\s+" + re.escape(included) + r"\s*$")
    where = [i for i, line in enumerate(lines) if anchor.fullmatch(line.rstrip("\n"))]
    if len(where) != 1:
        raise SystemExit(f"Refuse ambiguous PAM anchor: {path}")
    existing = [i for i, line in enumerate(lines) if re.search(r"^\s*auth\s+sufficient\s+pam_howdy\.so\s*$", line)]
    if existing:
        if len(existing) != 1 or existing[0] >= where[0]:
            raise SystemExit(f"Refuse unexpected pre-existing Howdy PAM position: {path}")
        continue
    if path.name == "login" and not any("pam_nologin.so" in x for x in lines[:where[0]]):
        raise SystemExit("Refuse login PAM change: missing pam_nologin gate")
    lines.insert(where[0], "auth        sufficient      pam_howdy.so\n")
    changes.append((path, original, "".join(lines)))
for path, original, replacement in changes:
    backup = root / (path.name + ".before-blueprint")
    if not backup.exists():
        shutil.copy2(path, backup)
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix=".blueprint-", delete=False) as tmp:
        os.fchmod(tmp.fileno(), path.stat().st_mode & 0o777)
        tmp.write(replacement.encode())
        tmp.flush()
        os.fsync(tmp.fileno())
        candidate = pathlib.Path(tmp.name)
    os.replace(candidate, path)
PY
    done_step howdy
}
database() {
    has_step database && return 0
    say 'Restore accepted localhost-only development database'
    bash "$REPO/scripts/setup-local-dev-db.sh" apply
    bash "$REPO/scripts/setup-local-dev-db.sh" verify
    done_step database
}
providers() {
    has_step providers && return 0
    say 'Restore NVM and the accepted Node default'
    if [[ ! -d $HOME/.nvm/.git ]]; then
        git clone https://github.com/nvm-sh/nvm.git "$HOME/.nvm"
        git -C "$HOME/.nvm" checkout --detach v0.40.7
    fi
    set +u
    # shellcheck source=/dev/null
    source "$HOME/.nvm/nvm.sh"
    set -u
    nvm install 24.20.0
    nvm alias default 24.20.0
    say 'Install AI coding providers through the documented official sources'
    if ! command -v codex >/dev/null 2>&1; then
        curl -fL --retry 2 --max-time 120 https://chatgpt.com/codex/install.sh -o "$STATE/codex-installer.sh"
        sh "$STATE/codex-installer.sh"
        rm -f "$STATE/codex-installer.sh"
    fi
    command -v codex >/dev/null || fail 'Official Codex installer did not expose codex'
    if ! codex login status >/dev/null 2>&1; then
        say 'Authenticate Codex (browser/device flow; never paste a token into Git)'
        codex login
    fi
    done_step providers
}
vault_setup() {
    has_step vault && return 0
    say 'Recover private Vaultwarden server (Asyraf2003/vault)'
    require_network
    if ! gh auth status -h github.com >/dev/null 2>&1; then
        say 'Authenticate GitHub for private recovery repositories'
        gh auth login --hostname github.com --git-protocol https --web
    fi
    gh auth setup-git
    local path=$HOME/projects/vault remote confirm
    if [[ ! -e $path ]]; then
        gh repo clone Asyraf2003/vault "$path"
    fi
    [[ -d $path/.git ]] || fail "Vault path exists but is not a Git checkout"
    remote=$(git -C "$path" remote get-url origin)
    case "$remote" in
        https://github.com/Asyraf2003/vault|https://github.com/Asyraf2003/vault.git|git@github.com:Asyraf2003/vault|git@github.com:Asyraf2003/vault.git) ;;
        *) fail 'Vault origin is not the approved private recovery repository' ;;
    esac
    [[ -f $path/scripts/bootstrap.sh ]] || fail "Vault bootstrap missing"
    bash -n "$path/scripts/bootstrap.sh" || fail "Vault bootstrap syntax invalid"
    echo 'Vault restore requires a USB age recovery key, its passphrase, and Tailscale login.'
    echo 'The OLD vault server must be OFF to prevent divergent password databases.'
    echo 'No existing Vaultwarden database or container may already be running here.'
    read -r -p "Type RESTORE_VAULT only if the old server is OFF and recovery USB is available: " confirm
    [[ $confirm == RESTORE_VAULT ]] || fail 'Vault recovery deferred; resume after recovery prerequisites are ready'
    bash "$path/scripts/bootstrap.sh"
    command -v vault >/dev/null 2>&1 || fail 'Vault bootstrap returned but vault command is missing'
    done_step vault
}
recover() {
    if [[ ! -f $HOME/.ssh/id_ed25519 ]]; then
        say 'Bitwarden recovery gate: restore SSH private key from secure note'
        printf 'Restore to ~/.ssh/id_ed25519 (mode 600); do not paste its contents into chat or Git.\n'
        read -r -p 'Press Enter after restoring (Ctrl+C to resume later): ' _
    fi
    [[ -s $HOME/.ssh/id_ed25519 ]] || fail 'SSH identity not restored'
    chmod 0600 "$HOME/.ssh/id_ed25519"
    bash "$REPO/desired/host/zenbook/ssh-agent/reconcile.sh" setup
    if [[ ! -s $HOME/.config/rclone/rclone.conf ]] || ! sudo test -s /root/.config/rclone/rclone.conf; then
        printf 'Restore BOTH distinct rclone configs from Bitwarden, separately, with 0600 permissions.\n'
        printf 'Paths: ~/.config/rclone/rclone.conf and /root/.config/rclone/rclone.conf (sudo).\n'
        read -r -p 'Press Enter after restoring (Ctrl+C to resume later): ' _
    fi
    [[ -s $HOME/.config/rclone/rclone.conf ]] || fail 'Operator rclone recovery not completed'
    sudo test -s /root/.config/rclone/rclone.conf || fail 'Root rclone recovery not completed'
    bash "$REPO/desired/host/zenbook/reconcile.sh" apply
    done_step recovery
}
github_projects() {
    has_step projects && return 0
    require_network
    if ! gh auth status >/dev/null 2>&1; then
        say 'Connect GitHub for private projects using the browser/device authorization flow'
        gh auth login --hostname github.com --git-protocol https --web
    fi
    gh auth setup-git
    local list=$HOME/.config/arch-blueprint/projects.list
    if [[ ! -f $list ]]; then
        printf '# One explicit owner/repository per line (no wildcards)\n' > "$list"
        printf 'Enter required project repositories (an empty list is NOT complete).\n'
        local entry
        while :; do
            read -r -p 'Project owner/repo (blank to finish): ' entry
            [[ -n $entry ]] || break
            printf '%s\n' "$entry" >> "$list"
        done
    fi
    local projects_seen=0
    while IFS= read -r entry; do
        [[ -z $entry || $entry == \#* ]] && continue
        projects_seen=$((projects_seen+1))
        [[ $entry =~ ^[a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+$ ]] || fail "Invalid projects.list entry: $entry"
        local name
        name=$(basename "$entry")
        if [[ ! -d $HOME/projects/$name/.git ]]; then
            gh repo clone "$entry" "$HOME/projects/$name"
        fi
    done < "$list"
    ((projects_seen>0)) || { printf 'PROJECTS=PENDING: add project repos to %s\n' "$list"; return 1; }
    # Secrets are restored only from explicit mappings, never guessed or crawled.
    local maps=$HOME/.config/arch-blueprint/private-recovery.tsv
    if [[ ! -f $maps ]]; then
        printf '# owner/repo<TAB>source/path<TAB>projects/target/.env\n' > "$maps"
        printf 'Exact private .env sources are not known. Add mappings, or explicitly declare NONE.\n'
        local answer
        read -r -p 'Type NONE if no private .env restoration is required: ' answer
        [[ $answer == NONE ]] || return 1
        touch "$STATE/no-private-env-confirmed"
    fi
    if [[ -f $maps ]]; then
        while IFS=$'\t' read -r source path dest; do
            [[ -z $source || $source == \#* ]] && continue
            [[ $source =~ ^[a-zA-Z0-9_.-]+/[a-zA-Z0-9_.-]+$ ]] || fail 'Invalid secret source repository'
            [[ $path != /* && $path != *..* && -n $path ]] || fail 'Invalid secret source path'
            [[ $dest == projects/* && $dest != *..* ]] || fail 'Secret destination must be a relative projects/ path'
            local output=$HOME/$dest tmp
            [[ ! -L $output ]] || fail 'Refusing symlink destination for secret'
            mkdir -p "$(dirname "$output")"
            tmp=$(mktemp "$STATE/private.XXXXXXXX")
            if ! gh api -H 'Accept: application/vnd.github.raw' "repos/$source/contents/$path" > "$tmp"; then
                rm -f "$tmp"
                fail "Private recovery failed: $source:$path"
            fi
            install -m 0600 "$tmp" "$output"
            rm -f "$tmp"
        done < "$maps"
    fi
    if ! grep -qvE '^[[:space:]]*(#|$)' "$maps" && [[ ! -f $STATE/no-private-env-confirmed ]]; then
        echo 'PRIVATE_ENV=PENDING (no mapping or NONE confirmation)'
        return 1
    fi
    local maintenance=$HOME/projects/arch-blueprint-main
    if [[ ! -e $maintenance ]]; then
        git -C "$REPO" fetch origin main
        if git -C "$REPO" show-ref --verify --quiet refs/heads/main; then
            git -C "$REPO" worktree add "$maintenance" main
        else
            git -C "$REPO" worktree add -b main "$maintenance" origin/main
        fi
    fi
    [[ -e $maintenance/.git ]] || fail 'Missing clean main maintenance worktree'
    done_step projects
}
install_resume() {
    [[ -f $STATE/pending ]] || fail 'No active first-boot installation'
    packages
    tpm_enroll
    payloads
    guest_session
    howdy_setup
    database
    providers
    vault_setup
    recover
    if ! github_projects; then
        printf 'PROJECTS=PENDING: edit projects.list and run bash install resume again.\n'
        return 1
    fi
    say 'Install finished phases; final runtime proof remains mandatory'
    install -m 0644 "$HOME/.bash_profile.canonical" "$HOME/.bash_profile"
    rm -f "$STATE/pending" "$HOME/.bash_profile.canonical"
    sudo sh -c "printf 'POSTBOOT\n' > '$ROOT_STATE/phase'"
    [[ -f /opt/arch-blueprint-install/install ]] && sudo rm -rf -- /opt/arch-blueprint-install
    printf 'PROVISIONING=PASS\nNEXT=startx, then bash install verify inside Alacritty\n'
}
secure_boot_active() {
    local p
    p=$(compgen -G '/sys/firmware/efi/efivars/SecureBoot-*' | head -n1 || :)
    [[ -n $p ]] || return 1
    [[ $(sudo od -An -tu1 -j4 -N1 "$p" | tr -d '[:space:]') == 1 ]]
}
bin_payloads_match() {
    local src
    for src in "$REPO"/desired/host/zenbook/bin/*; do
        [[ -f $src ]] || continue
        [[ -f "$HOME/bin/${src##*/}" ]] || return 1
        cmp -s "$src" "$HOME/bin/${src##*/}" || return 1
    done
}
tpm_reboot_observed() {
    [[ -f $STATE/tpm-enrollment-boot-id ]] || return 1
    local original current
    IFS= read -r original < "$STATE/tpm-enrollment-boot-id"
    IFS= read -r current < /proc/sys/kernel/random/boot_id
    [[ -n $original && -n $current && $original != "$current" ]]
}
manifest_ok() {
    local kind=$1 file pkg
    if [[ $kind == native ]]; then
        file=$REPO/desired/host/zenbook/packages/native.txt
    else
        file=$REPO/desired/host/zenbook/packages/foreign.txt
    fi
    while IFS= read -r pkg; do
        [[ -z $pkg || $pkg == \#* ]] && continue
        if [[ $kind == native ]]; then
            pacman -Qq -- "$pkg" >/dev/null 2>&1 || return 1
        else
            pacman -Qm -- "$pkg" >/dev/null 2>&1 || return 1
        fi
    done < "$file"
}
verify() {
    local fails=0 pending=0
    if [[ ${2:-} == --accept ]]; then
        [[ -n ${DISPLAY:-} ]] || fail 'Test inside your real startx/Openbox session'
        tpm_reboot_observed || fail 'Reboot after TPM enrollment before accepting final runtime proof'
        printf 'Verify the last boot unlocked LUKS automatically, without typing the recovery password.\n'
        local answer
        read -r -p 'Type AUTO if TPM unlocked LUKS without a password: ' answer
        [[ $answer == AUTO ]] || fail 'TPM auto-unlock not confirmed'
        printf 'Test Brave F11, audio/mic, touchpad/NumberPad, face/password, guest, keyboard and hardware.\n'
        read -r -p 'Type ACCEPT if every accepted behavior matches the previous PC: ' answer
        [[ $answer == ACCEPT ]] || fail 'Runtime behavior not accepted'
        touch "$STATE/ux-accepted"
    elif [[ $# -gt 1 ]]; then fail 'Usage: bash install verify [--accept]'; fi
    check() {
        local name=$1; shift
        if "$@" >/dev/null 2>&1; then printf '%s=PASS\n' "$name"
        else printf '%s=FAIL\n' "$name"; fails=$((fails+1)); fi
    }
    check 'ROOT_LUKS' sudo cryptsetup status cryptroot
    check 'SECURE_BOOT_ENABLED' secure_boot_active
    check 'TPM_ENROLLMENT' test -f "$STATE/tpm.done"
    check 'TPM_REBOOTED' tpm_reboot_observed
    check 'SIGNED_BOOT_ARTIFACTS' sudo sbctl verify
    check 'DIRECT_UKI' test -s /boot/EFI/Linux/arch-linux.efi
    check 'MAIN_ACCOUNT' test "$(id -u)" = 1000
    check 'SUDO' sudo -n true
    check 'NATIVE_MANIFEST' manifest_ok native
    check 'AUR_MANIFEST' manifest_ok foreign
    check 'BIN_PAYLOADS' bin_payloads_match
    check 'OPENBOX_RCXML' cmp "$REPO/desired/host/zenbook/openbox/rc.xml" "$HOME/.config/openbox/rc.xml"
    check 'OPENBOX_AUTOSTART' cmp "$REPO/desired/host/zenbook/openbox/autostart" "$HOME/.config/openbox/autostart"
    check 'SSH_IDENTITY' test -s "$HOME/.ssh/id_ed25519"
    check 'GITHUB_AUTH' gh auth status
    check 'CODEX_PROVIDER' command -v codex
    check 'CODEX_AUTH' codex login status
    check 'VAULT_RECOVERY' test -f "$STATE/vault.done"
    check 'VAULT_COMMAND' command -v vault
    check 'RCLONE_USER_CONFIG' test -s "$HOME/.config/rclone/rclone.conf"
    check 'RCLONE_ROOT_CONFIG' sudo test -s /root/.config/rclone/rclone.conf
    check 'DRIVE_SYNC_UNIT' test -s "$HOME/.config/systemd/user/drive-sync.service"
    check 'PROJECT_RECOVERY' test -f "$STATE/projects.done"
    check 'PAM_SUDO_HOWDY' grep -q pam_howdy.so /etc/pam.d/sudo
    check 'PAM_LOGIN_HOWDY' grep -q pam_howdy.so /etc/pam.d/login
    check 'HOST_RECONCILE' bash "$REPO/desired/host/zenbook/reconcile.sh" verify
    check 'DEV_DATABASE' bash "$REPO/scripts/setup-local-dev-db.sh" verify
    check 'GUEST_NOSUDO' bash -c '! id -nG guest | grep -Eq "(^| )wheel( |$)"'
    if [[ -n ${DISPLAY:-} ]] && pgrep -u "$USER" -x openbox >/dev/null; then
        printf 'GRAPHICAL_SESSION=PASS\n'
    else
        printf 'GRAPHICAL_SESSION=PENDING (run within startx/Openbox)\n'
        pending=$((pending+1))
    fi
    if [[ -f $STATE/ux-accepted ]]; then
        printf 'HARDWARE_BEHAVIOR=OPERATOR_ACCEPTED\n'
    else
        printf 'HARDWARE_BEHAVIOR=REQUIRES_OPERATOR_ACCEPTANCE\n'
        pending=$((pending+1))
    fi
    printf 'REPORT_FAIL=%s\nREPORT_PENDING=%s\n' "$fails" "$pending"
    if ((fails==0 && pending==0)); then
        printf 'Welcome %s to Arch Linux\n' "$USER"
    else
        printf 'ARCH_BLUEPRINT=NOT_YET_100_PERCENT_VERIFIED\n'
    fi
    ((fails==0 && pending==0))
}
case ${1:-} in
    resume) install_resume ;;
    verify)
        # Save evidence-only report, never dump raw secret material.
        set +e
        verify "$@" 2>&1 | tee "$STATE/installation-report.txt"
        rc=${PIPESTATUS[0]}
        set -e
        chmod 0600 "$STATE/installation-report.txt"
        printf 'REPORT_FILE=%s\n' "$STATE/installation-report.txt"
        exit "$rc"
        ;;
    *) echo 'Usage: bash install [resume|verify]' >&2; exit 64 ;;
esac
