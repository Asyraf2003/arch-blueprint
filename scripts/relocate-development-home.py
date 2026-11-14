#!/usr/bin/env python3
"""Move native developer state under projects/.tools, retaining exact home aliases."""
import argparse
import ctypes
import os
from pathlib import Path

NAMES=('.codex','.claude','.claude.json','.gemini','.agents','.android')

def relocate(home):
    root=home/'projects/.tools';root.mkdir(parents=True,mode=0o700,exist_ok=True);root.chmod(0o700)
    if root.is_symlink():raise RuntimeError('tool storage must be a native directory')
    lib=ctypes.CDLL(None,use_errno=True);exchange=lib.renameat2
    exchange.argtypes=[ctypes.c_int,ctypes.c_char_p,ctypes.c_int,ctypes.c_char_p,ctypes.c_uint]
    for name in NAMES:
        old=home/name;target=root/name.lstrip('.')
        if old.is_symlink():
            if old.resolve()!=target:raise RuntimeError('foreign existing alias: '+str(old))
            print(name+'=LINKED');continue
        if not old.exists():continue
        if target.exists() or target.is_symlink():raise RuntimeError('review existing destination: '+str(target))
        before=(old.stat().st_dev,old.stat().st_ino)
        if before[0]!=root.stat().st_dev:raise RuntimeError('cross-filesystem move refused')
        target.symlink_to(target)
        if exchange(-100,os.fsencode(old),-100,os.fsencode(target),2):
            error=ctypes.get_errno();target.unlink();raise OSError(error,os.strerror(error))
        if (old.stat().st_dev,old.stat().st_ino)!=before:raise RuntimeError('native identity differs')
        print(name+'=MOVED_SAME_INODE')
    (root/'.gitignore').write_text('*\n')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.parse_args()
    if os.geteuid()==0:raise SystemExit('Run as the native user')
    relocate(Path.home())
