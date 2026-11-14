#!/usr/bin/env python3
"""Two ext4 recovery manifests. Observe/plan only; never install or change boot."""
import argparse
from contextlib import contextmanager
from datetime import datetime, timezone
import fcntl
import hashlib
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import tempfile


SLOTS = ("CURRENT", "PREVIOUS-GREEN")
BOOT_FILES = (
    "boot/vmlinuz-linux", "boot/vmlinuz-linux-lts",
    "boot/initramfs-linux.img", "boot/initramfs-linux-lts.img",
    "boot/EFI/Linux/arch-linux.efi", "boot/EFI/Linux/arch-linux-lts.efi",
    "boot/loader/loader.conf", "etc/mkinitcpio.conf", "etc/kernel/uki.conf",
    "etc/kernel/cmdline", "proc/cmdline",
)


class Refused(ValueError):
    """Safe operator-facing reason; never includes native output/input contents."""


def run(*argv, allowed=(0,)):
    result = subprocess.run(argv, capture_output=True, text=True)
    if result.returncode not in allowed:
        # Native errors can contain private configuration. Never echo them.
        raise Refused(f"{argv[0]} probe failed (exit {result.returncode})")
    return result.stdout


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def file_hash(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def packages(*options):
    rows = run("pacman", "-Q", *options, allowed=(0, 1) if options else (0,))
    result = {}
    for row in rows.splitlines():
        fields = row.split()
        if len(fields) != 2 or fields[0] in result:
            raise Refused("invalid package listing")
        name, version = fields
        if not re.fullmatch(r"[a-zA-Z0-9@_+.-]+", name):
            raise Refused("invalid package name")
        result[name] = version
    return result


def git_identity(repo):
    head = run("git", "-C", str(repo), "rev-parse", "HEAD").strip()
    tree = run("git", "-C", str(repo), "rev-parse", "HEAD:desired").strip()
    dirty = bool(run("git", "-C", str(repo), "status", "--porcelain=v1"))
    return {"commit": head, "desired_tree": tree, "dirty": dirty}


def boot_files(root=Path("/")):
    """Hash fixed boot inputs only; denied access must never look like absence."""
    paths = {root / path for path in BOOT_FILES}
    files = {}
    for directory, pattern in (("boot/loader/entries", "*.conf"), ("etc/mkinitcpio.d", "*.preset")):
        try:
            paths.update((root / directory).glob(pattern))
        except PermissionError:
            files[directory] = "unreadable"
    for path in sorted(paths):
        key = str(path.relative_to(root))
        try:
            mode = path.lstat().st_mode
            files[key] = ("symlink" if stat.S_ISLNK(mode) else
                          file_hash(path) if stat.S_ISREG(mode) else "unsupported")
        except FileNotFoundError:
            files[key] = None
        except PermissionError:
            files[key] = "unreadable"
    return files


def observe(repo, root=Path("/")):
    lock = root / "var/lib/pacman/db.lck"
    if lock.exists():
        raise Refused("pacman transaction active; capture later")
    git = git_identity(repo)
    installed = packages()
    native, foreign = packages("-n"), packages("-m")
    explicit = sorted(packages("-e"))
    if not installed or native.keys() & foreign.keys() or native | foreign != installed:
        raise Refused("inconsistent native/foreign package listing")
    if not set(explicit) <= installed.keys():
        raise Refused("inconsistent explicit package listing")
    aur_file = repo / "desired/host/zenbook/packages/foreign.txt"
    aur_intent = {line.strip() for line in aur_file.read_text().splitlines()
                  if line.strip() and not line.lstrip().startswith("#")}
    sources = {name: ("native" if name in native else
                     "aur-intent" if name in aur_intent else "foreign-unclassified")
               for name in installed}
    files = boot_files(root)
    if root == Path("/") and "unreadable" in files.values() and os.geteuid() != 0:
        # Fixed read-only probe: no root state file, arbitrary path or boot mutation.
        try:
            files = json.loads(run("sudo", "-n", "/usr/bin/python3",
                                   str(Path(__file__).resolve()), "_boot-files"))
        except (OSError, Refused, ValueError):
            pass  # Retain explicit unreadable markers; GREEN will be refused.
    boot = {"running_kernel": os.uname().release,
            "root_fstype": run("findmnt", "-n", "-o", "FSTYPE", "/").strip(),
            "files": files}
    if lock.exists() or packages() != installed or git_identity(repo) != git:
        raise Refused("system changed during capture; retry")
    return {"blueprint": git, "packages": installed, "sources": sources,
            "explicit": explicit, "boot": boot}


def validate(state):
    if set(state) != {"schema", *SLOTS} or state["schema"] != 1:
        raise Refused("unknown recovery state schema")
    for slot in SLOTS:
        item = state[slot]
        if item is None:
            continue
        if item["id"] != digest(item["snapshot"]) or type(item["green"]) is not bool:
            raise Refused("invalid recovery manifest")
        if slot == "PREVIOUS-GREEN" and not item["green"]:
            raise Refused("previous manifest is not GREEN")
    return state


def load(directory):
    path = directory / "state.json"
    if path.is_symlink():
        raise Refused("symlink state refused")
    if not path.exists():
        return {"schema": 1, "CURRENT": None, "PREVIOUS-GREEN": None}
    return validate(json.loads(path.read_text()))


def atomic_json(path, value):
    if path.is_symlink():
        raise Refused("symlink output refused")
    fd, temporary = tempfile.mkstemp(prefix=".pending-", dir=path.parent)
    try:
        with os.fdopen(fd, "w") as stream:
            json.dump(value, stream, indent=2, sort_keys=True)
            stream.write("\n")
            stream.flush()
            os.fsync(stream.fileno())
        os.replace(temporary, path)
        directory_fd = os.open(path.parent, os.O_RDONLY | os.O_DIRECTORY)
        try:
            os.fsync(directory_fd)
        finally:
            os.close(directory_fd)
    finally:
        if os.path.exists(temporary):
            os.unlink(temporary)


@contextmanager
def locked(directory, repo):
    # Local machine evidence belongs outside all Git worktrees.
    if directory.resolve().is_relative_to(repo.resolve()):
        raise Refused("recovery state must be outside Blueprint")
    directory.mkdir(parents=True, exist_ok=True, mode=0o700)
    if directory.is_symlink() or directory.stat().st_uid != os.getuid():
        raise Refused("foreign/symlink recovery directory refused")
    os.chmod(directory, 0o700)
    fd = os.open(directory / "lock", os.O_CREAT | os.O_RDWR | os.O_NOFOLLOW, 0o600)
    with os.fdopen(fd, "w") as stream:
        fcntl.flock(stream, fcntl.LOCK_EX)
        yield


def capture(state, snapshot, before_update=False):
    identity = digest(snapshot)
    current = state["CURRENT"]
    if current and current["id"] == identity and not before_update:
        return state
    previous = current if current and current["green"] else state["PREVIOUS-GREEN"]
    return {"schema": 1, "PREVIOUS-GREEN": previous,
            "CURRENT": {"id": identity, "snapshot": snapshot, "green": False,
                        "captured_at": datetime.now(timezone.utc).isoformat()}}


def mark_green(state, identity, snapshot, proof):
    current = state["CURRENT"]
    if not current or current["id"] != identity or digest(snapshot) != identity:
        raise Refused("CURRENT changed; capture and verify again")
    if snapshot["blueprint"]["dirty"]:
        raise Refused("uncommitted Blueprint cannot be GREEN")
    if snapshot["boot"]["root_fstype"] != "ext4":
        raise Refused("this recovery contract requires ext4")
    if any(value in ("unreadable", "symlink", "unsupported") for value in snapshot["boot"]["files"].values()):
        raise Refused("boot evidence incomplete")
    if proof.is_symlink() or not proof.is_file():
        raise Refused("regular operator proof file required")
    current["proof"] = {"path": str(proof.resolve()), "sha256": file_hash(proof)}
    current["green"] = True
    return state


def plan(item, installed, cache_dirs, repo, fresh=False):
    snapshot = item["snapshot"]
    wanted = {name: version for name, version in snapshot["packages"].items()
              if fresh or installed.get(name) != version}
    found, invalid = {}, 0
    for directory in cache_dirs:
        if not directory.is_dir() or directory.is_symlink():
            continue
        for path in sorted(directory.rglob("*.pkg.tar.*")):
            if path.name.endswith((".sig", ".part")) or path.is_symlink() or not path.is_file():
                continue
            result = subprocess.run(["pacman", "-Qp", str(path)], text=True, capture_output=True)
            fields = result.stdout.split()
            if result.returncode or len(fields) != 2:
                invalid += 1
                continue
            name, version = fields
            if wanted.get(name) != version:
                continue
            archive = {"name": name, "version": version, "path": str(path.resolve()),
                       "sha256": file_hash(path), "source": snapshot["sources"][name]}
            if name in found and found[name]["sha256"] != archive["sha256"]:
                raise Refused("different archives have the same package version; review caches")
            found[name] = archive
    commit = snapshot["blueprint"]["commit"]
    available = subprocess.run(["git", "-C", str(repo), "cat-file", "-e", commit + "^{commit}"],
                               capture_output=True).returncode == 0
    return {"schema": 1, "generation": item["id"], "blueprint_commit": commit,
            "blueprint_available": available, "fresh": fresh,
            "archives": [found[name] for name in sorted(found)],
            "missing": {name: wanted[name] for name in sorted(wanted.keys() - found.keys())},
            "extra_packages_report_only": sorted(installed.keys() - snapshot["packages"].keys()),
            "invalid_archives": invalid, "boot": snapshot["boot"],
            "package_archives_complete": wanted.keys() == found.keys(),
            "boot_restore": "manual review and separate authorization required"}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path(__file__).resolve().parents[4])
    parser.add_argument("--state-dir", type=Path, default=Path(os.environ.get(
        "XDG_STATE_HOME", str(Path.home() / ".local/state"))) / "arch-blueprint/recovery")
    commands = parser.add_subparsers(dest="command", required=True)
    recording = commands.add_parser("capture", help="record CURRENT; preserve the last verified generation")
    recording.add_argument("--before-update", action="store_true",
                           help="protect the last GREEN before a possibly interrupted transaction")
    commands.add_parser("status")
    commands.add_parser("_boot-files", help="fixed read-only boot hash probe (root)")
    green = commands.add_parser("mark-green", help="operator attestation after actual target proof")
    green.add_argument("--id", required=True)
    green.add_argument("--proof", required=True, type=Path)
    recovery = commands.add_parser("plan", help="inspect archives; never install packages")
    recovery.add_argument("--slot", choices=SLOTS, default="PREVIOUS-GREEN")
    recovery.add_argument("--cache", action="append", type=Path)
    recovery.add_argument("--fresh", action="store_true", help="require every package archive")
    recovery.add_argument("--output", type=Path, required=True, help="private JSON plan outside Git")
    args = parser.parse_args()
    try:
        if args.command == "_boot-files":
            if os.geteuid() != 0:
                raise Refused("root is required for the fixed read-only boot probe")
            print(json.dumps(boot_files(), sort_keys=True))
            return 0
        with locked(args.state_dir, args.repo):
            state = load(args.state_dir)
            if args.command == "capture":
                state = capture(state, observe(args.repo), args.before_update)
                atomic_json(args.state_dir / "state.json", state)
            elif args.command == "mark-green":
                state = mark_green(state, args.id, observe(args.repo), args.proof)
                atomic_json(args.state_dir / "state.json", state)
            elif args.command == "plan":
                item = state[args.slot]
                if not item:
                    raise Refused("selected generation does not exist")
                if args.output.resolve().is_relative_to(args.repo.resolve()):
                    raise Refused("plan must be outside Blueprint")
                result = plan(item, packages(), args.cache or [Path("/var/cache/pacman/pkg")],
                              args.repo, args.fresh)
                atomic_json(args.output, result)
                print(f"PACKAGE_ARCHIVES_COMPLETE={int(result['package_archives_complete'])}")
                print(f"MISSING_ARCHIVES={len(result['missing'])}")
                print(f"BLUEPRINT_AVAILABLE={int(result['blueprint_available'])}")
                return 0 if result["package_archives_complete"] and result["blueprint_available"] else 3
            for slot in SLOTS:
                item = state[slot]
                print(f"{slot}={item['id'] if item else 'NONE'}")
                if item:
                    print(f"{slot}_GREEN={int(item['green'])}")
            return 0
    except Refused as exc:
        print(f"RECOVERY=REFUSED: {exc}")
        return 2
    except (ValueError, OSError, KeyError, TypeError):
        # Do not print malformed input, proof contents or private native stderr.
        print("RECOVERY=REFUSED (check inputs, package/Git stability and private state)")
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
