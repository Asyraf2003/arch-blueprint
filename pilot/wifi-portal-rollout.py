#!/usr/bin/env python3
"""Guarded files-only portal rollout. Never disconnect Wi-Fi or change profiles."""
import ast
import hashlib
import json
import os
from pathlib import Path
import stat
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
BUNDLE = ROOT / "desired/host/zenbook/wifi-smart"
SRC_WIFI = ROOT / "desired/host/zenbook/bin/wifi"
LIVE_WIFI = Path.home() / "bin/wifi"
STATE_HOME = Path(os.environ.get("XDG_STATE_HOME", str(Path.home() / ".local/state")))
LATEST = STATE_HOME / "arch-blueprint/wifi-smart/deploy/latest.json"
ROLL = STATE_HOME / "arch-blueprint/wifi-portal-rollout"
GATE = "blueprint-wifi-smart-gate.service"


def run(*args, check=True):
    return subprocess.run(args, text=True, check=check)


def read(path):
    if path.is_symlink() or not path.is_file():
        raise RuntimeError("unsafe or missing file: " + str(path))
    return path.read_bytes()


def hashbytes(value):
    return hashlib.sha256(value).hexdigest()


def old_wifi_source():
    new = SRC_WIFI.read_text()
    token = "    portal)\n"
    if new.count(token) != 1 or new.count("  wifi portal [open|skip]\n") != 1:
        raise RuntimeError("unexpected canonical Wi-Fi wrapper")
    a = new.index(token)
    b = new.index("    forget)\n", a)
    return (new[:a] + new[b:]).replace("  wifi portal [open|skip]\n", "")


def normalize_live(text):
    # The old watch block also calls check_captive_portal, at deeper
    # indentation. Remove that known experiment first so it cannot be
    # mistaken for a second direct call by 'wifi connect'.
    token = "    watch)\n"
    if token in text:
        if text.count(token) != 1:
            raise RuntimeError("watcher structure changed")
        a = text.index(token)
        b = text.index("    forget)\n", a)
        text = text[:a] + text[b:]

    header = "check_captive_portal() {\n"
    if header in text:
        if text.count(header) != 1:
            raise RuntimeError("portal function structure changed")
        a = text.index(header)
        b = text.index('cmd="' + chr(36) + '{1:-status}"', a)
        text = text[:a] + text[b:]
        call = "        check_captive_portal\n"
        # Require exactly one direct invocation in the connect branch.
        if text.count(call) != 1:
            raise RuntimeError("portal call changed")
        text = text.replace(call, "", 1)
    return text

def preflight():
    live = read(LIVE_WIFI)
    if live != read(SRC_WIFI):
        if normalize_live(live.decode()) != old_wifi_source():
            raise RuntimeError("unknown live Wi-Fi changes; refusing overwrite")
    receipt = read(LATEST)
    after = json.loads(receipt)["after"]
    if len(after) != 6:
        raise RuntimeError("expected previous 6-file deployment")
    for filename, digest in after.items():
        if hashbytes(read(Path(filename))) != digest:
            raise RuntimeError("ownership drift: " + filename)
    if subprocess.run(["systemctl", "--user", "is-enabled", GATE],
                      capture_output=True).returncode:
        raise RuntimeError("previous smart gate was not enabled")
    state = subprocess.run(["systemctl", "--user", "show",
                            "blueprint-wifi-smart.service",
                            "-p", "ActiveState", "--value"],
                           capture_output=True, text=True, check=True).stdout.strip()
    if state != "inactive":
        raise RuntimeError("handover running: " + state)
    run("bash", "-n", str(SRC_WIFI))
    for name in ("helper", "portal", "reconcile.py"):
        ast.parse((BUNDLE / name).read_text())
    return live, receipt


def atomic_write(path, content, mode):
    if path.is_symlink() or not path.parent.is_dir():
        raise RuntimeError("unsafe target: " + str(path))
    with tempfile.NamedTemporaryFile(dir=path.parent, prefix=".portal-",
                                     delete=False) as temp:
        pending = Path(temp.name)
        try:
            temp.write(content)
            temp.flush()
            os.fchmod(temp.fileno(), mode)
        except BaseException:
            pending.unlink(missing_ok=True)
            raise
    try:
        pending.replace(path)
    except BaseException:
        pending.unlink(missing_ok=True)
        raise


def restore(snapshot):
    manifest = json.loads(read(snapshot / "manifest.json"))
    existing_wifi = read(LIVE_WIFI)
    if existing_wifi not in (read(snapshot / "wifi.before"), read(SRC_WIFI)):
        raise RuntimeError("live Wi-Fi wrapper changed; rollback needs review")
    run("systemctl", "--user", "stop", "blueprint-wifi-portal.service",
        check=False)
    receipt = json.loads(read(LATEST))
    if len(receipt["after"]) == 8:
        backup = receipt["backup"]
        expected = manifest["reconcile_backup"]
        if expected is not None and backup != expected:
            raise RuntimeError("deployment backup identity mismatch")
        run(sys.executable, str(BUNDLE / "reconcile.py"), "rollback", backup)
    elif len(receipt["after"]) != 6:
        raise RuntimeError("unexpected receipt during rollback")
    atomic_write(LATEST, read(snapshot / "receipt.before"), 0o600)
    atomic_write(LIVE_WIFI, read(snapshot / "wifi.before"), manifest["wifi_mode"])
    (Path.home() / "bin/.wifi-smart/disabled").unlink(missing_ok=True)
    run("systemctl", "--user", "enable", GATE)
    run("systemctl", "--user", "start", GATE)
    print("WIFI_PORTAL_ROLLBACK=PASS")


def apply():
    wifi, receipt = preflight()
    if ROLL.is_symlink():
        raise RuntimeError("rollout state symlink")
    ROLL.mkdir(parents=True, exist_ok=True, mode=0o700)
    if ROLL.stat().st_uid != os.getuid() or ROLL.stat().st_mode & 0o077:
        raise RuntimeError("rollout state must be private")
    snapshot = Path(tempfile.mkdtemp(prefix="backup-", dir=ROLL))
    (snapshot / "wifi.before").write_bytes(wifi)
    (snapshot / "receipt.before").write_bytes(receipt)
    mode = stat.S_IMODE(LIVE_WIFI.stat().st_mode)
    metadata = {"wifi_mode": mode, "reconcile_backup": None}
    (snapshot / "manifest.json").write_text(json.dumps(metadata) + "\n")
    print("ROLLOUT_SNAPSHOT=" + str(snapshot), flush=True)
    try:
        run(sys.executable, str(BUNDLE / "reconcile.py"), "disable")
        run(sys.executable, str(BUNDLE / "reconcile.py"), "apply")
        updated = json.loads(read(LATEST))
        if len(updated["after"]) != 8:
            raise RuntimeError("unexpected new deployment receipt")
        metadata["reconcile_backup"] = updated["backup"]
        (snapshot / "manifest.json").write_text(json.dumps(metadata) + "\n")
        atomic_write(LIVE_WIFI, read(SRC_WIFI), mode)
        run(sys.executable, str(BUNDLE / "reconcile.py"), "enable")
        run(sys.executable, str(BUNDLE / "reconcile.py"), "verify")
        run("bash", "-n", str(LIVE_WIFI))
    except BaseException:
        print("ROLLOUT_FAILED=attempting rollback", file=sys.stderr)
        try:
            restore(snapshot)
        except BaseException as exc:
            print("ROLLBACK_FAILED=" + str(exc), file=sys.stderr)
            print("SNAPSHOT=" + str(snapshot), file=sys.stderr)
        raise
    print("WIFI_PORTAL_ROLLOUT=PASS")
    print("ROLLBACK=python3 " + str(Path(__file__).resolve()) +
          " rollback " + str(snapshot))


if __name__ == "__main__":
    try:
        args = sys.argv[1:]
        if args == ["preflight"]:
            preflight()
            print("WIFI_PORTAL_PREFLIGHT=PASS")
        elif args == ["apply"]:
            apply()
        elif len(args) == 2 and args[0] == "rollback":
            restore(Path(args[1]).resolve())
        else:
            raise RuntimeError("usage: preflight | apply | rollback SNAPSHOT")
    except (OSError, ValueError, KeyError, RuntimeError,
            UnicodeError, subprocess.CalledProcessError) as exc:
        print("WIFI_PORTAL_DEPLOY_ERROR=" + str(exc), file=sys.stderr)
        sys.exit(1)
