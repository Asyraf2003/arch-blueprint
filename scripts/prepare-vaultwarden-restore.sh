#!/usr/bin/env bash
# Restore only into a separate owned directory; do not change the running server.
set -euo pipefail
set +x
umask 077
[[ $EUID != 0 ]] || { echo 'Run as asyraf, without sudo.' >&2; exit 1; }
if ! gh auth status --hostname github.com >/dev/null 2>&1; then
    gh auth login --hostname github.com --git-protocol https --web
fi
[[ $(gh api user --jq .login) == Asyraf2003 ]] || {
    echo 'GitHub account must be Asyraf2003; no data changed.' >&2; exit 1;
}
gh auth setup-git --hostname github.com
checkout_private() {
    local repo=$1 destination=$2 revision=$3 origin
    if [[ ! -e $destination ]]; then
        git clone --depth 1 "https://github.com/Asyraf2003/$repo.git" "$destination"
    fi
    [[ -d $destination/.git && ! -L $destination ]] || {
        echo 'Existing checkout path conflict; preserved.' >&2; return 1;
    }
    origin=$(git -C "$destination" remote get-url origin)
    [[ $origin == "https://github.com/Asyraf2003/$repo.git" ]] || {
        echo 'Wrong repository identity; preserved.' >&2; return 1;
    }
    [[ -z $(git -C "$destination" status --porcelain --untracked-files=no) ]] || {
        echo 'Private checkout has local edits; preserved.' >&2; return 1;
    }
    if ! git -C "$destination" cat-file -e "$revision^{commit}" 2>/dev/null; then
        git -C "$destination" fetch --depth 1 origin "$revision"
    fi
    if [[ $repo == vault ]] && git -C "$destination" merge-base --is-ancestor "$revision" HEAD && \
        git -C "$destination" diff --quiet "$revision" HEAD -- . ':(exclude)backups'; then
        echo 'VAULT_SOURCE=PINNED_CODE_WITH_RETAINED_BACKUP_HISTORY'
    else
        git -C "$destination" checkout --detach "$revision"
    fi
    chmod 700 "$destination"
}
mkdir -p "$HOME/projects"
private="$HOME/projects/arch-credentials"
vault="$HOME/projects/vault"
checkout_private arch-credentials "$private" b29e36b8ccec878b5cd274ab39cac8a25898d792
checkout_private vault "$vault" 173e218468b7bcb7ceacd3496e656b1f66cef6ca
chmod 600 "$private/inputs/vault/identity.txt" "$private/inputs/credentials.json"
state="$HOME/.local/state/vaultwarden-recovery"
expected=6c22379e7031fa299bccc37f71f2c97f6ff6f9c40db99d469fadfc23ab3554ec
source_archive="$private/frankenstein/vaultwarden/backups/$expected/vault.tar.gz.age"
archive="$state/archives/$expected/vault.tar.gz.age"
python3 - "$source_archive" "$archive" "$state" "$expected" <<'PY'
import hashlib,json,os,shutil,sys
from pathlib import Path
source,archive,state=map(Path,sys.argv[1:4]);expected=sys.argv[4]
assert source.is_file() and not source.is_symlink(), 'Archive missing'
assert hashlib.file_digest(source.open('rb'),'sha256').hexdigest()==expected, 'Archive hash differs'
for path in (archive,state):
    assert not any(p.is_symlink() for p in (path,*path.parents)), 'Symlink refused'
state.mkdir(parents=True,exist_ok=True,mode=0o700)
selection={'archive':'vault.tar.gz.age','archive_path':str(archive),'archive_sha256':expected}
record=state/'source.json'
if record.exists():
    old=json.loads(record.read_text())
    assert all(old.get(k)==v for k,v in selection.items()), 'Existing restore selection differs; preserved'
archive.parent.mkdir(parents=True,exist_ok=True,mode=0o700)
if archive.exists():
    assert hashlib.file_digest(archive.open('rb'),'sha256').hexdigest()==expected, 'Existing archive differs'
else:
    shutil.copyfile(source,archive);archive.chmod(0o600)
if not record.exists(): record.write_text(json.dumps(selection)+'\n');record.chmod(0o600)
print('SELECTED_BACKUP=2026-11-07T02:52:50Z')
print('ENCRYPTED_ARCHIVE_HASH=PASS')
PY
python3 "$vault/scripts/restore.py" restore "$archive" "$private/inputs/vault/identity.txt" \
    "$HOME/projects/infrastructure/vaultwarden/data" "$state/restore.json"
python3 - "$HOME/projects/infrastructure/vaultwarden/data/db.sqlite3" "$state/restore.json" <<'PY'
import json,sqlite3,sys
from pathlib import Path
if json.loads(Path(sys.argv[2]).read_text()).get('phase')=='ACTIVATED':
    print('RESTORE_SELECTION=OWNED_ACTIVE; activation step verifies the endpoint again')
    raise SystemExit(0)
with sqlite3.connect(Path(sys.argv[1]).resolve().as_uri()+'?mode=ro',uri=True) as db:
    assert db.execute('PRAGMA integrity_check').fetchall()==[('ok',)]
    users=db.execute('SELECT count(*) FROM users').fetchone()[0]
    items=db.execute('SELECT count(*) FROM ciphers').fetchone()[0]
    assert users>0 and items>0, 'Backup has no old users/items; server remains unchanged'
print('RESTORED_DATABASE=PASS')
print('RESTORED_USERS='+str(users))
print('RESTORED_ENCRYPTED_ITEMS='+str(items))
print('RUNNING_SERVER=UNCHANGED')
PY
