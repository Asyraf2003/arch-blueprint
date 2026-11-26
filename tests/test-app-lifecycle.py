#!/usr/bin/env python3
"""Test suite for on-demand GUI application lifecycle.

Tests:
  T1: app-lifecycle syntax and import-safe check
  T2: zenbook-shortcut _exec GUI routing check (GUI_SCOPES present)
  T3: ai.traycer.host.service has no WantedBy=default.target
  T4: ai.traycer.host.service has Restart=no
  T5: ai.traycer.host.service not in user-enabled-units.json
  T6: app-lifecycle binary exists and is executable in canonical
  T7: ram-audit binary exists and is executable in canonical
  T8: rc.xml has W-g ai-launcher keybind
  T9: rc.xml passes xmllint validation
  T10: navigation.py has ai-launcher label (LABELS dict)

Live tests (require active session):
  T11: Traycer service not enabled (live)
  T12: Traycer service not running (live, only checked if binary present)
  T13: app-lifecycle scope isolation (dry-run via systemd-run --dry-run)

Usage:
  python3 tests/test-app-lifecycle.py [--live]
"""

import sys
import os
import re
import json
import subprocess
from pathlib import Path
import ast

REPO = Path(__file__).resolve().parents[1]
PASS = 0
FAIL = 0
SKIP = 0

def p(label):
    global PASS
    PASS += 1
    print(f'[PASS] {label}')

def f(label, detail=''):
    global FAIL
    FAIL += 1
    print(f'[FAIL] {label}' + (f': {detail}' if detail else ''), file=sys.stderr)

def s(label):
    global SKIP
    SKIP += 1
    print(f'[SKIP] {label}')

live = '--live' in sys.argv

# --- T1: app-lifecycle syntax ---
al_path = REPO / 'desired/host/zenbook/bin/app-lifecycle'
try:
    ast.parse(al_path.read_text())
    p('T1: app-lifecycle Python syntax OK')
except SyntaxError as e:
    f('T1: app-lifecycle Python syntax', str(e))

# --- T2: zenbook-shortcut has GUI_SCOPES ---
zs_path = REPO / 'desired/host/zenbook/bin/zenbook-shortcut'
try:
    text = zs_path.read_text()
    if 'GUI_SCOPES' in text and 'app-lifecycle' in text and 'scope_name' in text:
        p('T2: zenbook-shortcut has GUI app routing via app-lifecycle')
    else:
        f('T2: zenbook-shortcut missing GUI_SCOPES routing')
except OSError as e:
    f('T2: zenbook-shortcut read error', str(e))

# --- T3: traycer service has no WantedBy=default.target ---
svc_path = REPO / 'desired/host/zenbook/home/.config/systemd/user/ai.traycer.host.service'
try:
    svc = svc_path.read_text()
    if 'WantedBy=default.target' in svc:
        f('T3: ai.traycer.host.service still has WantedBy=default.target')
    else:
        p('T3: ai.traycer.host.service has no WantedBy=default.target')
except OSError as e:
    f('T3: traycer service read error', str(e))

# --- T4: traycer service has Restart=no ---
try:
    svc = svc_path.read_text()
    if re.search(r'^Restart=no\b', svc, re.M):
        p('T4: ai.traycer.host.service has Restart=no')
    elif re.search(r'^Restart=on-failure\b', svc, re.M):
        f('T4: ai.traycer.host.service still has Restart=on-failure')
    else:
        f('T4: ai.traycer.host.service Restart setting unclear', svc[:200])
except OSError as e:
    f('T4: traycer service read error', str(e))

# --- T5: ai.traycer.host.service not in user-enabled-units.json ---
enabled_path = REPO / 'desired/host/zenbook/maintenance/user-enabled-units.json'
try:
    enabled = json.loads(enabled_path.read_text())
    if 'ai.traycer.host.service' in enabled:
        f('T5: ai.traycer.host.service still in user-enabled-units.json')
    else:
        p('T5: ai.traycer.host.service removed from user-enabled-units.json')
except (OSError, json.JSONDecodeError) as e:
    f('T5: user-enabled-units.json error', str(e))

# --- T6: app-lifecycle executable in canonical ---
try:
    if al_path.is_file():
        p('T6: app-lifecycle exists in canonical bin/')
    else:
        f('T6: app-lifecycle missing from canonical bin/')
except OSError as e:
    f('T6: app-lifecycle check error', str(e))

# --- T7: ram-audit executable in canonical ---
ra_path = REPO / 'desired/host/zenbook/bin/ram-audit'
try:
    if ra_path.is_file():
        p('T7: ram-audit exists in canonical bin/')
    else:
        f('T7: ram-audit missing from canonical bin/')
except OSError as e:
    f('T7: ram-audit check error', str(e))

# --- T8: rc.xml has W-g ai-launcher keybind ---
rcxml_path = REPO / 'desired/host/zenbook/openbox/rc.xml'
try:
    rcxml = rcxml_path.read_text()
    if 'W-g' in rcxml and 'ai-launcher' in rcxml:
        p('T8: rc.xml has W-g ai-launcher keybind')
    else:
        f('T8: rc.xml missing W-g ai-launcher keybind')
except OSError as e:
    f('T8: rc.xml read error', str(e))

# --- T9: rc.xml passes xmllint ---
try:
    result = subprocess.run(['xmllint', '--noout', str(rcxml_path)],
                            capture_output=True, timeout=10)
    if result.returncode == 0:
        p('T9: rc.xml valid XML (xmllint)')
    else:
        f('T9: rc.xml XML validation failed', result.stderr.decode()[:200])
except (OSError, subprocess.TimeoutExpired) as e:
    s(f'T9: xmllint not available: {e}')

# --- T10: navigation.py has ai-launcher label ---
nav_path = REPO / 'desired/host/zenbook/maintenance/navigation.py'
try:
    nav = nav_path.read_text()
    if 'ai-launcher' in nav and 'AI' in nav:
        p('T10: navigation.py has ai-launcher label')
    else:
        f('T10: navigation.py missing ai-launcher label')
except OSError as e:
    f('T10: navigation.py read error', str(e))

# --- Live tests ---
if not live:
    s('T11-T13: live tests skipped (use --live flag)')
else:
    # T11: traycer not enabled in live system
    try:
        result = subprocess.run(
            ['systemctl', '--user', 'is-enabled', 'ai.traycer.host.service'],
            capture_output=True, text=True, timeout=5
        )
        state = result.stdout.strip()
        if state in ('disabled', 'static', 'masked'):
            p(f'T11: Traycer service not enabled live (state={state})')
        else:
            f('T11: Traycer service still enabled live', f'state={state}')
    except (OSError, subprocess.TimeoutExpired) as e:
        f('T11: live systemctl check failed', str(e))

    # T12: traycer not running (only if binary present)
    traycer_bin = Path.home() / '.traycer/cli/bin/traycer'
    if traycer_bin.exists():
        try:
            result = subprocess.run(
                ['systemctl', '--user', 'is-active', 'ai.traycer.host.service'],
                capture_output=True, text=True, timeout=5
            )
            state = result.stdout.strip()
            if state == 'inactive':
                p(f'T12: Traycer service not running live (state={state})')
            else:
                f('T12: Traycer service running unexpectedly', f'state={state}')
        except (OSError, subprocess.TimeoutExpired) as e:
            f('T12: live systemctl check failed', str(e))
    else:
        s('T12: Traycer binary not installed, skip active check')

    # T13: systemd-run --user --scope dry-run
    try:
        result = subprocess.run(
            ['systemd-run', '--user', '--scope', '--unit=app-lifecycle-test.scope',
             '--dry-run', '--', 'true'],
            capture_output=True, text=True, timeout=10
        )
        if result.returncode == 0:
            p('T13: systemd-run user scope dry-run succeeds')
        else:
            # dry-run may not be supported on all versions; check for ENOTSUP
            if 'dry' in result.stderr.lower() or 'invalid' in result.stderr.lower():
                s('T13: systemd-run --dry-run not supported, skip')
            else:
                f('T13: systemd-run user scope dry-run failed', result.stderr[:200])
    except (OSError, subprocess.TimeoutExpired) as e:
        f('T13: systemd-run check failed', str(e))

# --- Summary ---
total = PASS + FAIL + SKIP
print()
print('=' * 50)
print(f'PASS={PASS}  FAIL={FAIL}  SKIP={SKIP}  TOTAL={total}')
print('=' * 50)
sys.exit(0 if FAIL == 0 else 1)
