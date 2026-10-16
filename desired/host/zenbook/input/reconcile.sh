#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd -P)
REPO_ROOT=$(cd -- "$SCRIPT_DIR/../../../.." && pwd -P)
POLICY="$SCRIPT_DIR/numberpad-policy.conf"
TOUCHPAD_CANONICAL="$REPO_ROOT/desired/host/zenbook/etc/X11/xorg.conf.d/30-touchpad.conf"
PATCH_FILE="$SCRIPT_DIR/numberpad-v7.2.3.patch"
SERVICE_CANONICAL="$SCRIPT_DIR/asus-numberpad-driver@.service"
TOUCHPAD_LIVE="/etc/X11/xorg.conf.d/30-touchpad.conf"
INSTALL_DIR="/usr/share/asus-numberpad-driver"
CONFIG_FILE="$INSTALL_DIR/numberpad_dev"
UPSTREAM_MARKER="$INSTALL_DIR/.arch-blueprint-upstream-commit"
SERVICE_NAME="asus_numberpad_driver@$USER.service"
SERVICE_LIVE="$HOME/.config/systemd/user/asus_numberpad_driver@.service"
OPENBOX_CANONICAL="$REPO_ROOT/desired/host/zenbook/openbox/autostart"
OPENBOX_LIVE="$HOME/.config/openbox/autostart"
EMOJI_THEME_CANONICAL="$SCRIPT_DIR/../rofi/emoji-grid.rasi"
EMOJI_THEME_LIVE="${XDG_CONFIG_HOME:-$HOME/.config}/rofi/emoji-grid.rasi"
UPSTREAM_DIR=""

# shellcheck source=/dev/null
source "$POLICY"

cleanup() {
    [[ -z "$UPSTREAM_DIR" ]] || rm -rf -- "$UPSTREAM_DIR"
}
trap cleanup EXIT

fail() {
    printf 'ERROR: %s\n' "$*" >&2
    exit 1
}

require_cmds() {
    local cmd
    for cmd in awk cmp dbus-update-activation-environment getent git grep install modprobe pacman patch python3 sed sudo systemctl udevadm; do
        command -v "$cmd" >/dev/null 2>&1 || fail "required command missing: $cmd"
    done
}

assert_target_host() {
    local product block
    product=$(cat /sys/class/dmi/id/product_name 2>/dev/null || true)
    [[ "$product" == *"$MODEL_SUFFIX"* ]] || fail "refusing non-$MODEL_SUFFIX host: ${product:-UNKNOWN}"

    block=$(awk -v RS='' -v name="$TOUCHPAD_NAME" '$0 ~ name {print; exit}' /proc/bus/input/devices)
    [[ -n "$block" ]] || fail "expected touchpad not found: $TOUCHPAD_NAME"
    grep -Fq "$TOUCHPAD_SYSFS_TOKEN" <<<"$block" || fail "touchpad is not on expected path: $TOUCHPAD_SYSFS_TOKEN"
}

ensure_dependencies() {
    local -a deps missing
    deps=(
        ibus libevdev curl xorg-xinput i2c-tools python python-virtualenv
        libxml2 libxkbcommon gcc pkgconf libxcb python-systemd git
    )
    mapfile -t missing < <(pacman -T "${deps[@]}" 2>/dev/null || true)
    if ((${#missing[@]})); then
        printf 'Installing NumberPad-only dependencies as dependencies: %s\n' "${missing[*]}"
        sudo pacman --noconfirm --needed --asdeps -S "${missing[@]}"
    fi
}

ensure_groups_and_devices() {
    local group current_groups uinput_kernel uinput_subsystem i2c_subsystem

    for group in input i2c uinput numberpad; do
        if ! getent group "$group" >/dev/null; then
            sudo groupadd --system "$group"
        fi
    done
    sudo usermod -a -G i2c,input,uinput,numberpad "$USER"

    sudo modprobe uinput
    sudo modprobe i2c-dev

    uinput_kernel=$(udevadm info --attribute-walk --name=/dev/uinput | awk -F '==' '/KERNEL==/ {gsub(/"/,"",$2); print $2; exit}')
    uinput_subsystem=$(udevadm info --attribute-walk --name=/dev/uinput | awk -F '==' '/SUBSYSTEM==/ {gsub(/"/,"",$2); print $2; exit}')
    i2c_subsystem=$(udevadm info --attribute-walk --name="/dev/i2c-$I2C_BUS" | awk -F '==' '/SUBSYSTEM==/ {gsub(/"/,"",$2); print $2; exit}')

    [[ -n "$uinput_kernel" && -n "$uinput_subsystem" && -n "$i2c_subsystem" ]] || fail "udev device metadata detection failed"

    printf '%s\n' 'uinput' | sudo tee /etc/modules-load.d/uinput-asus-numberpad-driver.conf >/dev/null
    printf '%s\n' 'i2c-dev' | sudo tee /etc/modules-load.d/i2c-dev-asus-numberpad-driver.conf >/dev/null

    printf 'SUBSYSTEM=="%s", KERNEL=="%s", OPTIONS+="static_node=uinput", GROUP="uinput", MODE="0660"\n' \
        "$uinput_subsystem" "$uinput_kernel" \
        | sudo tee /usr/lib/udev/rules.d/99-asus-numberpad-driver-uinput.rules >/dev/null
    printf 'ACTION!="remove", KERNEL=="i2c-[0-9]*", SUBSYSTEM=="%s", TAG+="uaccess", GROUP="i2c", MODE="0660"\n' \
        "$i2c_subsystem" \
        | sudo tee /usr/lib/udev/rules.d/99-asus-numberpad-driver-i2c-dev.rules >/dev/null

    sudo udevadm control --reload-rules
    sudo udevadm trigger --sysname-match=uinput
    sudo udevadm trigger --attr-match=subsystem=i2c-dev

    current_groups=" $(id -nG) "
    if [[ "$current_groups" != *" input "* || "$current_groups" != *" i2c "* || \
          "$current_groups" != *" uinput "* || "$current_groups" != *" numberpad "* ]]; then
        echo 'SESSION_RELOGIN_REQUIRED=1'
    else
        echo 'SESSION_RELOGIN_REQUIRED=0'
    fi
}

checkout_upstream() {
    [[ -n "$UPSTREAM_DIR" ]] && return 0
    UPSTREAM_DIR=$(mktemp -d)
    git clone --quiet --depth 1 --branch "$UPSTREAM_TAG" "$UPSTREAM_REPO" "$UPSTREAM_DIR"
    local head
    head=$(git -C "$UPSTREAM_DIR" rev-parse HEAD)
    [[ "$head" == "$UPSTREAM_COMMIT" ]] || fail "upstream tag moved: expected $UPSTREAM_COMMIT got $head"
}

has_canonical_patch() {
    [[ -f "$INSTALL_DIR/numberpad.py" ]] || return 1
    grep -Fq 'Arch blueprint UX: one tap toggles min/max brightness while active.' "$INSTALL_DIR/numberpad.py" \
        && grep -Fq 'Arch blueprint UX: when already active, one tap turns NumberPad off.' "$INSTALL_DIR/numberpad.py"
}

ensure_driver_source() {
    if has_canonical_patch; then
        printf '%s\n' "$UPSTREAM_COMMIT" | sudo tee "$UPSTREAM_MARKER" >/dev/null
        return 0
    fi

    local marker=""
    [[ -f "$UPSTREAM_MARKER" ]] && marker=$(cat "$UPSTREAM_MARKER")
    if [[ ! -f "$INSTALL_DIR/numberpad.py" || "$marker" != "$UPSTREAM_COMMIT" ]]; then
        checkout_upstream
        sudo install -d -m 0755 "$INSTALL_DIR" "$INSTALL_DIR/layouts"
        sudo install -m 0755 "$UPSTREAM_DIR/numberpad.py" "$INSTALL_DIR/numberpad.py"
        sudo find "$INSTALL_DIR/layouts" -maxdepth 1 -type f -name '*.py' -delete
        sudo install -m 0644 "$UPSTREAM_DIR"/layouts/*.py "$INSTALL_DIR/layouts/"
        printf '%s\n' "$UPSTREAM_COMMIT" | sudo tee "$UPSTREAM_MARKER" >/dev/null
    fi
}

venv_healthy() {
    [[ -x "$INSTALL_DIR/.env/bin/python3" ]] || return 1
    "$INSTALL_DIR/.env/bin/python3" - <<'PY' >/dev/null 2>&1
import Xlib, xcffib, numpy, libevdev, pyinotify, xkbcommon, periphery
PY
}

ensure_venv() {
    venv_healthy && return 0
    checkout_upstream

    sudo rm -rf -- "$INSTALL_DIR/.env"
    sudo python3 -m venv --system-site-packages "$INSTALL_DIR/.env"
    sudo "$INSTALL_DIR/.env/bin/pip" install --quiet --upgrade pip setuptools
    sudo "$INSTALL_DIR/.env/bin/pip" install --quiet -r "$UPSTREAM_DIR/requirements.txt"
    sudo "$INSTALL_DIR/.env/bin/pip" install --quiet -r "$UPSTREAM_DIR/requirements.x11.txt"
    venv_healthy || fail "NumberPad virtualenv failed import proof"
}

apply_patch() {
    if sudo patch --dry-run --batch --reverse -p1 -d "$INSTALL_DIR" < "$PATCH_FILE" >/dev/null 2>&1; then
        return 0
    fi
    sudo patch --dry-run --batch --forward -p1 -d "$INSTALL_DIR" < "$PATCH_FILE" >/dev/null \
        || fail "installed numberpad.py is neither canonical-patched nor patchable from pinned v7.2.3"
    sudo patch --batch --forward -p1 -d "$INSTALL_DIR" < "$PATCH_FILE" >/dev/null
    sudo "$INSTALL_DIR/.env/bin/python3" -m py_compile "$INSTALL_DIR/numberpad.py"
}

ensure_numberpad_config() {
    sudo install -d -m 0755 "$INSTALL_DIR"
    if [[ ! -f "$CONFIG_FILE" ]]; then
        printf '[main]\n' | sudo tee "$CONFIG_FILE" >/dev/null
    fi
    sudo chown "$USER:$(id -gn)" "$CONFIG_FILE"
    chmod 0644 "$CONFIG_FILE"

    python3 - "$CONFIG_FILE" "$ACTIVATION_TIME" <<'PY'
import configparser
import sys
from pathlib import Path

path = Path(sys.argv[1])
activation = sys.argv[2]
cfg = configparser.ConfigParser()
cfg.read(path)
if not cfg.has_section("main"):
    cfg.add_section("main")
cfg.set("main", "activation_time", activation)
cfg.set("main", "top_left_icon_brightness_func_max_min_only", "1")
with path.open("w") as fh:
    cfg.write(fh)
PY
}

ensure_touchpad_rule() {
    sudo install -Dm644 "$TOUCHPAD_CANONICAL" "$TOUCHPAD_LIVE"
}

ensure_emoji_theme() {
    [[ -f "$EMOJI_THEME_CANONICAL" ]] || fail "canonical emoji theme missing"
    [[ ! -L "$EMOJI_THEME_LIVE" ]] || fail "emoji theme target is a symlink"
    install -Dm644 "$EMOJI_THEME_CANONICAL" "$EMOJI_THEME_LIVE"
}

ensure_openbox_lifecycle() {
    [[ -f "$OPENBOX_CANONICAL" ]] || fail "canonical Openbox autostart missing"
    [[ -f "$OPENBOX_LIVE" ]] || fail "live Openbox autostart missing"

    python3 - "$OPENBOX_CANONICAL" "$OPENBOX_LIVE" <<'PY'
from pathlib import Path
import re
import sys

canonical = Path(sys.argv[1]).read_text()
live_path = Path(sys.argv[2])
live = live_path.read_text()
start = "# BEGIN arch-blueprint Zenbook NumberPad lifecycle"
end = "# END arch-blueprint Zenbook NumberPad lifecycle"
match = re.search(re.escape(start) + r".*?" + re.escape(end), canonical, re.S)
if not match:
    raise SystemExit("canonical NumberPad lifecycle block missing")
block = match.group(0)

live = re.sub(re.escape(start) + r".*?" + re.escape(end) + r"\n?", "", live, flags=re.S)
live = live.replace("dbus-update-activation-environment --systemd --all &",
                    "dbus-update-activation-environment --systemd --all", 1)
anchor = "dbus-update-activation-environment --systemd --all\n"
if anchor in live:
    live = live.replace(anchor, anchor + block + "\n", 1)
else:
    live = block + "\n" + live
live_path.write_text(live)
PY
}

ensure_service_lifecycle() {
    install -Dm644 "$SERVICE_CANONICAL" "$SERVICE_LIVE"
    rm -f -- "$HOME/.config/systemd/user/default.target.wants/$SERVICE_NAME"
    systemctl --user daemon-reload

    # The installed account membership is persistent immediately, but the current
    # login session only receives new supplementary groups after a full relogin.
    local current_groups=" $(id -nG) "
    if [[ -n "${DISPLAY:-}" && "$current_groups" == *" input "* && "$current_groups" == *" i2c "* \
          && "$current_groups" == *" uinput "* && "$current_groups" == *" numberpad "* ]]; then
        dbus-update-activation-environment --systemd --all >/dev/null 2>&1 || true
        systemctl --user reset-failed "$SERVICE_NAME" >/dev/null 2>&1 || true
        systemctl --user restart "$SERVICE_NAME"
    fi
}

apply() {
    require_cmds
    assert_target_host
    systemctl --user stop "$SERVICE_NAME" >/dev/null 2>&1 || true
    ensure_dependencies
    ensure_groups_and_devices
    ensure_driver_source
    ensure_venv
    apply_patch
    ensure_numberpad_config
    ensure_touchpad_rule
    ensure_emoji_theme
    ensure_openbox_lifecycle
    ensure_service_lifecycle
    echo 'ZENBOOK_INPUT_APPLY=PASS'
}

verify() {
    require_cmds
    assert_target_host

    cmp -s "$TOUCHPAD_CANONICAL" "$TOUCHPAD_LIVE" || fail "touchpad rule drift"
    [[ ! -L "$EMOJI_THEME_LIVE" ]] && cmp -s "$EMOJI_THEME_CANONICAL" "$EMOJI_THEME_LIVE" \
        || fail "emoji theme missing/drifted"
    [[ -f "$INSTALL_DIR/numberpad.py" ]] || fail "NumberPad driver missing"
    sudo patch --dry-run --batch --reverse -p1 -d "$INSTALL_DIR" < "$PATCH_FILE" >/dev/null 2>&1 \
        || fail "canonical NumberPad UX patch missing/drifted"
    venv_healthy || fail "NumberPad virtualenv unhealthy"
    grep -Eq '^activation_time[[:space:]]*=[[:space:]]*0\.5[[:space:]]*$' "$CONFIG_FILE" \
        || fail "activation_time drift"
    grep -Eq '^top_left_icon_brightness_func_max_min_only[[:space:]]*=[[:space:]]*1[[:space:]]*$' "$CONFIG_FILE" \
        || fail "brightness mode drift"
    cmp -s "$SERVICE_CANONICAL" "$SERVICE_LIVE" || fail "NumberPad service unit drift"
    [[ ! -e "$HOME/.config/systemd/user/default.target.wants/$SERVICE_NAME" ]] \
        || fail "NumberPad service must not start from default.target"
    grep -Fq '# BEGIN arch-blueprint Zenbook NumberPad lifecycle' "$OPENBOX_LIVE" \
        || fail "Openbox NumberPad lifecycle trigger missing"
    grep -Fxq 'dbus-update-activation-environment --systemd --all' "$OPENBOX_LIVE" \
        || fail "Openbox systemd environment import is not synchronous"

    local account_groups current_groups group
    account_groups=" $(id -nG "$USER") "
    for group in input i2c uinput numberpad; do
        [[ "$account_groups" == *" $group "* ]] || fail "account missing group: $group"
    done

    current_groups=" $(id -nG) "
    if [[ -n "${DISPLAY:-}" && "$current_groups" == *" input "* && "$current_groups" == *" i2c "* \
          && "$current_groups" == *" uinput "* && "$current_groups" == *" numberpad "* ]]; then
        systemctl --user is-active --quiet "$SERVICE_NAME" || fail "NumberPad service not active in X11 session"
        echo 'NUMPAD_RUNTIME_SERVICE=PASS'
    else
        echo 'NUMPAD_RUNTIME_SERVICE=DEFERRED_UNTIL_X11_RELOGIN'
    fi

    echo 'ZENBOOK_INPUT_RECONCILE=PASS'
}

usage() {
    cat <<'USAGE'
Usage:
  bash desired/host/zenbook/input/reconcile.sh apply
  bash desired/host/zenbook/input/reconcile.sh verify

apply:
  Reconcile the exact UM3406GA touchpad/NumberPad baseline. Missing source-managed
  NumberPad files are restored from pinned upstream v7.2.3, the canonical UX patch
  is applied, config/groups/udev/service state is restored, and runtime is restarted
  when the current login session already owns the required supplementary groups.

verify:
  Read-only proof of canonical persistent state plus runtime service proof when an
  eligible X11 session is active.
USAGE
}

case ${1:-} in
    apply) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; apply ;;
    verify) [[ $# -eq 1 ]] || { usage >&2; exit 64; }; verify ;;
    *) usage >&2; exit 64 ;;
esac
