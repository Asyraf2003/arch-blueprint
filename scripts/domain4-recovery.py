#!/usr/bin/env python3
"""Domain 4: one-time off-GitHub encrypted Vaultwarden recovery kit.

enroll: make a native consistent age backup, seal age identity + vault login with
an interactively chosen passphrase, publish to a separate Google My Drive folder,
then prove encrypted cloud roundtrip. Existing MYPC, Git, PC mode, and vault stay
untouched.
recover <downloaded-folder>: restore only to a NEW isolated local directory.
Never supply passphrases in arguments, env variables, logs, or Git.
"""
import configparser
from datetime import datetime, timezone
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import shutil
import sqlite3
import stat
import subprocess
import sys
import tarfile
import tempfile
import uuid

ROOT_ID = "1b95ayLXQ00VqYEUof1VO0TElfQFQTTf0"
VAULT_PIN = "173e218468b7bcb7ceacd3496e656b1f66cef6ca"
REMOTE_PREFIX = "ArchBlueprintRecovery/v1"
CLOUD_NAMES = (
    "vaultwarden-data.tar.gz.age", "recovery-bootstrap.json.age",
    "recovery-tool.py", "manifest.json", "HOW-TO-RECOVER.txt",
)
HELP = """ARCH BLUEPRINT V2: RECOVERY TANPA GITHUB

1. Login Google memakai Gmail, password, dan Google backup code bila diminta.
2. Buka My Drive > ArchBlueprintRecovery > v1.
   Pilih subfolder TERBARU yang memiliki COMPLETE.txt.
3. Unduh SELURUH isi subfolder itu ke satu direktori di perangkat baru.
4. Pasang age dan Python 3 pada perangkat tersebut.
5. Buka terminal di direktori unduhan, lalu jalankan:
     python3 recovery-tool.py recover .
6. Ketik SATU recovery passphrase yang telah disimpan di luar laptop.
7. Hasil data tersimpan di ~/vaultwarden-recovered-domain4, tidak menyentuh
   instalasi Vaultwarden yang sudah aktif. Credential untuk akun vault lama
   tersimpan privat di ~/.local/state/arch-blueprint/domain4-recovery/
   recovered-vault-login.json (chmod 600). Hapus file akses itu secara
   aman setelah memindahkannya ke tempat yang benar.
8. Install/konfigurasi Vaultwarden melalui blueprint yang dipulihkan.
   Gunakan data hasil restore dan akun lama, BUKAN akun vault kosong.
9. Password Google, Google 2FA backup codes, dan recovery passphrase HARUS
   tersedia di luar laptop/Vaultwarden. Google backup codes sekali pakai.
Jangan mengirim credential, identity, ciphertext yang sudah didekripsi,
atau recovery codes ke GitHub, chat, log, maupun folder sync MYPC.
"""

class Refused(Exception):
    pass

def run(args, *, env=None, inp=None, timeout=180):
    try:
        result = subprocess.run(
            [str(item) for item in args], input=inp,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            env=env, timeout=timeout
        )
    except (OSError, subprocess.TimeoutExpired) as error:
        raise Refused("native provider unavailable or timed out") from error
    if result.returncode:
        raise Refused("native provider returned nonzero; details withheld")
    return result.stdout

def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()

def owner_file(path, *, enforce_private=True):
    if path.is_symlink() or not path.is_file() or path.stat().st_uid != os.getuid():
        raise Refused("required local file missing, symlinked, or wrong owner")
    if enforce_private and path.stat().st_mode & 0o077:
        raise Refused("required private file permissions too broad")
    return path

def private_dir(path):
    if path.is_symlink():
        raise Refused("private directory is symlink")
    if not path.exists():
        path.mkdir(parents=True, mode=0o700)
    if not path.is_dir() or path.stat().st_uid != os.getuid() or path.stat().st_mode & 0o077:
        raise Refused("private directory owner/mode mismatch")
    return path

def write_new(path, content):
    if path.exists() or path.is_symlink():
        raise Refused("existing output preserved")
    flags = os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_NOFOLLOW
    fd = os.open(path, flags, 0o600)
    with os.fdopen(fd, "wb") as stream:
        stream.write(content)
        stream.flush()
        os.fsync(stream.fileno())

def manifest_verify(folder):
    manifest = json.loads(owner_file(folder / "manifest.json", enforce_private=False).read_text())
    if manifest.get("schema") != 1 or manifest.get("files") is None:
        raise Refused("unsupported recovery manifest")
    names = set(CLOUD_NAMES) - {"manifest.json"}
    if set(manifest["files"]) != names:
        raise Refused("recovery manifest file set mismatch")
    for name in names:
        item = manifest["files"][name]
        path = owner_file(folder / name, enforce_private=False)
        if path.stat().st_size != item["size"] or sha(path) != item["sha256"]:
            raise Refused("recovery file digest/size mismatch")
    return manifest

def google_temp_config(source, destination):
    source = owner_file(source)
    cfg = configparser.ConfigParser(interpolation=None)
    cfg.read(source)
    if (not cfg.has_section("MYPC")
        or cfg.get("MYPC", "type", fallback="") != "drive"
        or cfg.get("MYPC", "root_folder_id", fallback="") != ROOT_ID
        or not cfg.get("MYPC", "token", fallback="")):
        raise Refused("existing MYPC remote identity/token unavailable")
    fresh = configparser.ConfigParser(interpolation=None)
    fresh["RECOVERY"] = dict(cfg.items("MYPC"))
    fresh["RECOVERY"]["root_folder_id"] = ""  # Different root; original untouched.
    with destination.open("x") as output:
        os.chmod(destination, 0o600)
        fresh.write(output)

def rclone(command, config, *args, timeout=600):
    # Isolate the existing MYPC OAuth token; do not expose token in argv.
    env = {key: value for key, value in os.environ.items()
           if not key.startswith("RCLONE_")}
    return run(["rclone", "--config", config, command, *args], env=env, timeout=timeout)

def age_encrypt_passphrase(secret, output):
    if not sys.stdin.isatty() or not sys.stderr.isatty():
        raise Refused("interactive terminal required for recovery passphrase")
    # age obtains the passphrase from the terminal; plaintext travels in a pipe.
    run(["age", "-p", "-o", output], inp=secret, timeout=240)
    owner_file(output)
    if not output.stat().st_size:
        raise Refused("age output empty")

def age_open_passphrase(path):
    if not sys.stdin.isatty() or not sys.stderr.isatty():
        raise Refused("interactive terminal required for recovery passphrase")
    return run(["age", "-d", path], timeout=240)

def bootstrap_parse(raw):
    data = json.loads(raw)
    if data.get("schema") != 1:
        raise Refused("wrong encrypted bootstrap schema")
    for key in ("identity", "vault_email", "vault_master_password"):
        if not isinstance(data.get(key), str) or not data[key]:
            raise Refused("incomplete recovery bootstrap")
    if "AGE-SECRET-KEY-1" not in data["identity"]:
        raise Refused("invalid recovery identity")
    return data

def native_snapshot(vault, folder):
    script = vault / "scripts/backup.sh"
    owner_file(script, enforce_private=False)
    original = run(["git", "-C", vault, "show", VAULT_PIN + ":scripts/backup.sh"])
    if script.read_bytes() != original:
        raise Refused("backup owner code differs from reviewed pin")
    origin = run(["git", "-C", vault, "remote", "get-url", "origin"]).decode().strip()
    if origin not in (
        "https://github.com/Asyraf2003/vault.git",
        "https://github.com/Asyraf2003/vault",
    ):
        raise Refused("private vault repository identity changed")
    if not (Path.home() / "vaultwarden-data/db.sqlite3").is_file():
        raise Refused("live vault database unavailable")
    env = [
        "VAULT_REPO=" + str(vault),
        "VAULT_DATA_DIR=" + str(Path.home() / "vaultwarden-data"),
        "VAULT_BACKUPS_DIR=" + str(folder),
    ]
    run(["sudo", "-n", "env", *env, "bash", script], timeout=300)
    choices = list(folder.glob("vaultwarden-*.tar.gz.age"))
    if len(choices) != 1 or choices[0].is_symlink() or not choices[0].is_file():
        raise Refused("native encrypted snapshot ambiguous or missing")
    return choices[0]

def verify_native_age(snapshot, identity):
    run(["age", "-d", "-i", identity, "-o", "/dev/null", snapshot], timeout=300)

def state_root():
    # Parent XDG directories may normally be 0755; only recovery state is
    # secret-bearing and must be owned/0700. Never chmod shared ancestors.
    return private_dir(Path.home() / ".local/state/arch-blueprint/domain4-recovery")

def enroll():
    if os.geteuid() == 0:
        raise Refused("run as operator, no leading sudo")
    home = Path.home()
    mode = home / ".config/arch-blueprint/pc-mode"
    saved_mode = mode.read_bytes() if mode.is_file() else None
    identity = owner_file(home / "projects/arch-credentials/inputs/vault/identity.txt")
    credentials = owner_file(home / "projects/arch-credentials/inputs/credentials.json")
    config = owner_file(home / ".config/rclone/rclone.conf")
    vault = home / "projects/vault"
    data = json.loads(credentials.read_text())
    login = data["vault"]
    if not login.get("email") or not login.get("master_password"):
        raise Refused("old Vaultwarden account inputs unavailable")
    bootstrap = json.dumps({
        "schema": 1, "identity": identity.read_text(),
        "vault_email": login["email"],
        "vault_master_password": login["master_password"],
    }, separators=(",", ":")).encode("utf-8")
    bootstrap_parse(bootstrap)
    with tempfile.TemporaryDirectory(prefix="session-", dir=state_root()) as temp:
        folder = Path(temp)
        rconfig = folder / ".rclone-recovery.conf"
        google_temp_config(config, rconfig)
        rclone("lsd", rconfig, "RECOVERY:")  # No provider mutation.
        print("GOOGLE_RECOVERY_ROOT=PASS", flush=True)
        snapshot = native_snapshot(vault, folder)
        verify_native_age(snapshot, identity)
        print("FRESH_VAULT_SNAPSHOT=ENCRYPTED_AND_OPENABLE", flush=True)
        key_file = folder / "recovery-bootstrap.json.age"
        age_encrypt_passphrase(bootstrap, key_file)
        # Re-enter passphrase and independently prove the sealed bootstrap.
        unlocked = age_open_passphrase(key_file)
        if unlocked != bootstrap:
            raise Refused("passphrase roundtrip differs")
        del unlocked, bootstrap
        print("PASSPHRASE_SEAL=VERIFIED", flush=True)
        snapshot.rename(folder / "vaultwarden-data.tar.gz.age")
        shutil.copyfile(Path(__file__), folder / "recovery-tool.py")
        write_new(folder / "HOW-TO-RECOVER.txt", HELP.encode())
        names = set(CLOUD_NAMES) - {"manifest.json"}
        manifest = {
            "schema": 1, "created_utc": datetime.now(timezone.utc).isoformat(),
            "files": {
                name: {"sha256": sha(folder / name), "size": (folder / name).stat().st_size}
                for name in sorted(names)
            },
        }
        write_new(folder / "manifest.json", (json.dumps(manifest, indent=2) + "\n").encode())
        manifest_verify(folder)
        tag = datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:12]
        remote = "RECOVERY:" + REMOTE_PREFIX + "/" + tag
        rclone("mkdir", rconfig, remote)
        # Unique immutable run folder. Never delete/purge remote history.
        for name in CLOUD_NAMES:
            rclone("copyto", rconfig, folder / name, remote + "/" + name)
        for name in CLOUD_NAMES:
            sample = folder / ("readback-" + name)
            rclone("copyto", rconfig, remote + "/" + name, sample)
            if sha(folder / name) != sha(sample):
                raise Refused("Google Drive ciphertext readback differs")
        manifest_verify(folder)
        # Published ciphertext can be opened by the original identity. The
        # passphrase kit has already been proven equal to that identity.
        verify_native_age(folder / "readback-vaultwarden-data.tar.gz.age", identity)
        print("CLOUD_READBACK_AND_DECRYPT=PASS", flush=True)
        completed = folder / "COMPLETE.txt"
        write_new(completed, b"ARCH_BLUEPRINT_DOMAIN4=COMPLETE\n")
        rclone("copyto", rconfig, completed, remote + "/COMPLETE.txt")
        sample = folder / "readback-COMPLETE.txt"
        rclone("copyto", rconfig, remote + "/COMPLETE.txt", sample)
        if sample.read_bytes() != completed.read_bytes():
            raise Refused("complete marker readback differs")
        if mode.is_file() and mode.read_bytes() != saved_mode:
            raise Refused("PC mode changed during enrollment")
        receipt = state_root() / "latest-enrollment.json"
        payload = {
            "schema": 1, "result": "PASS",
            "drive_folder": REMOTE_PREFIX + "/" + tag,
            "encrypted_snapshot_sha256": manifest["files"]["vaultwarden-data.tar.gz.age"]["sha256"],
            "encrypted_bootstrap_sha256": manifest["files"]["recovery-bootstrap.json.age"]["sha256"],
            "pc_mode_unchanged": True,
            "git_source_unchanged": True,
        }
        # Atomic private receipt, no credentials.
        fd, path = tempfile.mkstemp(dir=state_root(), prefix=".domain4-")
        try:
            with os.fdopen(fd, "w") as stream:
                json.dump(payload, stream, indent=2)
                stream.write("\n")
            os.chmod(path, 0o600)
            os.replace(path, receipt)
        finally:
            Path(path).unlink(missing_ok=True)
        print("DOMAIN4_CLOUD_KIT=PASS", flush=True)
        print("DRIVE_LOCATION=My Drive/" + payload["drive_folder"], flush=True)
        print("OTHER_RECOVERY_INPUTS=GOOGLE_CREDENTIALS_AND_2FA_CODES_OFF_DEVICE", flush=True)

def safe_archive_extract(archive, parent):
    data_root = parent / "data"
    seen = set()
    with tarfile.open(archive, "r:gz") as stream:
        members = stream.getmembers()
        if len(members) > 100000:
            raise Refused("recovery archive has too many entries")
        for member in members:
            parts = PurePosixPath(member.name).parts
            if (not parts or parts[0] != "data"
                or PurePosixPath(member.name).is_absolute()
                or ".." in parts or not (member.isfile() or member.isdir())
                or parts in seen):
                raise Refused("unsafe archive path/type")
            seen.add(parts)
        for member in members:
            parts = PurePosixPath(member.name).parts
            dest = parent.joinpath(*parts)
            if member.isdir():
                dest.mkdir(mode=0o700, parents=True, exist_ok=True)
                continue
            dest.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
            with stream.extractfile(member) as src:
                if src is None:
                    raise Refused("archive member unreadable")
                fd = os.open(dest, os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_NOFOLLOW, 0o600)
                with os.fdopen(fd, "wb") as dst:
                    shutil.copyfileobj(src, dst, length=1024 * 1024)
    db = data_root / "db.sqlite3"
    if not db.is_file() or db.is_symlink():
        raise Refused("recovered database missing")
    with sqlite3.connect(db.resolve().as_uri() + "?mode=ro", uri=True) as conn:
        if conn.execute("PRAGMA integrity_check").fetchall() != [("ok",)]:
            raise Refused("recovered database integrity failure")
        users = conn.execute("SELECT count(*) FROM users").fetchone()[0]
        items = conn.execute("SELECT count(*) FROM ciphers").fetchone()[0]
        if users < 1 or items < 1:
            raise Refused("recovered vault missing original account/items")
    return data_root

def recover(folder):
    if os.geteuid() == 0:
        raise Refused("run as operator, no leading sudo")
    home = Path.home()
    folder = folder.expanduser().resolve()
    if not (folder / "COMPLETE.txt").is_file() or (folder / "COMPLETE.txt").read_bytes() != b"ARCH_BLUEPRINT_DOMAIN4=COMPLETE\n":
        raise Refused("cloud kit incomplete")
    manifest_verify(folder)
    secret = bootstrap_parse(age_open_passphrase(folder / "recovery-bootstrap.json.age"))
    target = home / "vaultwarden-recovered-domain4"
    if target.exists() or target.is_symlink():
        raise Refused("isolated restore destination exists; preserved")
    if target.parent.is_symlink() or not target.parent.is_dir() or target.parent.stat().st_uid != os.getuid():
        raise Refused("restore parent must be existing operator-owned directory")
    access = state_root() / "recovered-vault-login.json"
    if access.exists() or access.is_symlink():
        raise Refused("recovered vault credential file exists; preserved")
    with tempfile.TemporaryDirectory(prefix=".domain4-restore-", dir=target.parent) as tmp:
        temp = Path(tmp)
        identity = temp / "identity.txt"
        write_new(identity, secret["identity"].encode())
        archive = temp / "restored.tar.gz"
        run(["age", "-d", "-i", identity, "-o", archive,
             folder / "vaultwarden-data.tar.gz.age"], timeout=300)
        restored = safe_archive_extract(archive, temp)
        # Write the private login receipt before publishing the directory.
        write_new(access, (json.dumps({
            "email": secret["vault_email"],
            "master_password": secret["vault_master_password"],
        }) + "\n").encode())
        try:
            os.rename(restored, target)
        except Exception:
            access.unlink(missing_ok=True)
            raise
    print("DOMAIN4_OFF_GITHUB_RESTORE=PASS", flush=True)
    print("RESTORED_DATA=" + str(target), flush=True)
    print("PRIVATE_VAULT_LOGIN=" + str(access), flush=True)
    print("LIVE_VAULT_AND_GITHUB=UNCHANGED", flush=True)

def main():
    os.umask(0o077)
    if len(sys.argv) == 2 and sys.argv[1] == "enroll":
        enroll()
    elif len(sys.argv) == 3 and sys.argv[1] == "recover":
        recover(Path(sys.argv[2]))
    else:
        print("Usage: python3 scripts/domain4-recovery.py enroll | python3 recovery-tool.py recover <download-directory>", file=sys.stderr)
        return 64
    return 0

if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (Refused, OSError, ValueError, KeyError, sqlite3.Error,
            tarfile.TarError, json.JSONDecodeError) as exc:
        print("DOMAIN4_RECOVERY=REFUSED (" + type(exc).__name__ + "); existing data/credentials preserved", file=sys.stderr)
        raise SystemExit(1)
