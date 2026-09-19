# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-19
Phase: MIGRATE/CANONICALIZE — active slice entering DEPLOY + PROVE
Status: OPENBOX RC.XML CANONICAL / DEPLOYMENT WRAPPER NOT YET IMPLEMENTED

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

## ACTIVE SLICE — OPENBOX RC.XML

Managed live target:
`~/.config/openbox/rc.xml`

Canonical approved intent:
`desired/host/zenbook/openbox/rc.xml`

Repository artifact proof:
- Git blob: `e15a4aad888977ae4de239209083de4e7c4cacaf`
- repository size: `29392` bytes
- persisted approved payload SHA-256: `4c7dc78ee7ee7456da9304cee5c1982193388ddfb5c74b05f490d747db2c6889`
- desired live mode: `0644`
- XML validation of the approved payload was proven PASS before promotion.

Operator-approved content decision:
- exact previous live rc.xml was not approved unchanged;
- dead `W-e → kfmclient openProfile filemanagement` was stale and was removed;
- that removal is the only approved rc.xml behavior/content change;
- working `W-f → thunar` and all unrelated rc.xml behavior remain contracts;
- literal `/home/asyraf/...` paths remain unchanged, therefore this payload is host-scoped;
- no cleanup, normalization, templating to `$HOME`, reformatting, or keybinding redesign is authorized.

External dependency boundaries that remain outside rc.xml ownership:
- `~/.local/bin/secure-launch`; six direct rc.xml bindings invoke it;
- `/home/asyraf/bin/android`;
- `/home/asyraf/bin/ss`;
- `/home/asyraf/.config/rofi/emoji-grid.rasi`.

The local direct-path dependencies above were already classified as present local-only dependencies under the decision evidence used for promotion. Do not absorb them into rc.xml ownership merely because rc.xml references them.

The secure-launch/PAM/Howdy dependency boundary was already investigated sufficiently for this slice. Do not reopen that mapping unless new failure, plausible staleness, or contradictory evidence makes it causal.

Important current repository fact:
`pilot/openbox-rcxml.sh` does not yet exist.

The previous live-target identity used while reviewing the candidate is historical proof of the decision, not a permanent apply precondition. The deployment wrapper must obtain a fresh reviewed-live identity during preflight before any later mutation.

## EPISTEMIC STATE

FACT:
- project architecture and deployment semantics are closed sufficiently to continue baseline migration;
- all GREEN/CLOSED session slices listed above have corresponding repository artifacts where lifecycle management is intended;
- rc.xml approved desired intent is already canonical;
- rc.xml is host-scoped and its external dependency boundaries are known sufficiently for this slice;
- the bounded rc.xml deployment wrapper is absent.

CONFLICT:
- none blocking the active boundary.

GAP:
- implement and validate the bounded rc.xml deployment wrapper against the promoted canonical payload.

UNKNOWN-GAP:
- none. Do not reopen broad Discovery.

## DEFERRED / INTERRUPTS

P2 unless they become causal to the active workflow:
- Drive Sync failed/inactive observation;
- sbctl signing-key off-machine recovery not yet proven;
- systemd-boot 261.2 vs installed systemd 261.3 drift observation;
- old snapshot/docs evidence-retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

These are not permission to interrupt the rc.xml slice.

## EXACT CURRENT CHECKPOINT

The rc.xml desired payload is promoted and inspectable.
No rc.xml deployment wrapper exists yet.
No rc.xml live mutation is authorized.

The next work is implementation of the bounded wrapper, not further rc.xml discovery.

## NEXT VALID STEP

Create `pilot/openbox-rcxml.sh` by adapting the already-proven regular-file deployment class, with only slice-specific changes:

1. canonical: `desired/host/zenbook/openbox/rc.xml`;
2. target: `~/.config/openbox/rc.xml`;
3. desired live mode: `0644`;
4. validation: `xmllint --noout`;
5. rc.xml-specific state directory and temporary-file names.

Then validate wrapper syntax and run canonical validation / observe / preflight on the actual machine.
Do not widen ownership to referenced external dependencies.
Do not generalize the wrapper class.

## PROOF REQUIRED BEFORE LIVE TARGET MUTATION

Before any rc.xml materialization:
- wrapper shell syntax passes;
- canonical XML validation passes;
- observe/preflight reports canonical, receipt, and current live identity;
- preflight captures the exact current live SHA-256 and mode as the optimistic apply precondition;
- bounded rollback state is captured and validated against that exact reviewed live identity;
- canonical identity still matches the promoted payload;
- explicit operator approval is obtained for the live apply.

If the live target changes after review, stop and re-observe/re-review. Do not overwrite silently.

## WHAT MUST NOT BE REDISCOVERED

Without new causal evidence, do not reopen:
- Arch-vs-NixOS/Gentoo base selection;
- the GREEN/CLOSED slices above;
- the rc.xml decision to remove only dead `W-e`;
- rc.xml host-scoping caused by literal local paths;
- the already-established external-dependency ownership boundary;
- secure-launch/PAM/Howdy mapping for this slice;
- broad machine Discovery.

## HANDOFF MAINTENANCE

When rc.xml closes:
- add it to the compact GREEN/CLOSED table;
- replace this active-slice detail with the next deterministic slice/checkpoint;
- keep only continuing decision-bearing facts;
- leave execution chronology and superseded reasoning in Git history.
