# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-20
Phase: RECONSTRUCTION READINESS — boot boundary selected
Status: ACTIVE READ-ONLY SLICE / BOOT RECONSTRUCTION MODEL STALE IN REPOSITORY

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
- project architecture and bounded deployment semantics remain closed sufficiently to continue toward reconstruction proof;
- the current `desired/` inventory contains seven managed payloads and the current `pilot/` inventory contains seven corresponding bounded implementations;
- those managed user-config boundaries are GREEN/CLOSED on the current machine;
- Openbox `environment` remains intentionally unmanaged and CLOSED under current evidence;
- reconstruction-readiness routing found the boot boundary as the first concrete causal gap;
- current live boot is UEFI with Secure Boot enabled;
- current booted path is direct UKI: firmware BootCurrent `0001` → `/EFI/Linux/arch-linux.efi`;
- current stub is systemd-stub `261.3-1-arch`;
- ESP is mounted at `/boot` on `/dev/nvme0n1p1` (vfat);
- `bootctl` reports Measured UKI and Measured OS as enabled/present;
- systemd-boot `261.2-1-arch` binaries exist on the ESP at `/EFI/systemd/systemd-bootx64.efi` and fallback `/EFI/BOOT/BOOTX64.EFI`, but they were not the active boot path in the observed boot;
- firmware entry `Boot0002 GRUB` remains as historical/residual NVRAM state and does not define the current boot path;
- repository boot documentation is stale: `docs/60-boot-baseline.md`, `docs/62-storage-baseline.md`, and the boot row in `docs/map.md` still describe GRUB / Secure Boot disabled;
- historical repository material does not override the current live boot proof.

CONFLICT:
- the repository boot reconstruction model conflicts with current live state; authority is resolved in favor of current live evidence, but the repository has not yet been corrected/canonicalized for reconstruction.

GAP:
- identify the minimum current inputs that generate and recover the direct-UKI + Secure-Boot + TPM2-aware boot path on fresh Arch;
- classify which boot artifacts are operator-authored intent, native/generated state, and security recovery inputs;
- determine the required off-machine recovery treatment for Secure Boot signing material before claiming boot reconstruction readiness.

UNKNOWN-GAP:
- none at the boot routing level. Continue targeted read-only discovery inside the boot generation/recovery boundary only.

## DEFERRED / INTERRUPTS

P2 unless they become causal to the active workflow:
- Drive Sync failed/inactive observation;
- old snapshot/docs evidence-retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

These remain P2 and are not permission to interrupt the reconstruction-readiness checkpoint unless they become causal.

## EXACT CURRENT CHECKPOINT

The current user-config canonicalization/deployment batch remains closed.

Reconstruction-readiness audit selected the boot boundary because current repository restore guidance would reconstruct the wrong boot architecture.

Current live boot proof:
- Secure Boot enabled;
- direct UKI boot is active at `/EFI/Linux/arch-linux.efi`;
- ESP is `/boot`;
- systemd-stub `261.3-1-arch` is the current stub;
- systemd-boot `261.2-1-arch` exists on the ESP as available/fallback loader state, not the observed active path;
- GRUB documentation and residual firmware entry are historical and do not own the current boot lifecycle.

No live mutation is authorized.

## NEXT VALID STEP

Continue targeted read-only discovery of the current boot generation and recovery pipeline.

Use repository content first. Request live CLI only for facts that cannot be established from the repository.

The next decision must establish the smallest sufficient reconstruction set for:
- UKI generation;
- kernel command line and LUKS/TPM2 boot parameters;
- Secure Boot signing ownership and recoverability;
- firmware/ESP loader installation and fallback behavior;
- generated versus canonical artifacts.

Do not repair stale boot docs by guessing the generation pipeline from the observed final artifacts.
Do not reopen unrelated baseline boundaries.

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
