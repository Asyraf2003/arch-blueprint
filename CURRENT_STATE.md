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
- reconstruction-readiness routing selected the boot boundary because repository restore guidance described the wrong boot architecture;
- current live boot is UEFI with Secure Boot enabled;
- current booted path is direct UKI: firmware BootCurrent `0001` → `/EFI/Linux/arch-linux.efi`;
- current stub is systemd-stub `261.3-1-arch`;
- ESP is mounted at `/boot` on `/dev/nvme0n1p1` (vfat);
- `bootctl` reports Measured UKI and Measured OS;
- systemd-boot `261.2-1-arch` binaries exist on the ESP as available/fallback loader state, not the observed active boot path;
- firmware entry `Boot0002 GRUB` is residual/historical state and does not define the current boot path;
- current packages relevant to the observed path are systemd `261.3-1`, mkinitcpio `42-1`, sbctl `0.18-2`, linux `7.2.6.arch2-1`, and linux-lts `6.18.52-1`;
- current `/etc/mkinitcpio.conf` uses systemd initramfs with `sd-encrypt`;
- `/etc/mkinitcpio.d/linux.preset` generates `/boot/EFI/Linux/arch-linux.efi`;
- `/etc/mkinitcpio.d/linux-lts.preset` generates `/boot/EFI/Linux/arch-linux-lts.efi`;
- `/etc/kernel/cmdline` supplies the current LUKS root mapping and TPM2 auto-unlock option;
- `/etc/mkinitcpio.conf.d` is empty; `/etc/kernel/install.conf` and `/etc/kernel/uki.conf` are absent;
- `/boot/loader/loader.conf` contains no active non-comment settings;
- sbctl file database and verification prove the current UKI/kernel/systemd-boot/fallback EFI artifacts are signed;
- enrolled Secure Boot key sets include operator PK/KEK/db plus Microsoft additions;
- sbctl uses file-based private signing keys under `/var/lib/sbctl/keys/{PK,KEK,db}`;
- mkinitcpio post hook signs the generated UKI when present; sbctl kernel integration and `zz-sbctl.hook` provide the remaining native signing lifecycle;
- therefore current automatic signing is native package/mkinitcpio/sbctl integration, not a project-owned custom framework;
- mkinitcpio automatic preset discovery explicitly matches `/etc/mkinitcpio.d/*.preset`;
- `linux-lts.preset.pre-uki-ab` does not match that discovery pattern, has no discovered references, is older than the active preset, and differs exactly by the previous initramfs-output versus current UKI-output choice;
- therefore `/etc/mkinitcpio.d/linux-lts.preset.pre-uki-ab` is CLOSED as historical residue, not an active reconstruction input;
- operator confirms the LUKS disk passphrase is recorded off-machine in Bitwarden; do not store the passphrase itself in Git or CURRENT_STATE;
- repository boot documentation is stale: `docs/60-boot-baseline.md`, `docs/62-storage-baseline.md`, `docs/42-etc-mkinitcpio.md`, the boot row in `docs/map.md`, and the old mkinitcpio snapshot describe superseded non-encrypted/GRUB state;
- historical repository material does not override current live proof.

CONFLICT:
- repository boot reconstruction material conflicts with current live state; authority is resolved in favor of current live evidence, but the repository has not yet been corrected/canonicalized for reconstruction.

GAP:
- repository boot reconstruction material still needs to be corrected/canonicalized to the proven direct-UKI + Secure Boot + LUKS/TPM2 model.

DECISION:
- Secure Boot PK/KEK/db are regenerable security state for clean reconstruction;
- exact continuity of the current Secure Boot key identity is not required;
- fresh reconstruction may create a new sbctl PK/KEK/db hierarchy, enroll it explicitly, then sign the reconstructed boot artifacts;
- private Secure Boot keys must not be stored in Git or CURRENT_STATE merely to preserve historical identity.

UNKNOWN-GAP:
- none at the boot routing level.

## DEFERRED / INTERRUPTS

P2 unless they become causal to the active workflow:
- Drive Sync failed/inactive observation;
- old snapshot/docs evidence-retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

These remain P2 and are not permission to interrupt the reconstruction-readiness checkpoint unless they become causal.

## EXACT CURRENT CHECKPOINT

The current user-config canonicalization/deployment batch remains closed.

Boot generation/signing pipeline is identified and the historical pre-UKI preset is CLOSED as inactive residue.

Current minimum proven boot model:
- firmware directly boots `/EFI/Linux/arch-linux.efi`;
- mkinitcpio generates linux and linux-lts UKIs;
- initramfs uses systemd + `sd-encrypt`;
- `/etc/kernel/cmdline` carries the LUKS root UUID mapping and TPM2 auto-unlock option;
- Secure Boot is enabled with operator PK/KEK/db keys plus Microsoft additions;
- sbctl signs generated boot artifacts through native mkinitcpio/kernel/pacman integration;
- LUKS passphrase has an off-machine recovery copy in Bitwarden;
- Secure Boot PK/KEK/db are explicitly classified as regenerable security state for clean reconstruction;
- exact continuity of the current Secure Boot key identity is not required.

No live mutation is authorized.

## NEXT VALID STEP

Canonicalize the proven current boot reconstruction model in repository documentation/state:

1. replace stale GRUB/Secure-Boot-disabled boot guidance with the current direct-UKI model;
2. update mkinitcpio documentation to systemd + sd-encrypt + UKI output;
3. update storage/boot routing notes so GRUB is not reconstructed as the active boot lifecycle;
4. classify current generated EFI/UKI artifacts versus canonical intent and regenerable security state;
5. preserve the historical pre-UKI preset and old GRUB material only as historical evidence where retention still has decision value.

Do not copy private key material into Git, chat, or CURRENT_STATE.
Do not mutate the live system while correcting repository reconstruction guidance.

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
