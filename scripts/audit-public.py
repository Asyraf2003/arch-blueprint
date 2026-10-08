#!/usr/bin/env python3
"""Local publication audit. Emit category/path/counts only, never matched values.

All reachable Git blobs (including all refs), current tracked/untracked/ignored
files, commit authors, and raw reachable object names are inspected. Heuristics
are deliberately review findings, not a certification that no secret exists.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess

RULES = {
    "private-key": rb"-----BEGIN (?:OPENSSH |RSA |EC |DSA |ENCRYPTED )?PRIVATE KEY-----",
    "provider-token": rb"(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,}|sk-(?:proj-|ant-)?[A-Za-z0-9_-]{25,}|AKIA[A-Z0-9]{16})",
    "password-hash": rb"\$[126y]\$[A-Za-z0-9./]+\$[A-Za-z0-9./]{20,}",
    "secret-assignment": rb"(?im)^\s*(?:psk|password2?|client_secret|access_token|refresh_token|aws_secret_access_key|_authToken)\s*[=:]\s*[\"']?[A-Za-z0-9_+/.-]{8,}",
    "credential-url": rb"https?://[^\s/:]+:[^\s/@]+@",
    "device-uuid": rb"(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b",
    "mac-address": rb"(?i)\b(?:[0-9a-f]{2}:){5}[0-9a-f]{2}\b",
    "personal-contact": rb"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}",
    "device-serial-field": rb"(?im)^\s*(?:serial(?:number)?|product_serial|board_serial|chassis_serial|machine-id)\s*[:=]\s*\S+",
    "public-key-identity": rb"(?:SHA256:[A-Za-z0-9+/]{40,}|ssh-ed25519 AAAA[A-Za-z0-9+/]+)",
}
PATTERNS = {name: re.compile(rule) for name, rule in RULES.items()}
HIGH_RISK = {"private-key", "provider-token", "password-hash", "secret-assignment", "credential-url"}
PRIVATE_NAMES = re.compile(r"(?:^|/)(?:\.env(?:\..*)?|id_(?:ed25519|rsa)|rclone\.conf|credentials|auth\.json|models/.*\.dat|system-connections/.*)$")


def git(*args: str) -> bytes:
    return subprocess.check_output(["git", *args])


def inspect(data: bytes, path: str) -> list[str]:
    findings = [name for name, pattern in PATTERNS.items() if pattern.search(data)]
    if PRIVATE_NAMES.search(path):
        findings.append("private-runtime-filename")
    if data[:2] == b"MZ" or path.lower().endswith((".exe", ".dll", ".scr", ".sys", ".icm", ".icc", ".cat")):
        findings.append("proprietary-license-review")
    if b"\x00" in data[:8192] and not findings:
        findings.append("binary-manual-review")
    return findings


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--output", type=Path, required=True, help="private external JSON report; never commit raw audit report")
    args = parser.parse_args()
    root = Path(git("rev-parse", "--show-toplevel").decode().strip())
    destination = args.output.resolve()
    if destination.is_relative_to(root):
        parser.error("audit output must stay outside the repository")
    findings = []
    files = set(git("ls-files", "-z", "--cached", "--others", "--exclude-standard").split(b"\0"))
    files.update(git("ls-files", "-z", "--others", "--ignored", "--exclude-standard").split(b"\0"))
    work_count = 0
    for raw in sorted(files - {b""}):
        relative = raw.decode(errors="replace")
        path = root / relative
        if not path.is_file() or path.is_symlink():
            continue
        work_count += 1
        for category in inspect(path.read_bytes(), relative):
            findings.append({"scope": "working-tree", "path": relative, "category": category})
    for relative in (".git/config",):
        path = root / relative
        if path.is_file():
            for category in inspect(path.read_bytes(), relative):
                findings.append({"scope": "git-metadata", "path": relative, "category": category})
    objects = []
    for line in git("rev-list", "--objects", "--all", "--reflog").splitlines():
        oid, _, path = line.partition(b" ")
        objects.append((oid.decode(), path.decode(errors="replace")))
    mapped = {oid for oid, _ in objects}
    for line in git("cat-file", "--batch-all-objects", "--batch-check=%(objectname) %(objecttype)").splitlines():
        oid, kind = line.decode().split()
        if kind == "blob" and oid not in mapped:
            objects.append((oid, "(unreachable or unmapped object)"))
    blobs = 0
    # One batch process, bounded output, no secret values serialized to the report.
    process = subprocess.Popen(["git", "cat-file", "--batch"], stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    assert process.stdin is not None and process.stdout is not None
    for oid, relative in objects:
        process.stdin.write((oid + "\n").encode())
        process.stdin.flush()
        header = process.stdout.readline().split()
        length = int(header[2])
        data = process.stdout.read(length)
        process.stdout.read(1)
        if header[1] == b"blob":
            blobs += 1
            for category in inspect(data, relative):
                findings.append({"scope": "git-history", "object": oid, "path": relative, "category": category})
    process.stdin.close()
    process.wait()
    # Author/committer identity is personal metadata, retained in every commit.
    identities = set(git("log", "--all", "--format=%an <%ae>|%cn <%ce>").splitlines())
    counts = Counter(f["category"] for f in findings)
    report = {
        "working_files": work_count, "history_blobs": blobs,
        "author_identity_variants": len(identities),
        "category_counts": dict(counts), "findings": findings,
        "limitations": "Heuristic full-local-object scan; no provider validity test or semantic/license certification. Object paths can be absent, and host secret stores are not inspected. False positives require review; absence of findings is not proof of no secrets.",
    }
    args.output.parent.mkdir(parents=True, exist_ok=True)
    args.output.write_text(json.dumps(report, indent=2) + "\n")
    args.output.chmod(0o600)
    print(json.dumps({k: v for k, v in report.items() if k not in {"findings"}}, indent=2))
    print(f"Private path/category report: {args.output}")
    if any(counts[c] for c in HIGH_RISK):
        print("REVIEW REQUIRED: high-risk heuristic matches (may include scanner/tests fixtures)")


if __name__ == "__main__":
    main()
