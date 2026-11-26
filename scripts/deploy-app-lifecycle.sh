#!/usr/bin/env bash
# deploy-app-lifecycle.sh — Deploy on-demand GUI app lifecycle to live system.
#
# This script:
# 1. Takes rollback snapshots of all files it will modify.
# 2. Deploys new canonical files to live locations.
# 3. Disables and stops ai.traycer.host.service autostart.
# 4. Sets correct permissions on new scripts.
# 5. Reports PASS/FAIL for each step.
#
# Run from the arch-blueprint repository root.
# Requires: an active X11/Openbox user session.
#
# Usage: bash scripts/deploy-app-lifecycle.sh [--dry-run] [--rollback]
set -euo pipefail

REPO="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
STATE_ROOT="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/app-lifecycle-deploy"
ROLLBACK_DIR="$STATE_ROOT/rollback-$(date +%Y%m%d-%H%M%S)"
DRY_RUN=0
DO_ROLLBACK=0

for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --rollback) DO_ROLLBACK=1 ;;
  esac
done

PASS=0; FAIL=0
pass() { printf '[PASS] %s\n' "$*"; ((PASS++)) || true; }
fail() { printf '[FAIL] %s\n' "$*" >&2; ((FAIL++)) || true; }
info() { printf '[INFO] %s\n' "$*"; }

# --- Rollback ---
if [[ $DO_ROLLBACK -eq 1 ]]; then
  latest="$(ls -1dt "$STATE_ROOT"/rollback-* 2>/dev/null | head -1 || true)"
  if [[ -z "$latest" ]]; then
    echo "ERROR: no rollback snapshot found in $STATE_ROOT" >&2
    exit 1
  fi
  info "Rolling back from $latest"
  while IFS=$'\t' read -r dest_rel src; do
    dest="$HOME/$dest_rel"
    if [[ -f "$src" ]]; then
      cp -f -- "$src" "$dest"
      echo "RESTORED: $dest"
    fi
  done < "$latest/manifest.tsv"
  # Re-enable traycer if it was enabled before
  if [[ -f "$latest/traycer-was-enabled" ]]; then
    systemctl --user enable ai.traycer.host.service 2>/dev/null || true
    systemctl --user start ai.traycer.host.service 2>/dev/null || true
    info "Traycer service re-enabled and started"
  fi
  echo "ROLLBACK_COMPLETE"
  exit 0
fi

# --- Deployment targets ---
declare -A TARGETS=(
  ["$REPO/desired/host/zenbook/bin/app-lifecycle"]="bin/app-lifecycle"
  ["$REPO/desired/host/zenbook/bin/ram-audit"]="bin/ram-audit"
  ["$REPO/desired/host/zenbook/bin/zenbook-shortcut"]="bin/zenbook-shortcut"
  ["$REPO/desired/host/zenbook/bin/ai-launcher"]="bin/ai-launcher"
  ["$REPO/desired/host/zenbook/home/.config/systemd/user/ai.traycer.host.service"]=".config/systemd/user/ai.traycer.host.service"
  ["$REPO/desired/host/zenbook/openbox/rc.xml"]=".config/openbox/rc.xml"
)
MODES=(
  ["$REPO/desired/host/zenbook/bin/app-lifecycle"]="755"
  ["$REPO/desired/host/zenbook/bin/ram-audit"]="755"
  ["$REPO/desired/host/zenbook/bin/zenbook-shortcut"]="755"
  ["$REPO/desired/host/zenbook/bin/ai-launcher"]="755"
  ["$REPO/desired/host/zenbook/home/.config/systemd/user/ai.traycer.host.service"]="644"
  ["$REPO/desired/host/zenbook/openbox/rc.xml"]="644"
)

if [[ $DRY_RUN -eq 1 ]]; then
  info "DRY RUN — no changes will be made"
  for src in "${!TARGETS[@]}"; do
    dest="$HOME/${TARGETS[$src]}"
    echo "  would deploy: $src -> $dest"
  done
  exit 0
fi

# --- Snapshot rollback ---
mkdir -p -m 0700 -- "$ROLLBACK_DIR"
info "Rollback snapshot: $ROLLBACK_DIR"

# Check if traycer was enabled
if systemctl --user is-enabled --quiet ai.traycer.host.service 2>/dev/null; then
  touch "$ROLLBACK_DIR/traycer-was-enabled"
  info "Traycer was enabled — will disable"
fi

# Snapshot existing live files
printf '' > "$ROLLBACK_DIR/manifest.tsv"
for src in "${!TARGETS[@]}"; do
  dest_rel="${TARGETS[$src]}"
  dest="$HOME/$dest_rel"
  if [[ -f "$dest" ]]; then
    snap="$ROLLBACK_DIR/$(echo "$dest_rel" | tr '/' '_')"
    cp -f -- "$dest" "$snap"
    printf '%s\t%s\n' "$dest_rel" "$snap" >> "$ROLLBACK_DIR/manifest.tsv"
    info "Snapshot: $dest_rel"
  fi
done

# --- Deploy ---
info "Deploying files..."
for src in "${!TARGETS[@]}"; do
  dest_rel="${TARGETS[$src]}"
  dest="$HOME/$dest_rel"
  mode="${MODES[$src]}"
  
  # Validate canonical source
  [[ -f "$src" ]] || { fail "MISSING canonical: $src"; continue; }
  
  # Validate Python syntax where applicable
  if [[ "$src" == *.py ]] || head -1 "$src" | grep -q 'python'; then
    python3 -n "$src" 2>/dev/null || python3 -c "import ast; ast.parse(open('$src').read())" || { fail "SYNTAX_ERROR: $src"; continue; }
  fi
  
  # Ensure destination directory exists
  mkdir -p -- "$(dirname -- "$dest")"
  
  # Atomic deploy
  tmp="$(mktemp -p "$(dirname -- "$dest")")"
  cp -f -- "$src" "$tmp"
  chmod "$mode" -- "$tmp"
  mv -fT -- "$tmp" "$dest"
  
  # Verify
  if [[ -f "$dest" ]]; then
    pass "deployed: $dest_rel (mode=$mode)"
  else
    fail "failed: $dest_rel"
  fi
done

# --- Traycer service fix ---
info "Fixing Traycer service autostart..."

# Disable the service (remove WantedBy symlinks)
if systemctl --user is-enabled --quiet ai.traycer.host.service 2>/dev/null; then
  systemctl --user disable ai.traycer.host.service 2>/dev/null && pass "traycer service disabled" || fail "could not disable traycer service"
else
  pass "traycer service already not enabled"
fi

# Stop if currently running
if systemctl --user is-active --quiet ai.traycer.host.service 2>/dev/null; then
  systemctl --user stop ai.traycer.host.service 2>/dev/null && pass "traycer service stopped" || fail "could not stop traycer service"
else
  pass "traycer service not running"
fi

# Reload systemd user daemon to pick up new service file
systemctl --user daemon-reload 2>/dev/null && pass "systemd user daemon reloaded" || fail "daemon-reload failed"

# Remove leftover WantedBy symlinks from default.target.wants
wanted_link="$HOME/.config/systemd/user/default.target.wants/ai.traycer.host.service"
if [[ -L "$wanted_link" ]]; then
  rm -f -- "$wanted_link"
  pass "removed WantedBy symlink: $wanted_link"
elif [[ ! -e "$wanted_link" ]]; then
  pass "no WantedBy symlink to remove"
fi

# --- Reload Openbox ---
info "Reconfiguring Openbox..."
if openbox --reconfigure 2>/dev/null; then
  pass "openbox reconfigured"
else
  fail "openbox reconfigure failed (may not be running in this session)"
fi

# --- Summary ---
echo ""
echo "========================================"
echo "DEPLOY SUMMARY"
echo "PASS=$PASS  FAIL=$FAIL"
echo "Rollback available: $ROLLBACK_DIR"
echo "To rollback: bash scripts/deploy-app-lifecycle.sh --rollback"
echo "========================================"
[[ $FAIL -eq 0 ]] || exit 1
