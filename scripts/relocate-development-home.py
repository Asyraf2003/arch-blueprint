#!/usr/bin/env python3
"""Move native developer state under projects/.tools, retaining exact home aliases."""
import argparse
import ctypes
import os
from pathlib import Path

NAMES=('.codex','.claude','.claude.json','.gemini','.agents','.android')

def relocate(home):
    root=home/'projects/.tools'
    if root.is_symlink():raise RuntimeError('tool storage must be a native directory')
    root.mkdir(parents=True,mode=0o700,exist_ok=True);root.chmod(0o700)
    lib=ctypes.CDLL(None,use_errno=True);exchange=lib.renameat2
    exchange.argtypes=[ctypes.c_int,ctypes.c_char_p,ctypes.c_int,ctypes.c_char_p,ctypes.c_uint]
    for name in NAMES:
        old=home/name;target=root/name.lstrip('.')
        if old.is_symlink():
            if old.resolve()!=target:raise RuntimeError('foreign existing alias: '+str(old))
            if not target.exists() and name!='.claude.json':target.mkdir(mode=0o700)
            print(name+'=LINKED');continue
        if not old.exists():
            if name=='.claude.json' and not target.exists():continue
            if not target.exists():target.mkdir(mode=0o700)
            if target.is_symlink() or target.stat().st_uid!=os.getuid():raise RuntimeError('foreign native storage')
            old.symlink_to(target);print(name+'=LINKED');continue
        if target.exists() or target.is_symlink():raise RuntimeError('review existing destination: '+str(target))
        before=(old.stat().st_dev,old.stat().st_ino)
        if before[0]!=root.stat().st_dev:raise RuntimeError('cross-filesystem move refused')
        target.symlink_to(target)
        if exchange(-100,os.fsencode(old),-100,os.fsencode(target),2):
            error=ctypes.get_errno();target.unlink();raise OSError(error,os.strerror(error))
        if (old.stat().st_dev,old.stat().st_ino)!=before:raise RuntimeError('native identity differs')
        print(name+'=MOVED_SAME_INODE')
    (root/'.gitignore').write_text('*\n')
    # Preserve the existing shared skill after the AI repository's reviewed move.
    skill=home/'.agents/skills/objective-evaluation'
    target=home/'projects/ai/ai-thinking/skills/objective-evaluation'
    previous=home/'projects/ai-thinking/skills/objective-evaluation'
    if target.is_dir() and (not skill.exists() or skill.is_symlink()):
        if skill.is_symlink() and os.readlink(skill) not in (str(previous),str(target)):
            return  # An unrelated operator-selected skill is not ours to repoint.
        skill.parent.mkdir(parents=True,exist_ok=True)
        temporary=skill.with_name('.objective-evaluation.link')
        if temporary.exists() or temporary.is_symlink():raise RuntimeError('skill staging link already exists')
        temporary.symlink_to(target);os.replace(temporary,skill)
        print('objective-evaluation=CANONICAL_AI_PROJECT')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.parse_args()
    if os.geteuid()==0:raise SystemExit('Run as the native user')
    relocate(Path.home())
