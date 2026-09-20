# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-20
Phase: RECONSTRUCTION READINESS — local workflow scripts selected
Status: STEAM/WAYDROID LIVE CLEANUP GREEN/CLOSED / REMAINING LOCAL SCRIPTS NEXT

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

GAP:
- remaining local scripts still need reconstruction-relevance classification;
- later workstation-readiness boundaries still include Neovim/dev environment, Codex/Claude provider/install ownership, services/data recovery, secrets/private recovery, and final clean reconstruction proof.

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
- live cleanup of the excluded Steam/Waydroid package/runtime/data branch.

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

## NEXT VALID STEP

Return to **remaining local-script reconstruction classification** using the existing inventory in `docs/13-local-workflow-scripts.md`.

Do not re-inventory all of `~/bin` merely to restart the slice. Classify only the already-observed remaining scripts by reconstruction relevance and dependency ownership, preserving existing GREEN and stopping at any genuine policy/mutation gate.

Do not advance to Neovim, Codex, or Claude until the remaining local-script classification slice is closed.
