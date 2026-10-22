# Drive personal-file copy

The operator's22October2026 policy replaces the earlier whole-home encrypted
upload. The existing `ds`, systemd units and root helper remain the lifecycle
owners. The current implementation/proof/deployment state is in CURRENT_STATE.

## Data boundary

| Selected user's local source | My Drive destination |
| --- | --- |
| `~/media` | `mypc/media` |
| `~/document` | `mypc/documents` |
| `~/download` | `mypc/downloads` |

Local names are the operator's existing document/download names; media was
explicitly added when absent. The selected account/home comes from the public
operator profile and NSS, not a hard-coded username. The three sources are
fixed: the helper never copies the whole home, `.ssh`, projects or other siblings.

Destinations contain original file contents and names, with empty directories
preserved where supported. No archive, compression or crypt remote wraps these
copies. `rclone copy` retains destination-only files after local deletion; a
later same-path edit can update its remote copy. This is not an independent
version-history guarantee. Legacy `mypc/docs`, other folders and old encrypted
backups are left untouched. Symlinks are neither followed nor serialized.

Upload is not restore. Drive → fresh-target restoration is a separate ordered
recovery integration and must be proven before claiming personal data restored.
Android/PC secret recovery also has its own encrypted package, outside these trees.

## Native owners and inputs

- `desired/host/zenbook/bin/ds` → `~/.local/bin/ds` through the installer mapping;
  the existing workstation may have its controller at another accepted CLI path.
- `desired/host/zenbook/systemd/user/drive-sync.service` and `.timer` → selected
  user's `~/.config/systemd/user/`, user-owned0644.
- `desired/host/zenbook/libexec/arch-drive-sync` → `/usr/local/libexec/arch-drive-sync`,
  root-owned0755.
- `desired/host/zenbook/sudoers/arch-drive-sync` → root-owned0440 drop-in, rendered
  for the selected user by the existing payload owner.
- `/root/.config/rclone/rclone.conf` remains private provider state; its `ArchClone`
  must be a plain `drive` remote in My Drive. The helper explicitly selects the
  My Drive root, overriding a legacy `root_folder_id`. A shared-drive remote or
  crypt/alias replacement is refused. The old crypt section may remain for old data.

The installer restores user/root rclone files separately, permits native OAuth
token refresh and still refuses other configuration drift, including any legacy
crypt passwords. A crypt section is no longer required for raw Drive access.
Credentials are not printed or copied into Blueprint.

## Execution and failures

`ds on` and `ds now` prepare missing source directories as the invoking user,
then use the existing native unit path. They do not replace existing files or
symlinks and do not enable the timer across boots. `ds off` stops both units.
Timer cadence remains unchanged:5seconds after activation, then1minute after a
completed invocation, with5second accuracy.

The root helper accepts no arguments. It checks profile/NSS agreement and the
plain-Drive provider boundary before copying. One flock covers all three trees;
a concurrent invocation reports SKIPPED rather than claiming another copy passed.

Each folder reports PASS or FAIL. Missing/symlinked sources and provider failures
do not cancel independent folder copies. The final counts and nonzero result
identify partial failure. The lock/helper/units do not delete local or remote data.
Provider success is scoped transfer evidence; final reconstruction also verifies
the actual restored data and applications.

## Verification and migration

`tests/test-drive-sync.py` exercises native rclone with a temporary local alias:
raw bytes/structure, exclusion of home siblings and symlinks despite conflicting
environment flags, deletion retention, legacy preservation, per-folder provider
failure, source refusal, concurrent lock, redacted config rejection and user-only
directory preparation. This never uploads to a real account or touches host units.
The Drive workflow runs those native checks and ShellCheck. Installer identity
and private recovery tests verify NSS binding and plain-Drive restoration.

Existing full-home shell proof is historical and does not certify this new policy.
Before host activation, verify the exact previous files/owner state, retain owned
backups and install only this owner's reviewed payloads. Reload units without
silently enabling the timer. Do not delete/migrate old cloud data as part of apply.

On22October, the old uploader was observed running and stopped. A temporary user
drop-in `90-blueprint-policy-hold.conf` holds that old service behind an absent
ready path because the existing PC session hook can start the timer again.
CURRENT_STATE records the exact hold/marker paths. Remove only that owned hold
after the new helper is installed and verified; creating the marker while the
old helper remains is not a valid migration. No new owner is activated merely
because source tests pass. Reuse the prior state on bounded rollback, retaining
the hold if rollback would restore the superseded full-home uploader.

Native semantics: [rclone copy](https://rclone.org/commands/rclone_copy/) and
[local symlink handling](https://rclone.org/local/#symlinks).
