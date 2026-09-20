# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-20
Phase: RECONSTRUCTION READINESS — recovery ownership
Status: PRIVATE RECOVERY POLICY CLOSED / BITWARDEN MATERIALIZATION PROOF NEXT

This file is the single current operational handoff.
Keep only decision-bearing state needed to continue from the present checkpoint.
Chronology and superseded reasoning belong to Git history.

## GOAL

Build one personal Arch system that the operator can understand and control vertically from hardware to user environment while keeping permanent complexity low.

Operational success requires clean reconstruction proof:

```text
explicit operator-approved intent
+ explicitly classified native/generated/security recovery inputs
→ fresh Arch
→ reconstruct
→ independently prove GREEN
```

Current priority is faithful reconstruction of the existing Arch baseline. Optional experiment/specialization machinery is not current work unless a concrete current requirement makes it necessary.

## FOUNDATION AND AUTHORITY

- Arch is the actual OS base. pacman, systemd, and native Linux/application mechanisms retain their normal lifecycle ownership.
- Nix-inspired means bounded switch/generation/promotion/rollback/portable-vs-host semantics using the smallest suitable Git/Linux primitive. It does not mean installing Nix/NixOS.
- Gentoo-inspired means bounded per-component specialization/optimization when evidence justifies it. It does not mean adopting Gentoo or source-building the whole machine.
- Git is canonical history/backbone for operator-approved intent.
- Hexagonal stock/experimental/optimized switching is used only where multiple implementations are genuinely useful.
- `PROJECT_DOCTRINE.md` owns stable project goal/method.
- `AGENTS.md` owns stable execution and anti-drift rules.
- this file owns current phase, GREEN/CLOSED contracts, active GAP, mutation gate, next step, and proof.
- live machine/live repository proves actual current state; explicit operator decisions prove intent/policy.

## GREEN / CLOSED CONTRACTS

Do not rediscover these without plausible staleness, a new causal dependency, or contradictory proof.

| Boundary | Canonical desired payload | Bounded implementation | Current contract |
| --- | --- | --- | --- |
| Alacritty | `desired/portable/alacritty/alacritty.toml` | `pilot/alacritty.sh` | GREEN/CLOSED |
| `~/.bashrc` | `desired/host/zenbook/bash/bashrc` | `pilot/bashrc.sh` | GREEN/CLOSED; host-scoped |
| `~/.bash_profile` | `desired/portable/bash/bash_profile` | `pilot/bash-profile.sh` | GREEN/CLOSED |
| `~/.local/bin/openbox-session-start` | `desired/portable/openbox/openbox-session-start` | `pilot/openbox-session-start.sh` | GREEN/CLOSED |
| `~/.xinitrc` | `desired/portable/openbox/xinitrc` | `pilot/xinitrc.sh` | GREEN/CLOSED; historical-dotfiles symlink ownership replaced by regular materialized file |
| `~/.config/openbox/environment` | intentionally unmanaged | none | CLOSED as inert/unmanaged under current evidence |
| `~/.config/openbox/autostart` | `desired/host/zenbook/openbox/autostart` | `pilot/openbox-autostart.sh` | GREEN/CLOSED; host-scoped |
| `~/.config/openbox/rc.xml` | `desired/host/zenbook/openbox/rc.xml` | `pilot/openbox-rcxml.sh` | GREEN/CLOSED; Steam + Android shortcuts removed; canonical/receipt/live match |

Openbox autostart's external wallpaper remains personal-data state, not canonical config ownership.

The proven regular-file deployment class is:

```text
canonical
→ validate/preflight
→ optimistic reviewed-live precondition
→ bounded rollback capture + validation
→ staged materialization
→ post-apply proof
→ latest-successful receipt
```

Generated rollback/receipt state belongs under `${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/...`, not Git.
Do not turn the repeated wrappers into a generalized config-management framework without a concrete repeated need that cannot be handled by the current bounded class.

## RC.XML CONTINUING CONTRACT

`~/.config/openbox/rc.xml` was reopened narrowly by explicit operator intent and is now GREEN/CLOSED again.

Approved and applied canonical delta:
- removed `W-g → secure-launch steam`;
- removed `W-a → ~/bin/android`.

Post-apply proof:
- canonical/receipt/live all match
  `sha256:977f1b70800dbee23beb393614c173d570d99c36f4943650ef0d5efafae44d3`;
- removed-intent check: PASS.

Unrelated rc.xml behavior remains contract.

`~/.local/bin/secure-launch` is also GREEN/CLOSED after removing only the Steam launch case.

Post-apply proof:
- canonical/receipt/live all match
  `sha256:9977bb9ee466216149163432ebd0716cf03f71873b898f890dbd1e7e093de53c`;
- Steam-case removal check: PASS.

Referenced local dependencies still in scope:
- `~/.local/bin/secure-launch`;
- `~/bin/ss`;
- `~/.config/rofi/emoji-grid.rasi`.

## EPISTEMIC STATE

FACT:
- managed user-config, boot, account/sudo, and package lifecycle reconstruction-readiness contracts are canonicalized sufficiently to continue;
- operator explicitly excluded Steam and the Android/Waydroid PC ecosystem from the initial reconstruction baseline;
- promoted package intent is 123 native + 7 AUR;
- live evidence proved `hyprctl=ABSENT` with Openbox as the active WM/session process set;
- rc.xml is GREEN/CLOSED at sha256:977f1b70800dbee23beb393614c173d570d99c36f4943650ef0d5efafae44d3;
- secure-launch is GREEN/CLOSED at sha256:9977bb9ee466216149163432ebd0716cf03f71873b898f890dbd1e7e093de53c;
- `secure-launch`, `ss`, and `ds` remain promoted host-scoped workflow payloads;
- Codex/rembg launcher symlinks remain provider-owned; secure-launch backups remain residue;
- excluded Steam/Waydroid live package/runtime/data state has been removed and independently proven absent; `pamtester-debug` remains the sole orphan and is pre-existing/unrelated to this cleanup.

CONFLICT:
- none at the current routing boundary.

FACT:
- NVM ownership is now explicit: `~/.nvm` is a clean Git checkout of `https://github.com/nvm-sh/nvm.git`, tag `v0.40.7`, commit `f0b0c6bb0b281ceeb106c8cf9ab8fde141215092`;
- NVM default/current Node is `v24.20.0`; active npm is `11.19.0`;
- native `/usr/bin/node` and `/usr/bin/npm` remain pacman-owned at Node `v26.9.0` and npm `12.0.2`;
- Neovim effective runtime resolves Node/npm through NVM and resolves LSP/formatters through Mason;
- Mason-installed editor providers currently include gopls, intelephense, lua-language-server, typescript-language-server, HTML/CSS/JSON language servers, emmet-language-server, prettier, and stylua;
- system `gopls` and native Node/npm are not removed merely because editor/runtime-local providers also exist.

CONFLICT:
- none at the current private-state discovery boundary.

GAP:
- Bitwarden is now the approved private recovery owner and the three private artifacts have been manually stored there; independent restore verification is still required before the private recovery materialization proof is GREEN;
- `clean-system` + `update`/`update-pc` remain a future combined maintenance/update capability direction and are explicitly deferred;
- final clean reconstruction proof follows after Bitwarden materialization proof.

UNKNOWN-GAP:
- none at current routing level.

## DEFERRED / INTERRUPTS

P2 unless they become causal to the active workflow:
- Drive Sync failed/inactive observation;
- old snapshot/docs evidence-retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

These remain P2 and are not permission to interrupt the reconstruction-readiness checkpoint unless they become causal.

## EXACT CURRENT CHECKPOINT

GREEN/CLOSED:
- managed user-config batch;
- direct-UKI/Secure-Boot boot model;
- account/sudo reconstruction contract;
- Model A package lifecycle contract;
- critical local-script ownership for `secure-launch`, `ss`, and `ds`;
- reopened Openbox rc.xml slice after removing Steam/Android shortcuts;
- reopened secure-launch slice after removing Steam support;
- live cleanup of the excluded Steam/Waydroid package/runtime/data branch;
- operator intent classification for the remaining local workflow scripts.

Current approved initial workstation scope:
- Steam excluded;
- Android/Waydroid desktop ecosystem excluded;
- these may return later only as optional application/experiment concerns.

Current package intent:
- 123 native;
- 7 AUR.

The completed Steam/Waydroid cleanup approval authorizes no further mutation.

## LIVE CLEANUP CLOSURE PROOF

Steam/Waydroid cleanup is GREEN/CLOSED under operator-approved full discard:
- removed packages: `steam`, `steam-devices`, `waydroid`, `waydroid-script-git`, `python-inquirerpy`;
- causal dependency-orphan chain was removed without touching the pre-existing unrelated orphan `pamtester-debug`;
- final excluded-package check returned NONE;
- final Waydroid unit check returned NONE;
- final orphan set is only `pamtester-debug`;
- the following residual state is proven absent:
  - `~/.steam`;
  - `~/.local/share/Steam`;
  - `~/.local/share/waydroid`;
  - `/var/lib/waydroid`;
  - `~/bin/android`.

Do not rediscover or reopen this cleanup boundary unless plausible staleness or contradictory evidence appears.

## LOCAL-SCRIPT INTENT CHECKPOINT

Operator decision on 2026-09-20:
- keep and continue toward reconstruction ownership for `bat`, `bt`, `maria`, `pc-health`, `sai`, and `wifi`;
- keep the `helpme` capability, but do not promote the current stale Hyprland-era payload;
- keep the maintenance/update capability direction, with `clean-system` and `update`/`update-pc` intended to become one combined command later; do not design or implement it now;
- exclude `hypr-session-init`, `livewp`, `startx.hyprland-backup`, and the redundant `startx` wrapper from reconstruction intent.

Current `update-pc` is not promotable as-is because it automatically removes all pacman orphans, conflicting with the canonical orphan-classification policy. `clean-system` and `update-pc` also encode different cache-retention policies.

Direct dependency/ownership proof for the exact kept payload candidates is now CLOSED:
- `bat`, `bt`, `maria`, `pc-health`, `sai`, and `wifi` all pass shell syntax;
- direct command/package and MariaDB/PHP-FPM/nginx unit ownership is proven;
- required higher-level providers are already represented in accepted package intent;
- live Zenbook assumptions for `BAT0/charge_control_end_threshold` and `wlp98s0` are proven;
- canonical `bt` and `sai` intentionally use `rg` instead of `grep`; no kept payload uses `find`, and `findmnt` remains because it is not file discovery.

Canonical desired payloads exist under `desired/host/zenbook/bin/` for all six scripts.

The six-payload deployment is GREEN/CLOSED:
- canonical batch = live batch = receipt
  `sha256:16e69048aaa5196e3e27a6972e99aac202afced61d03735927d9e3d9699b06f0`;
- apply=PASS;
- post_apply_proof=PASS;
- receipt=UPDATED;
- canonical_vs_live=MATCH;
- canonical_vs_receipt=MATCH;
- receipt_vs_live=MATCH.

## HELPME CLOSURE PROOF

The `helpme` reconstruction boundary is GREEN/CLOSED:
- canonical: `desired/host/zenbook/bin/helpme`;
- live target: `~/bin/helpme`;
- pilot: `pilot/helpme.sh`;
- apply=PASS;
- post_apply_proof=PASS;
- receipt=UPDATED;
- canonical reviewed identity:
  `sha256:e78d2532c15648e785a0fb822ae8c1b91ca934cefbb914a480d1a206f87d6b8e`.

The live manual is now Openbox-aligned and does not revive excluded Hyprland/Steam/Waydroid behavior.

## NEXT VALID STEP

Local workflow payload reconstruction is sufficiently closed.

The active workstation-readiness boundary is **Neovim/dev environment**.

Current discovery established:
- `/usr/bin/nvim` is pacman-owned Neovim 0.12.5;
- live `~/.config/nvim` symlinks to the legacy `Asyraf2003/dotfiles` checkout;
- its `init.lua` is tracked there while `lazy-lock.json` is currently modified in the live worktree;
- PHP/Composer, Go/gopls, Java/Gradle/Kotlin, CMake/Meson, Python/pipx/uv currently resolve to system/native providers;
- active Node/npm resolve through NVM v24.20.0 instead of the native package paths.

The Neovim/dev ownership discriminator is now sufficient for a bounded promotion decision:
- `init.lua` is operator-authored config;
- the current live `lazy-lock.json` is reproducibility state and its one-pin live delta must be preserved;
- `~/.local/share/nvim/lazy`, Mason packages/binaries, parser/cache/state are generated provider state and should be regenerated from canonical config/lock rather than copied;
- NVM is a provider-managed upstream Git checkout and Node versions under `~/.nvm/versions` are generated/install state, not Git payload;
- native Node/npm and system gopls remain accepted package capabilities unless an explicit later simplification decision removes them.

Operator selected KEEP exact current Neovim workflow as the reconstruction baseline. Tuning/alternate-provider work belongs to the later experiment/specialization phase.

Canonical Neovim payloads now exist:
- `desired/portable/nvim/init.lua`;
- `desired/portable/nvim/lazy-lock.json`, preserving the reviewed live `lazy.nvim` pin.

Generated state remains explicitly non-canonical:
- `~/.local/share/nvim/lazy`;
- `~/.local/share/nvim/mason`;
- parser/cache/editor-generated state.

The Neovim ownership migration is now GREEN/CLOSED:
- canonical/live/receipt batch identity:
  `sha256:249521441fee264006385c03a87adf28fee561a3143813b0feacc822a71cd9d5`;
- live target type: `DIRECTORY_NON_SYMLINK`;
- materialization state: `DESIRED`;
- apply=PASS;
- post_apply_proof=PASS;
- receipt=UPDATED.

Development-environment ownership is documented in `docs/14-development-environment.md` and is GREEN/CLOSED for the faithful-workstation baseline:
- Neovim config + lock are canonical Git payload;
- Lazy/Mason/plugin/cache state is generated/regenerated;
- NVM is provider-managed from upstream `nvm-sh/nvm` at accepted tag `v0.40.7`;
- accepted NVM default Node is `24.20.0`;
- native Node/npm/gopls package capabilities remain accepted and are not removed merely because overlapping providers exist.

## AI CODING PROVIDER OWNERSHIP

Provider/install ownership is documented in `docs/15-ai-coding-provider-ownership.md`.

Codex:
- live executable is provider-managed standalone state under `~/.codex/packages/standalone`;
- current observed version: `0.155.1`;
- `~/.local/bin/codex` is a provider-managed symlink;
- no pacman ownership;
- reconstruct through the official OpenAI standalone installer rather than copying installation trees.

Claude:
- current local command/root/launcher state is ABSENT;
- accepted workstation capability remains;
- reconstruct through Anthropic's official provider when materialized;
- do not invent a local payload merely because the capability is desired.

Authentication/session/private state for both remains explicitly outside this boundary.

## NEXT VALID STEP

The active boundary is **database recovery architecture**.

Current read-only discovery established:
- MariaDB, PHP-FPM, nginx, PostgreSQL, Docker, and containerd units are installed but disabled/inactive;
- `/var/lib/mysql` is 255M and contains multiple named working databases, including `schoolai`, `glasspos_local`, and other application/test databases;
- `/var/lib/postgres` is 65M with an initialized `data` cluster;
- `/var/lib/docker` is absent;
- `drive-sync.service` is a oneshot user service invoking `/usr/bin/sudo -n /usr/local/libexec/arch-drive-sync`;
- `drive-sync.timer` runs that service periodically with `OnUnitInactiveSec=1min`;
- canonical `ds` directly controls those two units;
- the Drive Sync service was observed in `activating/start` state, so runtime completion behavior remains relevant but is not yet classified as a defect.

Drive Sync ownership is now classified:
- `drive-sync.service` invokes `sudo -n /usr/local/libexec/arch-drive-sync`;
- `/usr/local/libexec/arch-drive-sync` is root-owned, executable, NON_PACMAN operator state;
- the script serializes runs with `/run/lock/arch-drive-sync.lock` and executes `rclone copy /home/asyraf ArchBackupCrypt:home`;
- rclone credentials are supplied from `/root/.config/rclone/rclone.conf`, which is private recovery state and must not be committed;
- sudo authorization is narrowly scoped in `/etc/sudoers.d/arch-drive-sync` to that exact root command.

Drive Sync runtime process ownership is now sufficiently classified:
- `drive-sync.service` main process is root `sudo`, with live child `rclone copy`;
- the child rclone process has been alive for the same service duration and holds the expected exclusive flock on `/run/lock/arch-drive-sync.lock`;
- this proves the long-running oneshot is executing the intended child path rather than being stuck at the wrapper/sudo boundary;
- the snapshot does not prove transfer progress or throughput, so no stronger health claim is made.

The Drive Sync reconstruction shell is now GREEN/CLOSED and documented in `docs/16-drive-sync-reconstruction.md`.

Canonical host-scoped payloads now include:
- `desired/host/zenbook/systemd/user/drive-sync.service`;
- `desired/host/zenbook/systemd/user/drive-sync.timer`;
- `desired/host/zenbook/libexec/arch-drive-sync`;
- `desired/host/zenbook/sudoers/arch-drive-sync`.

Promotion used the exact reviewed live bytes. Live ownership/modes and static validation were already proven, so no live rewrite was required merely to establish canonical ownership.

Current policy remains:
- timer available but not enabled by default;
- `/root/.config/rclone/rclone.conf` is private recovery state outside Git;
- remote backup contents are data, not canonical config;
- current bulk sync completion is non-blocking for blueprint readiness.

Local database data classification is now CLOSED and documented in `docs/17-local-database-data.md`.

Operator decision:
- all workstation MariaDB/PostgreSQL contents are development/test state generated from seeds;
- no authoritative production data exists only in these local roots;
- real data is owned by deployed environments and can be reacquired manually when needed.

Therefore:
- local `/var/lib/mysql` and `/var/lib/postgres` contents are regenerable state, not reconstruction payload;
- no database dump/export mechanism is required for Personal Arch reconstruction readiness;
- application repositories plus their normal migration/seed workflows own local database recreation;
- production-data backup/retention remains an application/infrastructure concern outside this workstation blueprint.

## HOWDY / PAM CLOSURE

Howdy/PAM reconstruction ownership is GREEN/CLOSED and documented in `docs/18-howdy-pam-reconstruction.md`.

Canonical payloads:
- `desired/host/zenbook/howdy/config.ini` → `/etc/howdy/config.ini`;
- `desired/host/zenbook/pam/browser-auth` → `/etc/pam.d/browser-auth`.

Package-owned PAM files are not frozen wholesale:
- `/etc/pam.d/sudo` must receive one bounded `auth sufficient pam_howdy.so` insertion before `auth include system-auth`;
- `/etc/pam.d/login` must receive one bounded insertion after `pam_nologin.so` and before `auth include system-local-login`.

Biometric face models are sensitive generated state and must be recreated by re-enrollment rather than committed/copied.

The live modification to `/usr/lib/howdy/cli/test.py` is a previously proven diagnostic compatibility fix for `howdy test`, not core PAM authentication. It is conditional reconstruction knowledge, not mandatory canonical package payload.

## NEXT VALID STEP

Advance to **secrets/private recovery ownership**.

Build only a recovery map for reconstruction-critical private inputs. Do not read, copy, or commit secret values.

Classify each required private input as one of:
- restore exact secret from an approved private source;
- re-authenticate with the external provider;
- regenerate/re-enroll locally.

Current private-state discovery established:
- root `/root/.config/rclone/rclone.conf` exists, root-owned mode 0600;
- `~/.ssh` exists with five regular files;
- no GPG private-key directory exists;
- NetworkManager has ten private connection profiles;
- local AWS credentials, Docker auth config, and user `.npmrc` are absent;
- no Bitwarden/1Password CLI is installed; this does not prove whether a browser/mobile password-manager workflow exists.

Current recovery direction:
- operator password: regenerate/set interactively;
- Howdy biometric model: re-enroll;
- Wi-Fi profiles: recreate/re-enter, not Git payload;
- Codex/Claude: re-authenticate with provider;
- absent GPG/AWS/Docker/npm private state: no reconstruction payload.

SSH discovery now established:
- `~/.ssh/id_ed25519` exists as mode 0600 private key;
- matching public key exists with fingerprint `SHA256:+kFqoYwvpfwQrkzn1zkdz0XJFVmuXAYd7G+QR3rH1uw`;
- that key is currently loaded in the SSH agent;
- `~/.ssh/config` and known-host state also exist.

A second rclone config exists at `~/.config/rclone/rclone.conf`.

Identity proof now shows:
- root and home configs have the same size (1060 bytes) and the same two remote names;
- raw hashes differ;
- `rclone config redacted` output hashes match exactly:
  `071b1df80407c9a832838268fb31a13bf7b5fe8b267f4fdf74ddaa067333652a`;
- therefore their non-secret configuration structure/values are equivalent, while the raw difference is confined to rclone-redacted secret material.

Do not treat the home file as an exact byte-for-byte backup of the root file.

No further secret inspection is required.

Operator decision on 2026-09-20:
- choose preserve-exact-private-state baseline;
- Bitwarden is the external private recovery owner;
- preserve exact root rclone config, exact user rclone config, and the current SSH private key as separate Bitwarden attachments;
- Git stores only target metadata, hashes/fingerprint, and restore/proof procedure;
- password, Howdy biometric state, Wi-Fi, and AI-tool sessions are regenerated/re-entered/re-authenticated instead of copied.

This policy is documented in `docs/19-private-recovery.md`.

The external recovery owner must not depend solely on the same encrypted `ArchBackupCrypt` backup that requires rclone private material to access.

Private recovery policy is CLOSED.

Operator reports that the three private artifacts have now been stored in Bitwarden under their respective file identities, and Bitwarden account access is independently available from multiple safe locations/devices.

Independent restore verification remains OPEN: reconstructed bytes/fingerprint must still be proven before this boundary is GREEN/CLOSED.

The goal is ownership and recovery direction, not a secret inventory dump.

## NEXT VALID STEP

Perform one independent restore proof from Bitwarden into a temporary private directory without exposing secret contents:
- root rclone SHA-256 must match the documented root identity;
- home rclone SHA-256 must match the documented home identity;
- the restored SSH private key must derive the documented public-key fingerprint.

After that proof passes, delete the temporary restored copies, mark private recovery GREEN/CLOSED, and advance immediately to final clean reconstruction proof.

The deferred combined maintenance/update capability remains deferred and does not block this progression.
