# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-20
Phase: RECONSTRUCTION READINESS — local workflow scripts selected
Status: RC.XML + SECURE-LAUNCH GREEN/CLOSED / LIVE CLEANUP NEXT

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
| `~/.config/openbox/rc.xml` | `desired/host/zenbook/openbox/rc.xml` | `pilot/openbox-rcxml.sh` | REOPENED narrowly: approved removal of Android + Steam shortcuts; live apply/proof pending |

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
- live Steam/Waydroid package/runtime/data state may still exist but is outside reconstruction intent.

CONFLICT:
- none at the current routing boundary.

GAP:
- live cleanup of excluded Steam/Waydroid package/runtime/data state is not yet performed;
- remaining local scripts still need reconstruction-relevance classification after that cleanup slice;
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
- reopened secure-launch slice after removing Steam support.

Current approved initial workstation scope:
- Steam excluded;
- Android/Waydroid desktop ecosystem excluded;
- these may return later only as optional application/experiment concerns.

Current package intent:
- 123 native;
- 7 AUR.

The completed rc.xml/secure-launch approval authorizes no further mutation.

## NEXT VALID STEP

Start a fresh slice for **live cleanup of excluded Steam/Waydroid state**.

Discovery first, read-only:
- installed packages and reverse dependencies for the excluded package branch;
- active/enabled Waydroid-related services/runtime;
- relevant Steam/Waydroid user data/config that may need preservation or explicit discard classification;
- residual `~/bin/android` and other directly related launcher artifacts.

Do not remove packages or data until that cleanup slice reaches its own explicit mutation approval.

After cleanup, return to remaining local-script reconstruction classification and then continue through the remaining workstation-readiness boundaries.
