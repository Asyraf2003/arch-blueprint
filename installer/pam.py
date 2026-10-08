#!/usr/bin/env python3
"""Bounded semantic Howdy insertion; package anchors and password path retained."""
import os
from pathlib import Path
import re
import sys
import tempfile


def activate(text: str, service: str) -> str:
    anchor = "system-auth" if service == "sudo" else "system-local-login"
    lines = text.splitlines(keepends=True)
    anchors = [i for i, line in enumerate(lines)
               if re.fullmatch(rf"\s*auth\s+include\s+{anchor}\s*\n?", line)]
    if len(anchors) != 1:
        raise ValueError(f"{service}: absent/ambiguous native password anchor")
    index = anchors[0]
    if service == "login":
        gates = [i for i, line in enumerate(lines)
                 if re.match(r"\s*auth\s+\S+\s+pam_nologin\.so(?:\s|$)", line)]
        if len(gates) != 1 or gates[0] >= index:
            raise ValueError("login: nologin gate absent/ambiguous/misordered")
    howdy = [i for i, line in enumerate(lines)
             if not line.lstrip().startswith("#") and "pam_howdy.so" in line]
    if howdy:
        if howdy != [index - 1] or not re.fullmatch(
                r"\s*auth\s+sufficient\s+pam_howdy\.so\s*\n?", lines[howdy[0]]):
            raise ValueError(f"{service}: unexpected existing Howdy activation")
        return text
    lines.insert(index, "auth        sufficient      pam_howdy.so\n")
    return "".join(lines)


def apply(root: Path) -> None:
    # Validate BOTH candidates before writing either service.
    candidates = {}
    for service in ("sudo", "login"):
        path = root / service
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"{service}: require regular package-owned PAM file")
        candidates[path] = activate(path.read_text(), service)
    for path, content in candidates.items():
        if content == path.read_text():
            continue
        backup = path.with_name(path.name + ".pre-arch-blueprint")
        if not backup.exists():
            backup.write_bytes(path.read_bytes())
            backup.chmod(0o600)
        with tempfile.NamedTemporaryFile(dir=root, delete=False) as stream:
            stream.write(content.encode())
            stream.flush()
            os.fsync(stream.fileno())
            tmp = Path(stream.name)
        tmp.chmod(0o644)
        tmp.replace(path)
    directory = os.open(root, os.O_DIRECTORY)
    os.fsync(directory)
    os.close(directory)


if __name__ == "__main__":
    apply(Path(sys.argv[1]))
