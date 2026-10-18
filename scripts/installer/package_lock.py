#!/usr/bin/env python3
"""Recover an abandoned native pacman lock after installer target identity checks."""
import os
from pathlib import Path
import stat
import sys


class LockRefused(ValueError):
    """A fixed, nonsecret diagnostic owned by this installer."""


def recover(root, proc=Path('/proc')):
    root, proc = Path(root), Path(proc)
    lock = root / 'var/lib/pacman/db.lck'
    try:
        before = lock.lstat()
    except FileNotFoundError:
        return False
    # Never follow a target path into another filesystem's package database.
    for parent in (lock, *lock.parents):
        if parent.is_symlink():
            raise LockRefused('symlink in package lock path')
        if parent == root:
            break
    if (not stat.S_ISREG(before.st_mode) or before.st_uid != os.geteuid()
            or before.st_nlink != 1 or before.st_size != 0):
        raise LockRefused('unexpected package lock metadata')
    if not proc.is_dir():
        raise LockRefused('process inspection unavailable')
    # Official ISO provisioning uses pacman/pacstrap. Refuse other common native
    # package frontends too; uncertainty must not permit concurrent transactions.
    managers = {'pacman', 'pacstrap', 'arch-chroot', 'yay', 'paru', 'pamac',
                'pamac-daemon', 'packagekitd'}
    for process in proc.iterdir():
        if not process.name.isdecimal():
            continue
        try:
            name = (process / 'comm').read_text().strip()
        except FileNotFoundError:
            continue  # Process exited during inspection.
        if name in managers:
            raise LockRefused('package process still active; retry after it exits')
    after = lock.lstat()
    identity = lambda s: (s.st_dev, s.st_ino, s.st_mode, s.st_uid, s.st_nlink,
                          s.st_size, s.st_mtime_ns, s.st_ctime_ns)
    if identity(before) != identity(after):
        raise LockRefused('package lock changed during inspection')
    lock.unlink()
    return True


if __name__ == '__main__':
    try:
        if len(sys.argv) != 2 or os.geteuid() != 0:
            raise LockRefused('requires root and validated target root')
        if recover(sys.argv[1]):
            print('PACMAN_LOCK=RECOVERED (abandoned empty target lock)')
    except (OSError, ValueError) as error:
        # Provider exception bodies can contain arbitrary content; do not print.
        detail = str(error) if isinstance(error, LockRefused) else 'cannot inspect package lock safely'
        print(f'PACMAN_LOCK=REFUSED: {detail}', file=sys.stderr)
        sys.exit(1)
