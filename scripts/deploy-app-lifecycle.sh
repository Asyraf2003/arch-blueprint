#!/usr/bin/env bash
# deploy-app-lifecycle.sh — Deploy on-demand GUI app lifecycle to live system.
#
# Preserves Blueprint's canonical symlink structure in ~/bin and ~/.local/bin,
# deploys user config/service overrides, configures Traycer Host to 'linked'
# (no autostart, no auto-revive), updates shared Openbox startup, reloads
# systemd/Openbox, and saves a full rollback snapshot.
#
# Usage:
#   bash scripts/deploy-app-lifecycle.sh [--dry-run] [--rollback]
set -euo pipefail

REPO="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
STATE_ROOT="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/app-lifecycle-deploy"
DRY_RUN=0
DO_ROLLBACK=0

for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --rollback) DO_ROLLBACK=1 ;;
    -h|--help)
      echo "Usage: bash scripts/deploy-app-lifecycle.sh [--dry-run] [--rollback]"
      exit 0
      ;;
  esac
done

PASS=0; FAIL=0
pass() { printf '[PASS] %s\n' "$*"; PASS=$((PASS + 1)); }
fail() { printf '[FAIL] %s\n' "$*" >&2; FAIL=$((FAIL + 1)); }
info() { printf '[INFO] %s\n' "$*"; }

# Files deployed as regular files under $HOME (relative to $HOME)
CONFIG_FILES=(
  "desired/host/zenbook/home/.config/systemd/user/ai.traycer.host.service|.config/systemd/user/ai.traycer.host.service|644"
  "desired/host/zenbook/home/.config/systemd/user/ai.traycer.host.service.d/on-demand.conf|.config/systemd/user/ai.traycer.host.service.d/on-demand.conf|644"
  "desired/host/zenbook/home/.local/share/applications/traycer.desktop|.local/share/applications/traycer.desktop|644"
  "desired/host/zenbook/home/.local/share/applications/com.anthropic.Claude.desktop|.local/share/applications/com.anthropic.Claude.desktop|644"
  "desired/host/zenbook/home/.config/rofi/config.rasi|.config/rofi/config.rasi|644"
  "desired/host/zenbook/home/.config/autostart/remmina-applet.desktop|.config/autostart/remmina-applet.desktop|644"
  "desired/host/zenbook/home/.config/autostart/blueman.desktop|.config/autostart/blueman.desktop|644"
  "desired/host/zenbook/home/.config/autostart/print-applet.desktop|.config/autostart/print-applet.desktop|644"
  "desired/host/zenbook/home/.config/autostart/geoclue-demo-agent.desktop|.config/autostart/geoclue-demo-agent.desktop|644"
  "desired/host/zenbook/home/.config/autostart/touchegg.desktop|.config/autostart/touchegg.desktop|644"
)

# Scripts symlinked into ~/bin or ~/.local/bin matching manage.py maps()
BIN_LINKS=(
  "desired/host/zenbook/bin/app-lifecycle|bin/app-lifecycle"
  "desired/host/zenbook/bin/ram-audit|bin/ram-audit"
  "desired/host/zenbook/bin/zenbook-shortcut|bin/zenbook-shortcut"
  "desired/host/zenbook/bin/ai-launcher|bin/ai-launcher"
  "desired/host/zenbook/bin/copilot-mode-watch|bin/copilot-mode-watch"
  "desired/host/zenbook/bin/secure-launch|.local/bin/secure-launch"
  "desired/host/zenbook/openbox/rc.xml|.config/openbox/rc.xml"
)

SHARED_SRC="$REPO/desired/host/zenbook/openbox/autostart-shared"
SHARED_DST="/usr/local/libexec/arch-blueprint-openbox-shared"

# --- Rollback ---
if [[ $DO_ROLLBACK -eq 1 ]]; then
  latest="$(ls -1dt "$STATE_ROOT"/rollback-* 2>/dev/null | head -1 || true)"
  if [[ -z "$latest" ]]; then
    echo "ERROR: no rollback snapshot found in $STATE_ROOT" >&2
    exit 1
  fi
  info "Rolling back from $latest"
  while IFS=$'\t' read -r kind dest_rel meta; do
    dest="$HOME/$dest_rel"
    if [[ "$kind" == symlink ]]; then
      ln -sfn -- "$meta" "$dest"
      echo "RESTORED_LINK: $dest -> $meta"
    elif [[ "$kind" == file ]]; then
      snap="$latest/$meta"
      if [[ -f "$snap" ]]; then
        cp -f -- "$snap" "$dest"
        echo "RESTORED_FILE: $dest"
      fi
    elif [[ "$kind" == absent ]]; then
      rm -f -- "$dest"
      echo "REMOVED_NEW: $dest"
    fi
  done < "$latest/manifest.tsv"

  if [[ -f "$latest/shared-startup.before" ]]; then
    sudo -n /usr/bin/install -Dm0755 "$latest/shared-startup.before" "$SHARED_DST"
    echo "RESTORED_SYSTEM: $SHARED_DST"
  fi
  if [[ -f "$latest/traycer-lifecycle.before" ]]; then
    mode=$(cat "$latest/traycer-lifecycle.before")
    if [[ -n "$mode" && -x "$HOME/.traycer/cli/bin/traycer" ]]; then
      "$HOME/.traycer/cli/bin/traycer" host lifecycle set "$mode" >/dev/null 2>&1 || true
    fi
  fi
  if [[ -f "$latest/traycer-was-enabled" ]]; then
    systemctl --user enable ai.traycer.host.service 2>/dev/null || true
    systemctl --user start ai.traycer.host.service 2>/dev/null || true
  else
    systemctl --user disable ai.traycer.host.service 2>/dev/null || true
  fi
  systemctl --user daemon-reload 2>/dev/null || true
  openbox --reconfigure 2>/dev/null || true
  echo "ROLLBACK_COMPLETE"
  exit 0
fi

if [[ $DRY_RUN -eq 1 ]]; then
  info "DRY RUN — no changes will be made"
  for entry in "${BIN_LINKS[@]}"; do
    IFS='|' read -r src_rel dst_rel <<< "$entry"
    echo "  would link: $HOME/$dst_rel -> $REPO/$src_rel"
  done
  for entry in "${CONFIG_FILES[@]}"; do
    IFS='|' read -r src_rel dst_rel mode <<< "$entry"
    echo "  would install ($mode): $REPO/$src_rel -> $HOME/$dst_rel"
  done
  echo "  would install (755): $SHARED_SRC -> $SHARED_DST"
  exit 0
fi

# --- Snapshot rollback ---
ROLLBACK_DIR="$STATE_ROOT/rollback-$(date +%Y%m%d-%H%M%S)"
mkdir -p -m 0700 -- "$ROLLBACK_DIR"
info "Rollback snapshot: $ROLLBACK_DIR"
printf '' > "$ROLLBACK_DIR/manifest.tsv"

if systemctl --user is-enabled --quiet ai.traycer.host.service 2>/dev/null; then
  touch "$ROLLBACK_DIR/traycer-was-enabled"
fi
if [[ -f "$HOME/.traycer/host/lifecycle-policy.json" ]]; then
  python3 -c "import json; print(json.load(open('$HOME/.traycer/host/lifecycle-policy.json')).get('mode','background'))" \
    > "$ROLLBACK_DIR/traycer-lifecycle.before" 2>/dev/null || true
else
  echo "background" > "$ROLLBACK_DIR/traycer-lifecycle.before"
fi
if [[ -f "$SHARED_DST" ]]; then
  cp -f -- "$SHARED_DST" "$ROLLBACK_DIR/shared-startup.before"
fi

snapshot_dest() {
  local dst_rel=$1
  local dest="$HOME/$dst_rel"
  if [[ -L "$dest" ]]; then
    printf 'symlink\t%s\t%s\n' "$dst_rel" "$(readlink -- "$dest")" >> "$ROLLBACK_DIR/manifest.tsv"
  elif [[ -f "$dest" ]]; then
    local snap_name
    snap_name="$(printf '%s' "$dst_rel" | tr '/' '_')"
    cp -f -- "$dest" "$ROLLBACK_DIR/$snap_name"
    printf 'file\t%s\t%s\n' "$dst_rel" "$snap_name" >> "$ROLLBACK_DIR/manifest.tsv"
  else
    printf 'absent\t%s\t-\n' "$dst_rel" >> "$ROLLBACK_DIR/manifest.tsv"
  fi
}

# --- Validate canonical scripts ---
chmod 0755 "$REPO/desired/host/zenbook/bin/app-lifecycle" "$REPO/desired/host/zenbook/bin/ram-audit"
for entry in "${BIN_LINKS[@]}"; do
  IFS='|' read -r src_rel dst_rel <<< "$entry"
  src="$REPO/$src_rel"
  [[ -f "$src" ]] || { fail "MISSING canonical: $src"; continue; }
  if [[ "$src" == *.xml ]]; then
    xmllint --noout "$src" || { fail "XML_ERROR: $src"; continue; }
  elif head -1 "$src" | grep -q 'python'; then
    python3 -c "import ast; ast.parse(open('$src').read())" || { fail "PYTHON_SYNTAX_ERROR: $src"; continue; }
  elif head -1 "$src" | grep -qE 'bash|/sh'; then
    bash -n "$src" || { fail "BASH_SYNTAX_ERROR: $src"; continue; }
  fi
  snapshot_dest "$dst_rel"
  dest="$HOME/$dst_rel"
  mkdir -p -- "$(dirname -- "$dest")"
  ln -sfn -- "$src" "$dest"
  pass "linked: $dst_rel -> $src_rel"
done

for entry in "${CONFIG_FILES[@]}"; do
  IFS='|' read -r src_rel dst_rel mode <<< "$entry"
  src="$REPO/$src_rel"
  [[ -f "$src" ]] || { fail "MISSING canonical: $src"; continue; }
  snapshot_dest "$dst_rel"
  dest="$HOME/$dst_rel"
  mkdir -p -- "$(dirname -- "$dest")"
  tmp="$(mktemp -p "$(dirname -- "$dest")")"
  cp -f -- "$src" "$tmp"
  chmod "$mode" -- "$tmp"
  mv -fT -- "$tmp" "$dest"
  pass "deployed: $dst_rel (mode=$mode)"
done

# --- Shared Openbox startup (remove thunar --daemon autostart) ---
if sudo -n /usr/bin/install -Dm0755 "$SHARED_SRC" "$SHARED_DST"; then
  pass "deployed system shared startup: $SHARED_DST"
else
  fail "failed to deploy $SHARED_DST"
fi

# --- Traycer Host lifecycle + autostart disable ---
info "Configuring Traycer Host on-demand ('linked', no autostart, Restart=no)..."
if [[ -x "$HOME/.traycer/cli/bin/traycer" ]]; then
  if "$HOME/.traycer/cli/bin/traycer" host lifecycle set linked >/dev/null 2>&1; then
    pass "traycer host lifecycle set linked"
  else
    fail "traycer host lifecycle set linked failed"
  fi
fi

# Re-assert canonical ai.traycer.host.service after 'lifecycle set' (which may rewrite it)
cp -f -- "$REPO/desired/host/zenbook/home/.config/systemd/user/ai.traycer.host.service" \
  "$HOME/.config/systemd/user/ai.traycer.host.service"
chmod 644 "$HOME/.config/systemd/user/ai.traycer.host.service"

systemctl --user daemon-reload 2>/dev/null && pass "systemd user daemon reloaded" || fail "daemon-reload failed"
systemctl --user disable ai.traycer.host.service >/dev/null 2>&1 || true
rm -f -- "$HOME/.config/systemd/user/default.target.wants/ai.traycer.host.service"
enabled_state=$(systemctl --user is-enabled ai.traycer.host.service 2>/dev/null || true)
if [[ "$enabled_state" == static || "$enabled_state" == disabled || "$enabled_state" == masked ]]; then
  pass "traycer service not autostarted (state=$enabled_state)"
else
  fail "traycer service still enabled (state=$enabled_state)"
fi

if systemctl --user is-active --quiet ai.traycer.host.service 2>/dev/null; then
  systemctl --user stop ai.traycer.host.service 2>/dev/null && pass "traycer service stopped" || fail "could not stop traycer service"
else
  pass "traycer service inactive"
fi

# --- Reload Openbox & copilot service ---
if [[ -n ${DISPLAY:-} ]]; then
  openbox --reconfigure 2>/dev/null && pass "openbox reconfigured" || fail "openbox reconfigure failed"
  systemctl --user restart blueprint-copilot.service 2>/dev/null && pass "blueprint-copilot.service restarted" || fail "blueprint-copilot restart failed"
fi

echo ""
echo "========================================"
echo "DEPLOY SUMMARY"
echo "PASS=$PASS  FAIL=$FAIL"
echo "Rollback snapshot: $ROLLBACK_DIR"
echo "To rollback: bash scripts/deploy-app-lifecycle.sh --rollback"
echo "========================================"
[[ $FAIL -eq 0 ]] || exit 1
