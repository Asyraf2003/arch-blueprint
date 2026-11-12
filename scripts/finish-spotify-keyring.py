#!/usr/bin/env python3
"""Complete Spotify face-first shortcut and retire only verified keyring-job backups.

Runs as the desktop user. Preserves unrelated Openbox bindings, Spotify flags,
PAM, SSH, and all PC-phone integrations. Never reads login secrets.
"""
from __future__ import annotations

import json
import os
from pathlib import Path
import re
import shutil
import stat
import subprocess
import sys
import tempfile
import tomllib
import xml.etree.ElementTree as ET

FLAG = "--password-store=basic"
SPOTIFY_CASE = "  spotify)\n    cmd=(/usr/bin/spotify-launcher)\n    ;;\n"
SPOTIFY_CMD = "~/.local/bin/secure-launch spotify"
KNOWN_REMOVED = {
    "gnome-keyring", "seahorse", "proton-vpn-cli",
    "proton-vpn-daemon", "python-proton-keyring-linux",
}


def require(condition: bool, message: str) -> None:
    if not condition:
        raise RuntimeError(message)


def patch_launcher(data: str) -> str:
    require("pamtester browser-auth" in data and
            'pamtester system-auth "$USER" authenticate' in data and
            '$(id -un) == guest' in data,
            "existing face/password/guest gate unexpectedly changed")
    require(data.count("--password-store=basic") == 3 and
            "gnome-libsecret" not in data,
            "browser launcher is not the accepted keyring-free version")
    if SPOTIFY_CASE in data:
        return data
    anchor = "  telegram)\n    cmd=(/usr/bin/Telegram)\n    ;;\n"
    require(data.count(anchor) == 1 and "  spotify)" not in data,
            "unexpected Spotify or Telegram launcher")
    result = data.replace(anchor, SPOTIFY_CASE + anchor, 1)
    require(result.index(SPOTIFY_CASE) < result.index("pamtester browser-auth"),
            "Spotify case must precede face gate")
    return result


def spotify_shortcut(data: str) -> str:
    root = ET.fromstring(data)
    ns = "{http://openbox.org/3.4/rc}"
    bindings = [node for node in root.iter(ns + "keybind")
                if node.attrib.get("key") == "W-s"]
    require(len(bindings) == 1, "expected exactly one Super+S binding")
    commands = [node.text for node in bindings[0].iter(ns + "command")]
    require(len(commands) == 1, "unexpected Super+S actions")
    if commands == [SPOTIFY_CMD]:
        return data
    require(commands == ["spotify-launcher"],
            "Super+S has a different command, refusing to overwrite")
    old = "<command>spotify-launcher</command>"
    require(data.count(old) == 1, "Spotify shortcut is ambiguous")
    result = data.replace(old, f"<command>{SPOTIFY_CMD}</command>", 1)
    ET.fromstring(result)
    return result


def spotify_config(data: str) -> str:
    parsed = tomllib.loads(data)
    section = parsed.get("spotify", {})
    require(isinstance(section, dict), "invalid [spotify] section")
    current = section.get("extra_arguments", [])
    require(isinstance(current, list) and all(isinstance(x, str) for x in current),
            "Spotify extra_arguments is not a string list")
    if FLAG in current:
        return data

    flags = current + [FLAG]
    setting = "extra_arguments = " + json.dumps(flags, ensure_ascii=False)
    pattern = re.compile(r"(?m)^\[spotify\][ \t]*(?:#.*)?$")
    headers = list(pattern.finditer(data))
    require(len(headers) <= 1, "duplicate Spotify sections")
    if not headers:
        modified = data.rstrip("\n") + "\n\n[spotify]\n" + setting + "\n"
    else:
        start = headers[0].end()
        later = re.search(r"(?m)^\[[^\n]+\][ \t]*(?:#.*)?$", data[start:])
        end = start + later.start() if later else len(data)
        block = data[start:end]
        if "extra_arguments" in section:
            # A complex/multiline assignment is deliberately left untouched.
            assignment = re.compile(
                r"(?m)^([ \t]*extra_arguments[ \t]*=[ \t]*)\[[^\n\]]*\]([ \t]*(?:#.*)?)$")
            matches = list(assignment.finditer(block))
            require(len(matches) == 1,
                    "complex Spotify arguments: refusing to rewrite them")
            block = assignment.sub(
                lambda m: m.group(1) + json.dumps(flags, ensure_ascii=False)
                + m.group(2), block, count=1)
        else:
            block = "\n" + setting + block
        modified = data[:start] + block + data[end:]

    final = tomllib.loads(modified)
    expected = dict(parsed)
    expected["spotify"] = dict(section, extra_arguments=flags)
    require(final == expected, "Spotify config change would affect other settings")
    return modified


def assert_regular(path: Path, *, optional: bool = False) -> None:
    if optional and not path.exists() and not path.is_symlink():
        return
    require(path.is_file() and not path.is_symlink(),
            f"missing/nonregular/symlink path: {path}")
    require(path.stat().st_uid == os.getuid(), f"not owned by user: {path}")


def atomic(path: Path, data: bytes, mode: int) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temporary = tempfile.mkstemp(prefix=".spotify-gate.", dir=path.parent)
    try:
        with os.fdopen(fd, "wb") as stream:
            stream.write(data)
            stream.flush()
            os.fsync(stream.fileno())
        os.chmod(temporary, mode)
        os.replace(temporary, path)
    finally:
        if os.path.lexists(temporary):
            os.unlink(temporary)


def verified_backups(state: Path) -> list[Path]:
    """Accept only backup dirs created by the earlier guarded migration."""
    if not state.is_dir() or state.is_symlink():
        return []
    candidates = sorted(state.glob("keyring-retire.*"))
    for candidate in candidates:
        require(re.fullmatch(r"keyring-retire\.[a-zA-Z0-9]{6,12}",
                             candidate.name) is not None, "unknown backup name")
        require(candidate.is_dir() and not candidate.is_symlink()
                and candidate.stat().st_uid == os.getuid()
                and stat.S_IMODE(candidate.stat().st_mode) == 0o700,
                f"unsafe backup path: {candidate}")
        names = {p.name for p in candidate.iterdir()}
        require({"secure-launch.before", "removed-package-versions"} <= names,
                f"not a recognized keyring migration backup: {candidate}")
        require(names <= {"secure-launch.before", "removed-package-versions",
                          "README", "browser", "keyrings"},
                f"unknown data in backup: {candidate}")
        for sub in candidate.rglob("*"):
            require(not sub.is_symlink() and not os.path.ismount(sub),
                    f"unsafe symlink/mount inside backup: {sub}")
            require(sub.stat().st_uid == os.getuid(),
                    f"foreign-owned file in backup: {sub}")
        lines = (candidate / "removed-package-versions").read_text().splitlines()
        packages = {line.split()[0] for line in lines if line.strip()}
        require(packages == KNOWN_REMOVED,
                f"unrelated package backup: {candidate}")
    return candidates


def run() -> None:
    require(os.geteuid() != 0, "run as desktop user, not root")
    home = Path.home()
    launcher = home / ".local/bin/secure-launch"
    rc = home / ".config/openbox/rc.xml"
    config = home / ".config/spotify-launcher.conf"
    state = home / ".local/state/arch-blueprint"
    assert_regular(launcher)
    assert_regular(rc)
    assert_regular(config, optional=True)
    require(shutil.which("spotify-launcher") is not None,
            "Spotify launcher binary not installed")
    require(shutil.which("openbox") is not None and os.environ.get("DISPLAY"),
            "run from the active Openbox session")
    for p in ("gnome-keyring", "seahorse"):
        result = subprocess.run(["pacman", "-Qq", p], capture_output=True)
        require(result.returncode != 0, f"{p} is unexpectedly installed")
    pam = Path("/etc/pam.d/browser-auth")
    require(pam.is_file() and "pam_howdy.so" in pam.read_text(),
            "Howdy PAM is missing; refusing to alter shortcut")

    original = {p: p.read_bytes() if p.exists() else None
                for p in (launcher, rc, config)}
    changes = {
        launcher: patch_launcher(original[launcher].decode()).encode(),
        rc: spotify_shortcut(original[rc].decode()).encode(),
        config: spotify_config((original[config] or b"").decode()).encode(),
    }
    changed = []
    try:
        for path, data in changes.items():
            if original[path] == data:
                continue
            atomic(path, data,
                   stat.S_IMODE(path.stat().st_mode) if path.exists() else 0o600)
            changed.append(path)
        subprocess.run(["bash", "-n", str(launcher)], check=True)
        require(patch_launcher(launcher.read_text()) == launcher.read_text(),
                "Spotify launcher verification failed")
        require(spotify_shortcut(rc.read_text()) == rc.read_text(),
                "Spotify shortcut verification failed")
        require(spotify_config(config.read_text()) == config.read_text(),
                "Spotify basic-store config verification failed")
        subprocess.run(["openbox", "--reconfigure"], check=True)
    except Exception:
        for path in reversed(changed):
            previous = original[path]
            if previous is None:
                path.unlink(missing_ok=True)
            else:
                atomic(path, previous, 0o755 if path == launcher else 0o644)
        if changed:
            subprocess.run(["openbox", "--reconfigure"], check=False)
        raise

    print("SPOTIFY_FACE_GATE=DEPLOYED")
    print("SPOTIFY_PASSWORD_FALLBACK=PAM_UNCHANGED")
    print("SPOTIFY_PASSWORD_STORE=BASIC")
    print("SUPER_S=RECONFIGURED")
    print("OTHER_SHORTCUTS=UNCHANGED")
    print("\nTesting: Spotify is being opened through secure-launch.")
    subprocess.Popen([str(launcher), "spotify"],
                     stdin=subprocess.DEVNULL,
                     stdout=subprocess.DEVNULL,
                     stderr=subprocess.DEVNULL,
                     start_new_session=True)
    print("Check Spotify Face ID; trigger fallback if needed; check no keyring popup.")
    print("Also check Brave opens and its login session still works.")
    answer = input("After REAL runtime tests, type PASS to delete keyring-job backups: ").strip()
    if answer != "PASS":
        print("RUNTIME_NOT_ACCEPTED: deployment retained, backups untouched")
        return

    candidates = verified_backups(state)
    for candidate in candidates:
        shutil.rmtree(candidate)
        print(f"REMOVED_KEYRING_BACKUP={candidate}")
    print(f"REMOVED_KEYRING_BACKUP_COUNT={len(candidates)}")
    print("SPOTIFY_FACE_KEYRING_GOAL=OPERATOR_ACCEPTED")


if __name__ == "__main__":
    try:
        run()
    except (RuntimeError, OSError, ValueError, tomllib.TOMLDecodeError,
            subprocess.CalledProcessError) as exc:
        print(f"FINALIZE_FAILED={exc}", file=sys.stderr)
        sys.exit(1)
