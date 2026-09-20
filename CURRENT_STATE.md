# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-20
Phase: RECONSTRUCTION READINESS — local workflow scripts selected
Status: INITIAL APP SCOPE REFINED / RC.XML + SECURE-LAUNCH LIVE APPLY PENDING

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

`~/.config/openbox/rc.xml` was previously GREEN/CLOSED, but explicit operator intent on 2026-09-20 reopened it narrowly.

Approved canonical delta:
- remove `W-g → secure-launch steam`;
- remove `W-a → ~/bin/android`.

Reason:
- Steam is excluded from the initial reconstruction baseline;
- live evidence proves `hyprctl` absent and Openbox active;
- the operator excluded the Android/Waydroid PC ecosystem from the initial baseline.

Unrelated rc.xml behavior remains contract.
The existing regular-file deployment pilot remains the bounded implementation.
Live rc.xml has NOT been mutated by this repository decision yet, so the previous canonical/receipt/live hash is historical proof, not the current desired identity.

Referenced local dependencies still in scope:
- `~/.local/bin/secure-launch`;
- `~/bin/ss`;
- `~/.config/rofi/emoji-grid.rasi`.

## EPISTEMIC STATE

FACT:
- boot, account/sudo, and package lifecycle contracts remain canonicalized sufficiently for reconstruction readiness;
- live evidence proves `hyprctl=ABSENT` and current WM/session processes are Openbox-only;
- operator explicitly excluded Steam and the Android/Waydroid PC ecosystem from the initial reconstruction baseline;
- promoted native package intent is now 123 packages after excluding `steam` and `waydroid`;
- promoted foreign/AUR intent is now 7 packages after excluding `waydroid-script-git` and its currently-only-justified helper dependency `python-inquirerpy`;
- canonical `rc.xml` no longer contains Steam or Android launch shortcuts;
- canonical `secure-launch` no longer contains a Steam launch case;
- live package state and live rc.xml/secure-launch remain unchanged by these repo-only decisions;
- `secure-launch`, `ss`, and `ds` remain promoted host-scoped workflow payloads;
- Codex/rembg launcher symlinks remain provider-owned; secure-launch backups remain residue.

CONFLICT:
- none blocking the Android/Steam scope decision.

GAP:
- canonical rc.xml and secure-launch intentionally differ from live state and need the existing bounded preflight/apply/proof workflow before returning GREEN;
- live installed Steam/Waydroid packages may remain until an explicit cleanup/removal decision; their removal is not required for reconstruction readiness;
- remaining local scripts still need reconstruction-relevance classification after the narrowed config delta is handled.

UNKNOWN-GAP:
- none at this boundary.

## DEFERRED / INTERRUPTS

P2 unless they become causal to the active workflow:
- Drive Sync failed/inactive observation;
- old snapshot/docs evidence-retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

These remain P2 and are not permission to interrupt the reconstruction-readiness checkpoint unless they become causal.

## EXACT CURRENT CHECKPOINT

Closed sufficiently for reconstruction readiness:
- boot;
- account/sudo;
- Model A package lifecycle contract;
- critical local-script ownership for `secure-launch`, `ss`, and `ds`.

New explicit operator scope decision:
- Steam is excluded from the initial baseline;
- Android/Waydroid desktop ecosystem is excluded from the initial baseline;
- these may return later only as optional application/experiment concerns.

Repository intent now reflects that decision:
- package manifests: 123 native + 7 AUR;
- canonical rc.xml has no Steam/Android shortcuts;
- canonical secure-launch has no Steam case.

No live mutation has been authorized or performed.

## NEXT VALID STEP

Use the existing bounded deployment workflow to inspect the intentional live delta for:
1. `~/.config/openbox/rc.xml` via `pilot/openbox-rcxml.sh`;
2. `~/.local/bin/secure-launch` via `pilot/secure-launch.sh` (desired live mode `0711`).

Both bounded pilots now exist. Run preflight only first. Do not remove live Steam/Waydroid packages; cleanup is a separate mutation concern and is not required for reconstruction readiness.

After those two canonical/live deltas are reviewed and explicitly approved/applied, return to remaining local-script classification.

## WHAT MUST NOT BE REDISCOVERED

Without new causal evidence, plausible staleness, or contradictory proof, do not reopen:
- Arch-vs-NixOS/Gentoo base selection;
- the GREEN/CLOSED user-config slices;
- the rc.xml decision to remove only dead `W-e`;
- rc.xml host-scoping and its established external-dependency ownership boundary;
- secure-launch/PAM/Howdy mapping for the closed rc.xml slice;
- broad machine Discovery merely to search for another task;
- deferred P2 observations unless they become causal to reconstruction.

## HANDOFF MAINTENANCE

When the reconstruction-readiness audit identifies a concrete gap:
- promote only that gap to the active slice;
- preserve existing GREEN/CLOSED contracts;
- keep only current decision-bearing operational state here;
- leave execution chronology and superseded reasoning in Git history.
