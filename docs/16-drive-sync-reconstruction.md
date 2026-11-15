# mypc Google Drive synchronization

Operator decision,9November2026: use lowercase local folder names and sync
**only** `media`, `music`, `pictures`, `documents`, `videos`, `downloads`, and
`templates`, in **both directions**. This supersedes the initial8November
three-folder/capitalized layout. The14November compact-home decision keeps the
same seven Drive children and IDs while nesting their local counterparts as below.

The dedicated [mypc folder](https://drive.google.com/drive/folders/1b95ayLXQ00VqYEUof1VO0TElfQFQTTf0)
retains its existing root identity. Its seven selected children were read back:

| Local directory | MYPC child | Drive ID |
| --- | --- | --- |
| `~/media` | media | `1qnac2hzPSUxdNxLj9U5CF_W5R8vSmvMi` |
| `~/media/music` | music | `12sFuHd3e0BhizWlHotQDtA283j5IKfjO` |
| `~/media/pictures` | pictures | `1Mc4EX3163_41TmhD-67VY-4Qae0A-G6v` |
| `~/documents` | documents | `1Vkp6T9XiLUGLSXL796Y5b71gvFfofRzm` |
| `~/media/videos` | videos | `1RUCe2jzp6Chz1xDDQ4pU1X0UkwOkpRWO` |
| `~/downloads` | downloads | `1FYg4zkkWA7FjZlJ7f_z7ndfkeigHK4uH` |
| `~/documents/templates` | templates | `1LEk6BmknUSU0lgar0ty1KNX6R99xp-IK` |

The three original children were renamed in place, preserving their IDs and
contents; four new children were created. Projects, tools, private Vaultwarden
state and bin remain outside this sync scope. Personal desktop/public files now
live inside documents. Hidden `.history` remains backup bookkeeping.

Parent media excludes its music/pictures/videos subtrees; documents excludes
templates. Each child keeps its independent pair and history. The owner refuses
exclusion if an accepted parent listing previously owned that subtree. Relocated
pairs reuse byte-identical accepted native rclone listings under the new path's
session name, preserving the originals. No established pair is resynced or reseeded.
The native layout dry-run and normal production sync passed7/7 on14November;
isolated real-rclone tests also cover bidirectional edits and recoverable deletion
after relocation. The watcher obtains its three parent roots from the same owner.

Copilot + G toggles timer intent even after a failed transfer. Job health is shown
separately by ds status/info pc. Native ON/OFF/ON dispatch passed with scheduling
restored ON. No Google identity, folder ID or stored history was reset.

The root display name is now `mypc`; the internal rclone remote remains `MYPC`.
Identity comes from the existing folder ID, not its display name. Historical
archives and other roots are not moved, merged, renamed or erased.

## Ownership and reconstruction

`desired/host/zenbook/drive-sync/mypc-sync` is installed to
`~/.local/bin/mypc-sync`. The existing `drive-sync.service`, `drive-sync.timer`
and `ds` interface remain the lifecycle boundary; the service now runs as the
operator, without root. Native systemd owns scheduling. The existing one-minute
timer is preserved. The later 12 November operator decision supersedes the PC-mode on/off coupling: MYPC sync runs in both AI and default; other automatic owners, including Vaultwarden backups, remain mode-controlled. A recursive inotify watcher
additionally requests sync after about5 quiet seconds of local file changes;
Drive-origin changes are discovered by the one-minute timer. Transfer duration
and provider latency still apply. `inotify-tools` is a native dependency.
The timer starts/stops the watcher, so `ds off` also stops event-driven uploads.
Openbox autostart applies the saved PC mode (`ai` by default) through `ds` on
every `startx`; it does not invoke unrelated missing PC providers.
Native whole-host reconciliation
must not report this new runtime GREEN before independent Google transfer proof.

For a fresh reconstruction, run the file-only installer:

```bash
bash scripts/setup-mypc-sync.sh
bash scripts/setup-mypc-sync.sh verify
```

Host composition now delegates its apply/verify steps to this same installer.
The default action remains `apply`; `verify` only checks installed content and
permissions, without requiring Google login or an initialized sync pair.
It supplies the helpers, ds and three units, creates missing selected local directories, verifies
installed bytes/modes, and retains replaced files under
`~/.local/state/arch-blueprint/mypc-sync/install.*`. It does not reload or activate
the manager or modify tokens/listings. An unchanged reapply creates no new backup.
It also installs the canonical lowercase native XDG user-directory
preferences, including the existing projects preference, so applications use
`documents`/`downloads`/etc. without adding those other paths to MYPC.
It applies the startup entry with the existing guarded autostart
pilot and receipt when updating an existing entry; a fresh HOME receives the
canonical startup file directly. When replacing an existing active job, stop its timer and service
before installing. Stop the watcher as well. **An existing working pair needs
no connect/init/resync for this history-policy update**; preserve its receipts
and listings. The bounded update replaces only the helper after saving its old
bytes, verifies a dry run and normal run, then restores the prior timer/watcher
state. Do not run a whole host reconcile for this change.

Only a fresh, not-yet-initialized reconstruction uses the following native
activation sequence; it is not an upgrade recipe for the current working pair:

```bash
systemctl --user stop drive-sync.timer drive-sync-watch.service drive-sync.service
systemctl --user daemon-reload
mypc-sync connect
mypc-sync init
mypc-sync dry-run
ds on
```

`connect` opens Google's OAuth flow for the dedicated `MYPC` remote, rooted by
the exact existing folder ID. Credentials remain in the private user rclone config,
mode 0600, outside Git. It refuses to overwrite an unrelated remote with the same
name and suppresses config-create output containing tokens. The connected Drive
plugin's authorization does not supply a token to the laptop's rclone process.

For a headless reconstruction, use the upstream [SSH callback tunnel](https://rclone.org/remote_setup/#configuring-using-ssh-tunnel)
on port53682 and open the printed localhost authorization URL in the operator's
browser. OAuth completes in the fresh target; do not copy the old machine's
profile/token. In an isolated VM, hold its sync timer/watcher/service and verify
the seven existing child IDs read-only before the existing synthetic Drive
fixture (`tests/native-mypc-history.py --isolated-drive-fixture`). The fixture
uses a new `.history/.domain2-fixtures/history-UUID` subtree and separate local
HOME/listings; its PASS does not mean personal data or production pairs were restored.

## Two-way behavior and recovery

This uses upstream [rclone bisync](https://rclone.org/bisync/), installed version
1.76.0. A new pair requires explicit `init`; normal scheduled runs never silently
resync missing/broken state. Each pair keeps its listings outside cache under
`~/.local/state/arch-blueprint/mypc-sync/<folder>/`. Do not erase these listings as
routine cache cleanup.

Initial union uses `--resync-mode newer`. Thereafter, a change or deletion on
either side propagates to the other. Concurrent edits choose the newer version
and keep the other as a numbered conflict copy.

Before each bisync, native `rclone copy --compare-dest` retains Drive versions
that differ from or are absent locally in
`~/.history/mypc/<folder>/<UTC timestamp>/drive/`. Unchanged files are skipped.
Thus a locally deleted file's available Drive copy is present locally before
the deletion propagates. Remote edits/new files are also archived; this does
not recover an unsynchronized local edit that disappeared before reaching Drive.
An archive failure prevents that pair's bisync. A dry run only previews both steps.
The archive copy uses `--no-update-dir-modtime`: rclone1.76 otherwise attempts
to set timestamps on missing archive directories when every nested file was
skipped through compare-dest. The nested unchanged-directory case reproduces
`chtimes: no such file or directory` without this flag and passes with it.
This affects archive directory metadata only; file times and bisync keep their
normal behavior. Fifteen isolated real-rclone tests now cover this regression.

There is no remote backup-dir2 in the new policy: rclone explicitly uses
`--drive-use-trash=true`. Local deletions therefore reach Drive Trash after the
local archive. A file deleted in Drive stays in Drive Trash and is removed
locally; its local counterpart is additionally retained at the sibling
`<UTC timestamp>/local/` backup-dir1. `.history` is outside the seven synchronized
roots, so it is never uploaded back. Existing state `history/` and remote
`MYPC:.history/` archives remain untouched. There is no history pruning.

All seven selected local paths must exist and must not be symlinks. Both sides need the
`.mypc-access` file; normal runs do not recreate it. Bisync retains its 50-percent
deletion limit and uses `--resilient --recover --max-lock 2m`. Failures remain
nonzero; the helper never adds `--force` or automatic `--resync`. Native Google
Docs/Sheets/Slides are skipped; this scope synchronizes stored files. Symbolic
links in selected trees or history roots are refused before transfers. These choices prevent synchronization from reaching
other directories through a link.

Use `ds off` to stop periodic and event-driven work; `ds now` requests one normal run;
`mypc-sync dry-run` previews an initialized pair. Check `mypc-sync status` and
`journalctl --user -u drive-sync.service`. An initialized receipt is not evidence
that the latest scheduled transfer succeeded. A hard bisync abort requires
review of both sides and retained history before any manual resync.

The old root `arch-drive-sync` helper/sudoers remain historical payloads until a
separate cleanup; the new service no longer calls them. Their prior private
`ArchBackupCrypt` credentials are not required for MYPC. Do not restore the old
service to an active timer unless the operator explicitly selects that old
whole-home upload again. Data rollback uses the retained histories, not a
configuration rollback followed by an automatic resync.

## Current proof

Cloud folder creation/readback and file materialization PASS. Seven real-rclone
tests with isolated local providers PASS: both-way updates, both-way deletions
with history, conflict preservation, missing-access/missing-directory refusal,
mass-deletion protection, and initialization/state guards. These isolated tests
remain distinct from native provider proof.

Native8November proof: the operator completed Google OAuth, all three initial
unions and dry runs, and the native service returned PASS for all three pairs.
Final activation reported an active timer; repeated service journal completions
prove the periodic path. Disposable stored-file creates and edits were verified
PC-to-Drive and Drive-to-PC. Deletions in both directions also propagated; the
synced directory was cleaned of fixtures, and deleted counterparts remained
recoverable in the configured histories. Google file IDs can change after a
PC edit because the previous Drive object moves into `.history`; rediscover
the live file under the correct parent instead of reading its archived old ID.
Reboot/session persistence remains a separate observation.

Current credential follow-up: rclone1.76 and
[upstream Drive documentation](https://rclone.org/drive/#making-your-own-client-id)
warn that the shared Google client ID is being retired during2026. Current
OAuth/transfers passed. Create a personal Google Cloud OAuth client for long-term
continuity and reconnect this same remote; keep its client secret/token private
and preserve the root ID and bisync listings. This is a credential follow-up,
not permission to reset a working pair or silently resync it.

## Lowercase migration

Rclone listing identities include both endpoint paths. After the operator's
local rename and matching Drive child rename, these are newly named pairs;
explicit `mypc-sync init` establishes their initial unions/listings. Normal
`run` never resyncs automatically. The old capitalized state directories and
history remain retained, with a transition snapshot under
`~/.local/state/arch-blueprint/mypc-sync/before-lowercase-seven-*`. That snapshot
includes old listing receipts, XDG preferences and the before/after Drive IDs.
It is not a reason to reset a working lowercase pair on subsequent runs.

Eight historical isolated real-rclone tests cover the exact seven-folder bidirectional
scope, excluded home data, legacy receipt retention, update/conflict/delete
history, missing-marker/folder refusal, deletion limit and initialization guards.

Native9November proof: all seven lowercase pairs initialized, and a subsequent
normal service run returned PASS for every pair with Result=success/exit0.
The existing timer and recursive watcher are active again. Drive readback
observed the access marker in each child; native XDG lookup resolves the
standard user directories to their lowercase paths.

11 November policy proof: fourteen isolated real-rclone tests PASS, including
archive-before-delete, archive-failure refusal, renames both ways, excluded
history, corrupt listings, symlinks, dry-run and an existing-pair policy upgrade
without reinitializing listings or discarding legacy history. An opt-in native
fixture under a random child of the existing root's `.history/.domain2-fixtures`
also PASS: real Drive create/edit/rename in both directions, local recovery copy
before delete propagation, actual Drive Trash for local deletion, Drive deletion
remaining in Trash while its local counterpart disappears, and unchanged root ID.
Its local files/state are separate from production. The test initially used a
directory `--stat` response without ID; parent directory listing corrected the
metadata read and the same retained fixture completed without repeating passed work.

Run native proof only with explicit synthetic-fixture intent:

```bash
python3 -B tests/native-mypc-history.py --isolated-drive-fixture
```

Operator recovery: use `mypc-sync status`, `ds now`, and the service journal as
above; inspect versions with `ls -lt "$HOME/.history/mypc/documents"`. Select the
desired `drive/` or `local/` version and copy it back deliberately, without
overwriting a newer file. For a Drive deletion, restore the file from Google
Drive Trash, then let the existing timer discover it or request `ds now`.

## Archive-first full-delete policy (12 November 2026)

The previous `--max-delete 50` blocked legitimate changes such as removing six of
seven pictures. Normal incremental bisync now uses `--max-delete 100` **without**
`--force` or `--resync`, while preserving the existing access marker,
receipt/listing identity, symlink/permission checks, and previous history.

Each pair must complete the pre-change remote archive to
`~/.history/mypc/<folder>/<timestamp>/drive/` **before** bisync begins.
Bisync's `--backup-dir1` archives displaced local files under
`.../<timestamp>/local/` when the deletion/overwrite originates in Drive.
No archive, no destructive propagation for that pair. The Drive Trash policy
remains unchanged. A failed pair reports BLOCKED; other healthy folder pairs
continue, and the job exits nonzero overall to remain observable.

This supports deleting 100% of **user files** on either side while retaining
the access marker. The marker is an integrity sentinel: intentionally deleting
it, a missing source root, an unreadable remote, corrupt pair receipts/listings,
or an archive failure still fails closed. Restoring a failed marker/receipt is
not an automatic resync operation.

Recovery guarantee is **last observable/synchronized versions**, not arbitrary
local writes created and destroyed between watcher polls. Concurrent edits,
history disk exhaustion, remote access failures, and cloud API behavior cannot
be treated as an unconditional snapshot service. The design does not claim
zero-latency or comprehensive filesystem-version history.

Upgrade an existing pair by validating isolated real-rclone tests first, then
deploying the single MYPC helper with a protected old-binary copy and starting
only the prior active units. Do not run `mypc-sync init`, clear any rclone
listings or force a resync. A native test deleting all synthetic user files
in both directions and verifying `.history` is the release gate before
enabling automatic retries against the real seven pairs.

## PC-mode independence (later 12 November 2026 decision)

`pc` starts `drive-sync.timer` in both `ai` and `default` modes without
changing the Vaultwarden backup policy. The seven local directories remain
available offline and reconcile over Google Drive after connectivity returns.
The existing one-minute polling and five-second local-event debounce remain;
neither guarantees instant remote visibility. Manual `ds off` is still
available for maintenance, but starting PC-mode setup again reenables sync.
Deploy the reviewed `pc` and MYPC helper together only after the real-rclone CI
and isolated native Google Drive archive/trash fixture pass. Never reinitialize,
clear historical listings, or force resync established production pairs.
