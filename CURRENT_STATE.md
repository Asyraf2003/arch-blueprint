# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-20
Phase: RECONSTRUCTION READINESS — local workflow scripts selected
Status: LOCAL WORKFLOW PAYLOADS GREEN/CLOSED / NEOVIM+DEV OWNERSHIP DISCOVERY ACTIVE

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
- live `~/.config/nvim` is a symlink to `~/projects/arch/dotfiles/nvim`, so active Neovim config ownership is still the legacy dotfiles repository rather than arch-blueprint;
- the active Node/npm runtime resolves through NVM (`~/.nvm/versions/node/v24.20.0/bin`) while accepted package intent also contains native `nodejs` and `npm`; exact provider intent is not yet resolved;
- the legacy dotfiles Neovim worktree has a modified `nvim/lazy-lock.json`, so the remote repository version cannot be silently treated as the current lock state.

GAP:
- inspect the exact live Neovim lockfile delta and classify generated/plugin-manager state versus canonical config;
- discriminate native Node/npm versus NVM ownership before changing package or shell intent;
- `clean-system` + `update`/`update-pc` are kept only as a future combined maintenance/update capability direction and are explicitly deferred; current payloads are not promotable as-is;
- remaining workstation-readiness boundaries include Neovim/dev environment, Codex/Claude provider/install ownership, services/data recovery, secrets/private recovery, and final clean reconstruction proof.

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

Next collect only the exact live Neovim lockfile delta, Neovim Mason/generated-provider inventory, and native-vs-NVM Node discriminator. Do not mutate editor data or package state.

The deferred combined maintenance/update capability remains deferred and does not block this progression.
Do not advance to Codex/Claude provider ownership until the Neovim/dev environment boundary is classified.
