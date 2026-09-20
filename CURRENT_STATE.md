# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-20
Phase: RECONSTRUCTION READINESS — package boundary selected
Status: MODEL A ZENBOOK PACKAGE MANIFEST PROMOTED / INSTALL-PATH PROOF NEXT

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
- managed user-config boundaries remain GREEN/CLOSED;
- boot reconstruction guidance is canonicalized to the proven direct-UKI + Secure Boot + LUKS/TPM2 model;
- package reconstruction is the active prerequisite boundary;
- package files under `core/packages/` are evidence snapshots, not authoritative install intent;
- current live package evidence from 2026-09-20 is persisted in `core/packages/pacman.explicit.txt`, `core/packages/pacman.foreign.txt`, and `core/packages/orphans.txt`; Git history preserves the superseded January snapshot;
- current live evidence contains 125 explicitly installed native packages, 10 explicitly installed foreign packages, and one current orphan: `pamtester-debug`;
- `docs/12-package-reconstruction.md` separates packages already justified by accepted contracts from workstation/tooling candidates;
- operator selected Model A: faithful workstation baseline;
- the reconstruction target is the accepted working workstation, not merely technical boot GREEN;
- Model A does not authorize blind cloning of current packages/files: debug, residue, generated, secret, private, and incidental state still require correct ownership/classification;
- package state is one layer of workstation reconstruction alongside canonical configuration, operator scripts, editor/dev environment, authoritative project sources, and explicitly classified secret/private recovery inputs;
- accepted workstation capability includes local OpenAI Codex and Claude coding workflows; exact installation/authentication ownership remains to be classified later, not guessed during package derivation;
- exact external recovery providers for project-private data and environment/secrets are not decided by the Model A package-policy decision.

CONFLICT:
- none blocking package manifest derivation.

GAP:
- native package install contract is resolved to pacman `-S --needed` with preflight target resolution and post-install target proof;
- all 9 promoted foreign packages are proven AUR-backed under current metadata;
- define the smallest non-circular AUR bootstrap/install adapter: bootstrap `yay` through `git` + `makepkg` + pacman, then use it only as a convenience adapter for the remaining AUR manifest;
- prove that this foreign-package phase is sequenced after a normal non-root build user + sudo capability exists;
- later classify accepted Codex/Claude local workflows under their actual provider/install ownership.

UNKNOWN-GAP:
- none at the package decision level.

## DEFERRED / INTERRUPTS

P2 unless they become causal to the active workflow:
- Drive Sync failed/inactive observation;
- old snapshot/docs evidence-retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

These remain P2 and are not permission to interrupt the reconstruction-readiness checkpoint unless they become causal.

## EXACT CURRENT CHECKPOINT

The user-config and boot reconstruction boundaries remain closed/canonicalized.

Package reconstruction policy is decided and the same-machine Zenbook manifest is promoted:
- **Model A — faithful workstation baseline**;
- `desired/host/zenbook/packages/native.txt` contains 125 explicit native/repository packages;
- `desired/host/zenbook/packages/foreign.txt` contains 9 explicit foreign packages;
- `chatgpt-debug` and orphan `pamtester-debug` are not promoted;
- the manifest is intentionally host-scoped for the first clean Zenbook reconstruction proof rather than prematurely generalizing package portability.

The wider workstation reconstruction model is:
- packages via native package lifecycle;
- canonical configuration via explicit project ownership;
- accepted local scripts/workflow tools via an explicit source of truth;
- editor/dev environment as accepted workstation state;
- project source from authoritative project repositories/sources;
- private/project data and secrets through explicitly selected external recovery/regeneration paths;
- generated/cache/incidental state excluded unless a boundary proves otherwise.

No package installation/removal or other live mutation is authorized.

## NEXT VALID STEP

Specify the bounded AUR bootstrap/install adapter without running it on the current live machine.

Required sequencing:
1. native manifest installed first, including `base-devel`, `git`, `go`, and `sudo`;
2. a normal non-root build user with working sudo must exist before AUR builds;
3. bootstrap `yay` directly from its AUR PKGBUILD using `makepkg`;
4. use `yay` only to install the remaining promoted AUR package names;
5. post-install proof compares the promoted manifests against installed package state.

If user/account reconstruction needed by step 2 is not yet canonical, stop at that dependency boundary rather than inventing account setup inside the package adapter.

Do not install, rebuild, upgrade, or remove packages on the current live machine during this specification step.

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
