# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-20
Phase: RECONSTRUCTION READINESS — local workflow scripts selected
Status: ACCOUNT + PACKAGE CONTRACTS CLOSED FOR READINESS / LOCAL SCRIPT OWNERSHIP NEXT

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
| `~/.config/openbox/rc.xml` | `desired/host/zenbook/openbox/rc.xml` | `pilot/openbox-rcxml.sh` | GREEN/CLOSED; host-scoped |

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

`~/.config/openbox/rc.xml` is GREEN/CLOSED.

Continuing decision-bearing state:
- canonical: `desired/host/zenbook/openbox/rc.xml`;
- bounded implementation: `pilot/openbox-rcxml.sh`;
- desired live mode: `0644`;
- validator: `xmllint --noout`;
- last proven canonical/receipt/live identity: `sha256:4c7dc78ee7ee7456da9304cee5c1982193388ddfb5c74b05f490d747db2c6889`;
- the only approved content delta from the previous live state was removal of dead `W-e → kfmclient openProfile filemanagement`;
- working `W-f → thunar` and unrelated rc.xml behavior remain contracts;
- literal `/home/asyraf/...` paths remain unchanged, therefore the payload remains host-scoped.

Referenced local dependencies remain outside rc.xml ownership:
- `~/.local/bin/secure-launch`;
- `/home/asyraf/bin/android`;
- `/home/asyraf/bin/ss`;
- `/home/asyraf/.config/rofi/emoji-grid.rasi`.

Do not absorb those dependencies into rc.xml ownership merely because rc.xml references them.
The secure-launch/PAM/Howdy boundary remains closed for this slice unless new causal evidence, plausible staleness, or contradictory proof appears.

## EPISTEMIC STATE

FACT:
- managed user-config and boot reconstruction boundaries remain CLOSED/canonicalized;
- Model A faithful-workstation package intent is promoted for the Zenbook;
- native package lifecycle remains pacman-owned;
- all 9 promoted foreign package names are proven AUR-backed under current evidence;
- AUR bootstrap is non-circular: native manifest supplies `base-devel`, `git`, `go`, and `sudo`; `yay` is bootstrapped through reviewed AUR PKGBUILD + `makepkg`, then acts only as a convenience adapter for the other promoted AUR packages;
- account intent is promoted as host-scoped `asyraf` UID/GID 1000, home `/home/asyraf`, shell `/bin/bash`, wheel membership, and an external operator-controlled password;
- operator explicitly selected unrestricted `asyraf ALL=(ALL:ALL) NOPASSWD: ALL` as desired Zenbook sudo policy;
- account/sudo reconstruction and proof are specified using native group/user/password/sudo primitives; no account-management framework is introduced;
- hardware groups `input`, `i2c`, `numberpad`, and `uinput` remain outside account ownership pending their hardware boundaries;
- current canonical Openbox/session state references local workflow scripts outside its own ownership, including `~/.local/bin/secure-launch`, `~/bin/android`, `~/bin/ss`, and `~/.local/bin/ds`.

CONFLICT:
- none blocking transition from account/package readiness to local-script ownership discovery.

GAP:
- local workflow scripts referenced by accepted desktop/session behavior do not yet have a complete canonical ownership/source classification;
- determine which current files under `~/bin` and `~/.local/bin` are operator-authored reconstruction intent, generated/installer-owned state, package/provider-owned state, or residue;
- do not absorb secrets or opaque third-party binaries into Git merely because they are on PATH.

UNKNOWN-GAP:
- none at routing level; local workflow-script inventory is the next causal boundary.

## DEFERRED / INTERRUPTS

P2 unless they become causal to the active workflow:
- Drive Sync failed/inactive observation;
- old snapshot/docs evidence-retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

These remain P2 and are not permission to interrupt the reconstruction-readiness checkpoint unless they become causal.

## EXACT CURRENT CHECKPOINT

Closed sufficiently for reconstruction readiness:
- user-config batch;
- direct-UKI/Secure-Boot boot model;
- Zenbook Model A native/foreign package intent + native/AUR install contract;
- operator account identity + unrestricted NOPASSWD sudo reconstruction contract.

The first clean reconstruction remains the end-to-end proof for these contracts; do not mistake documentation closure for that future full-system proof.

No live mutation is authorized.

## NEXT VALID STEP

Audit the local workflow-script boundary because accepted Openbox/session state already depends on it.

Use repository evidence first, then collect only the missing live inventory for:
- `~/bin`;
- `~/.local/bin`.

Classify each relevant entry by ownership/source:
- operator-authored canonical intent;
- installer/generated shim;
- provider/package-owned;
- secret/private;
- residue/unknown.

Prioritize scripts already referenced by CLOSED configuration: `secure-launch`, `android`, `ss`, and `ds`.

Do not begin Neovim, projects, secrets, or optional experiment/tuning work until this local-script dependency is sufficiently classified.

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
