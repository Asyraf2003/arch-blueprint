# Local Workflow Scripts

Status: LOCAL WORKFLOW PAYLOADS GREEN/CLOSED — maintenance/update capability GREEN/CLOSED.

## Live inventory classification

Current roots:
- `~/bin`: regular user-owned directory;
- `~/.local/bin`: regular user-owned directory.

No inspected local script is owned by pacman.

### Promoted operator-authored payloads

The following exact current scripts are required by already accepted desktop/session behavior and are promoted host-scoped for the first Zenbook reconstruction:

- `~/.local/bin/secure-launch` → `desired/host/zenbook/bin/secure-launch`;
- `~/.local/bin/ds` → `desired/host/zenbook/bin/ds`.

They remain host-scoped for the first clean reconstruction proof. Portable extraction is deferred until a concrete second-host requirement justifies it.

### Screenshot migration (2026-11-10)

- `Print`: `flameshot full --path ~/pictures`, automatic PNG save to the operator's lowercase pictures directory without Save As.
- `Shift+Print`: `flameshot gui`, interactive region capture and annotation.
- The old `~/bin/ss` script and `xfce4-screenshooter` are no longer desired reconstruction inputs.
- `flameshot` is permitted for guest Openbox through `guest/features.json`. Live package/script cleanup and physical-key proof are separate from repository implementation.

### Provider/generated entries

Do not copy these as operator-authored payloads:

- `~/.local/bin/codex` is a symlink into the Codex standalone installation under `~/.codex/packages/standalone/...`;
- `~/.local/bin/rembg` is a symlink into a pipx-managed virtual environment.

These must be reconstructed by their owning installer/provider workflow.

### Backup residue

The files:
- `secure-launch.bak-20260918-090657`;
- `secure-launch.bak-chatgpt`;
- `secure-launch.bak-pre-libsecret`

are backup artifacts and are not canonical reconstruction intent.

### Android launcher excluded from initial baseline

Live evidence established:
- `hyprctl=ABSENT`;
- current window-manager process is Openbox;
- no Hyprland process/session is active.

The existing `~/bin/android` script therefore contains stale Hyprland-specific behavior.

Operator explicitly excluded the Android/Waydroid PC ecosystem from the initial reconstruction baseline.

Decision:
- do not adapt or promote `~/bin/android`;
- canonical Openbox shortcut invoking it was removed;
- operator later approved full Steam/Waydroid discard;
- live `~/bin/android`, Waydroid packages/runtime/data, and Steam packages/data were removed and proven absent;
- optional Waydroid support may return later as a separate application/experiment boundary.

### Remaining ~/bin script classification

Live content for the previously observed remaining scripts was reviewed on 2026-09-20.

Operator intent:

**KEEP capability / continue toward reconstruction ownership**
- `bat` — Zenbook battery charge-threshold helper; host-specific candidate;
- `bt` — Bluetooth workflow helper;
- `maria` — local MariaDB/PHP-FPM/nginx stack helper;
- `pc-health` — read-only RAM/zram/storage/NVMe health helper;
- `sai` — Git pull/push convenience helper;
- `wifi` — NetworkManager Wi-Fi helper; current implementation contains Zenbook interface-specific behavior;
- `helpme` — keep the help/manual capability, but the current live payload is stale Hyprland-era content and is **not** promoted as-is. A later Openbox-aligned payload must be derived from current accepted behavior.

**Maintenance/update closure**
- the old `clean-system` and `update` payloads remain historical live residue and are not canonical reconstruction intent;
- the old `update-pc` implementation is superseded;
- canonical command: `desired/host/zenbook/bin/update-pc`;
- live target: `~/bin/update-pc`;
- deployment pilot: `pilot/update-pc.sh`.

Accepted maintenance policy:
- sync `arch-blueprint` with `git pull --ff-only` before package mutation;
- require a clean `main` working tree;
- treat `~/bin` as the managed operator-script directory boundary rather than a per-file whitelist;
- automatically detect new and modified regular executable files under `~/bin`;
- keep historical/redundant live residues explicitly excluded; `ds` and `secure-launch` remain separately mapped because their accepted live targets are under `~/.local/bin`;
- never reverse-promote provider/generated/root-owned/historical state;
- if the same run pulls a change to a managed canonical path, fail closed rather than overwrite it from stale live state;
- when drift exists, report a compact path summary and offer `l`=detail, `y`=promote+push, `n`=skip promotion and continue package update;
- validate promoted candidates, commit, and push them before package mutation;
- after a successful `~/bin` promotion, refresh the generated directory-batch receipt only after canonical/live equality is proven;
- if validation, push, or receipt proof fails, package update does not start;
- system/AUR update uses `yay -Syu --devel`;
- `pacman -Qdtq` is report-only and never automatic removal authorization;
- package-cache policy is `installed:0`, `uninstalled:0`;
- targeted user cache cleanup is limited to thumbnails and Mesa shader cache;
- journal vacuum is optional through `--journal-days N`;
- a per-user runtime lock prevents concurrent executions;
- every run ends with a concise PASS/FAIL summary.

Deployment/runtime proof on 2026-09-21:
- hardened directory-aware `update-pc` was materialized to live and passed candidate validation;
- runtime detected new `~/bin/laptop-hardware-snapshot` automatically as one NEW managed drift;
- operator selected `y`; promotion validation passed, commit `ac8a029` was pushed, and the new canonical file was created mode 100755;
- proof-only receipt refresh then established canonical batch = live batch = receipt:
  `sha256:f0ef03580e7908504a79fbc7c187439cc168896f5827cc50821d42eb067d7607`;
- runtime summary: `DRIFT_DETECTED=1`, `PROMOTION_ACTION=PROMOTE`, `PROMOTED_PATHS=1`, `ORPHANS_REPORTED=0`, package cache policy 0/0, targeted user cache cleanup PASS, final `UPDATE_PC=PASS`.

The existing `update` wrapper may still invoke `~/bin/update-pc` on the current machine, but that wrapper is not canonical reconstruction intent. Reconstruction needs only the canonical `update-pc` command.

**EXCLUDE from reconstruction intent as historical/redundant residue**
- `hypr-session-init` — Hyprland-specific session environment/service behavior;
- `livewp` — Hyprland/hyprpaper/mpvpaper workspace-wallpaper workflow;
- `startx.hyprland-backup` — Hyprland launcher backup;
- `startx` — redundant wrapper that only execs `/usr/bin/startx`; canonical `.xinitrc` and `openbox-session-start` already own the session path.

Presence of excluded files on the current machine is historical state only. Classification does not itself authorize live deletion.

## Dependency notes

- `secure-launch` depends on PAM services, `pamtester`, `rofi`, and application providers. This document owns the launcher payload, not those external boundaries.
- Screenshot shortcuts use the native `flameshot` package directly; `ss`/`xfce4-screenshooter` are retired from canonical desired state.
- `ds` depends on user units `drive-sync.timer` and `drive-sync.service`. Promoting the wrapper does not declare those units GREEN; their service boundary remains separately owned.

### Kept payload dependency closure

Live dependency proof for `bat`, `bt`, `maria`, `pc-health`, `sai`, and `wifi` is CLOSED:
- shell syntax: PASS for all six;
- directly invoked command owners were identified from live package ownership;
- required higher-level providers are already represented in accepted package intent, including `bluez-utils`, `git`, `networkmanager`, `nvme-cli`, `mariadb`, `php-fpm`, and `nginx`;
- ordinary base/runtime utilities remain dependency-owned and are not promoted merely because scripts invoke them;
- Zenbook host assumptions are proven live for `BAT0/charge_control_end_threshold` and interface `wlp98s0`;
- operator preference is to use `rg`/`fd` instead of `grep`/`find` where those tools fit the task. No kept payload uses `find`; `findmnt` is retained because it is a mount-query utility, not file discovery;
- canonical `bt` and `sai` use `rg` instead of the reviewed live `grep` calls.

Canonical host-scoped payloads now exist at:
- `desired/host/zenbook/bin/bat`;
- `desired/host/zenbook/bin/bt`;
- `desired/host/zenbook/bin/maria`;
- `desired/host/zenbook/bin/pc-health`;
- `desired/host/zenbook/bin/sai`;
- `desired/host/zenbook/bin/wifi`.

These six payloads are now materialized to live `~/bin` and GREEN/CLOSED.

Deployment closure proof:
- pilot: `pilot/local-workflow-scripts.sh`;
- the pilot now discovers canonical `~/bin` payloads dynamically, excluding only the separately owned `ds` and `secure-launch` targets;
- canonical batch = live batch = receipt:
  `sha256:f0ef03580e7908504a79fbc7c187439cc168896f5827cc50821d42eb067d7607`;
- apply: PASS;
- post-apply proof: PASS;
- receipt: UPDATED;
- canonical/live/receipt relations: MATCH/MATCH/MATCH;
- live executable mode and shell syntax were proven by the pilot after materialization.

## Next step

The exact kept-payload deployment boundary is GREEN/CLOSED.

The `helpme` capability is now GREEN/CLOSED:
- canonical: `desired/host/zenbook/bin/helpme`;
- pilot: `pilot/helpme.sh`;
- apply: PASS;
- post-apply proof: PASS;
- receipt: UPDATED;
- live payload is now Openbox-aligned and no longer carries Hyprland/Steam/Waydroid workflow instructions.

Maintenance/update is now GREEN/CLOSED through the canonical hardened `update-pc` workflow documented above.

Historical Hyprland/redundant residues and the superseded `clean-system`/`update` live files remain excluded unless a later mutation explicitly removes them. Their presence is not reconstruction intent.


## Green closure

Post-apply proof:
- Openbox rc.xml canonical = receipt = live:
  `sha256:977f1b70800dbee23beb393614c173d570d99c36f4943650ef0d5efafae44d3`;
- removed Steam/Android shortcut check: PASS;
- secure-launch canonical = receipt = live:
  `sha256:9977bb9ee466216149163432ebd0716cf03f71873b898f890dbd1e7e093de53c`;
- removed Steam case check: PASS.

The reopened critical local-script/config slice is CLOSED again.

The later Steam/Waydroid cleanup slice is also GREEN/CLOSED; its package/runtime/data state and `~/bin/android` are proven absent.


## Main maintenance worktree while installer development uses another branch (2026-10-10)

### Root cause
`update pc` invoked the canonical `~/bin/update-pc` bound to
`~/projects/arch/arch-blueprint`. While Codex is on
`feat/zenbook-reconstruction-installer`, the accepted safety guard
`branch=main + clean` rejects the update with exit 11.
This guard remains mandatory. Git linked worktrees store a **regular file**
at `.git`; the dispatcher must accept valid Git worktrees rather than require
a `.git` directory.

### Implementation
- Leave the original feature/installer worktree untouched.
- Set aside a dedicated `~/projects/arch-blueprint-main` Git worktree that
  checks out local branch `main`; ordinary `git pull --ff-only origin main`
  is its sync mechanism.
- When `ARCH_BLUEPRINT_REPO` is **not explicitly set**, the live `update-pc`
  chooses that main worktree only if the primary is not already on main.
  Explicit overrides still obey main/clean checks; a missing main worktree is
  an error with instructions, not permission to update on a feature branch.
- `update pc --repo-preflight` is read-only and requires only git/flock. It
  proves selected path, branch and cleanliness; it does NOT run pacman, yay,
  reverse-promotion or any package/cache mutation.
- One-time bootstrap `scripts/bootstrap-main-maintenance.sh` creates the
  maintenance worktree (never checks out main in Codex's existing worktree),
  fast-forwards it, fails on unrelated operator CLI drift, and materializes
  `update-pc` through `pilot/update-pc.sh` with rollback. It refreshes the
  managed `~/bin` receipt and runs the read-only preflight.

### First-time adoption without switching the Codex branch
The OSD preview worktree already exists and can be fast-forwarded independently:

```bash
git -C ~/projects/arch-blueprint-osd-preview fetch origin main
git -C ~/projects/arch-blueprint-osd-preview switch --detach origin/main
bash ~/projects/arch-blueprint-osd-preview/scripts/bootstrap-main-maintenance.sh
update pc --repo-preflight
```

Proof: `MAIN_MAINTENANCE_BOOTSTRAP=PASS`,
`MAINTENANCE_REPO=/home/asyraf/projects/arch-blueprint-main`,
`MAINTENANCE_BRANCH=main` and `MAINTENANCE_STATUS=CLEAN`.
Only after this proof should the operator run `update pc` (which retains
interactive drift review, package mutation and cache cleanup). No maintenance
automatically executes during bootstrap.

Rollback if the new dispatcher fails: `BACKUP` is recorded under
`~/.local/state/personal-arch-v2/main-maintenance`. A deliberate
`install -m 755 "$BACKUP" ~/bin/update-pc` can restore the old executable,
followed by receipt reconciliation. Do not delete or reset the installer branch.

Tests: `python3 tests/test-update-pc-worktree.py`. These operate only on
temporary Git repositories and invoke the read-only preflight.

## Centered terminal-style secure-launch fallback (12 November 2026)

When the existing Howdy-first browser/app gate fails, `secure-launch`
renders a single centered, one-line 850px black Rofi input row with monospace
text, using a shell-style prompt:
`<user>@<hostname>:~$ Face ID failed, Input password :` immediately followed
by the masked password entry. No second message line, search results, action
list, or window decorations are shown. The input uses `-password`; Esc
cancels app opening. Rofi's inline `-theme-str` is scoped to this prompt,
not the ordinary launcher or desktop theme.

Authentication is **unchanged**: face check via elevated
`pamtester browser-auth "$USER"`; fallback verifies operator account
`$USER` with `pamtester system-auth`. Despite the privileged face helper,
the fallback does not verify the root-account password and should not be
labeled as such. Guest shortcuts remain direct. This UI-only patch does not
modify browser password stores, Secret Service, polkit, sudo, or system login.

Runtime visual verification must occur in the actual Openbox X11 session.

## Retire GNOME Keyring without altering desktop authentication (12 Nov 2026)

Operator intent is **Howdy face scan, then operator-account PAM password fallback**,
with no GNOME Keyring creation popup and no KDE-wide desktop behavior changes.

Canonical launcher keeps the entire face-first `pamtester browser-auth` path and
the centered one-line Rofi fallback, and changes only Brave, Chromium and the
Brave WhatsApp app window from `gnome-libsecret` to `basic`. Spotify has its
own user `spotify-launcher.conf` override previously verified on host. The
`basic` store is less protected at rest than GNOME Keyring, so the host
retirement script backs up browser credential/cookie/encryption metadata to a
private `~/.local/state/arch-blueprint/keyring-retire.*/browser` path before
changing the running machine. Do not store that backup in Git.

Manual host migration (once only, from a terminal with Brave/Chromium closed):
`bash scripts/retire-gnome-keyring.sh`. It validates the exact observed set
of five removable packages: `gnome-keyring`, `seahorse`,
`python-proton-keyring-linux`, `proton-vpn-cli` and
`proton-vpn-daemon`; checks live Howdy/PAM, SSH socket, KDE Connect/KIO/
KWallet/CopyQ and `proton-wg` before changing anything; checks pacman's
planned removal set; and backs up the launcher. It never deletes the KDE
provider, KIO, `libsecret`, `gcr-4`, the SSH key, or TPM credential.
The only current `~/.local/share/keyrings` metadata was a 7-byte
`default` alias; the script refuses unknown additional keyring data and moves
the directory into its private backup rather than deleting it.

The rollback proof point is the printed BACKUP directory. Restore
`secure-launch.before` with the recorded mode and reinstall removed packages
if needed. `pacman -R` does not automatically remove their dependencies.
On first restart of the desktop, test the app shortcuts, SSH agent, CopyQ,
KDE Connect, and `vpn on/off`. KWallet remains installed solely because
KIO and KDE Connect require it, but is not wired into desktop login. GNOME
Keyring's old D-Bus process may remain resident until a new session.

A package transaction PASS does **not** prove that unrelated Secret Service
clients (notably chatgpt-bin or direct browser desktop entries) will never
request KWallet. Those paths require runtime evidence before declaring the
no-popup criterion fully verified. Don't globally block D-Bus just to hide
such a prompt.


## Spotify face-first shortcut and keyring-job backup closure (12 November 2026)

The operator's Super+S shortcut previously started spotify-launcher directly,
bypassing the established secure-launch face-first PAM path. Canonical
Openbox Super+S now invokes ~/.local/bin/secure-launch spotify. The spotify
case executes /usr/bin/spotify-launcher after the same pamtester browser-auth
Howdy attempt and system-auth operator-account password fallback. No PAM or
password UI changes were made. Direct invocation of spotify-launcher remains
outside the wrapper, just as direct browser binary invocation does.

Spotify's upstream-supported per-user config
~/.config/spotify-launcher.conf must contain [spotify]
extra_arguments with --password-store=basic, which keeps Spotify independent
of GNOME Keyring. The idempotent scripts/finish-spotify-keyring.py updates
only this argument (preserving all other TOML settings), the existing Spotify
shortcut, and the Spotify case in the live wrapper. It syntax-checks the
wrapper, reloads Openbox, and opens Spotify via the wrapper for the operator
to test. It aborts before mutation on unexpected settings or missing Howdy.

The operator must verify Spotify face/password behavior, absence of keyring
popup, and that the browser login still works before typing PASS.
Only after that explicit runtime acceptance does the script delete
~/.local/state/arch-blueprint/keyring-retire.* directories with the exact
previous migration package manifest and expected backup structure. Other
backups, such as secure-ui.* and older secure-launch.bak-* files, are excluded.
No backup with unexpected content, symlinks, mounted paths or foreign
ownership is deleted. If tests fail, the old keyring-job browser backup stays.

Host usage: run the exact script from the merged main commit with the local
desktop session active. Do not remove browser auth data before testing.
