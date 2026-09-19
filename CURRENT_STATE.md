# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-19
Phase: STAGE 5 — SESSION AND SYSTEM DESIRED-STATE MIGRATION
Status: OPENBOX RC.XML PROMOTED / CANONICAL — DEPLOYMENT WRAPPER NEXT

This file is the **single current operational handoff**.
It is intentionally compact. Completed chronology belongs to Git history, not to an ever-growing current-state transcript.

## GOAL

Build one personal computing system that the operator can understand and control vertically from hardware to user environment while keeping permanent complexity low.

Operational success requires **clean reconstruction proof**:

```text
explicit operator intent
+ explicitly classified native/generated/security recovery inputs
→ fresh Arch
→ reconstruct
→ independently prove GREEN
```

The same model must later survive compatible new hardware by reusing portable intent and explicitly adapting host-specific intent from fresh evidence.

### Foundation model for this project

```text
Arch-native base
    + Nix-inspired switch semantics when portability/experiments need them
    + Gentoo-inspired specialization when optimization/experiments need it
    + Git as canonical history/backbone
```

`Nix-inspired` does not mean Nix/NixOS is expected to be installed. It means stable/current/experiment/previous-GREEN, promotion, portability, and rollback semantics implemented with the simplest suitable Linux/Git primitive.

`Gentoo-inspired` does not mean Gentoo is expected to be installed. It means bounded per-component tuning such as flags, wrappers, patches, PKGBUILD/build options, or source optimization when a concrete need appears.

Hexagonal switching applies only where multiple implementations are useful: stock/native, experimental, or optimized. The current Stage 5 focus is **not** to build those future experiment areas; it is to finish turning the current Arch machine into a reconstructable baseline.

Canonical method and authority:
- `PROJECT_DOCTRINE.md` — goal, philosophy, authority, architecture laws;
- `AGENTS.md` — stable execution/anti-drift rules;
- `CURRENT_STATE.md` — current phase and next step;
- live machine/repository — actual current state;
- explicit operator decision — intent/policy.

## CURRENT ARCHITECTURE INVARIANTS

- Arch is the fixed base for Personal Arch v2 baseline/reconstruction. Do not reopen base-OS selection inside this project unless the operator explicitly requests that separate decision.
- `arch-blueprint` is canonical for operator-approved desired intent and project doctrine.
- historical `dotfiles` is reference only unless active ownership is proven for a path.
- canonical desired state and deployed live state are distinct.
- deployment is explicit one-way materialization: canonical → live.
- no automatic live→canonical reverse sync.
- no continuous reconciliation daemon.
- native package/system/application mechanisms retain lifecycle ownership.
- generated credentials, crypto/security enrollment, package DBs, runtime state, and personal data are not automatically Git-owned desired state.
- existing GREEN behavior is a contract until explicitly changed.
- abstraction/generalization must be earned by repeated concrete need.

## REPOSITORY EVIDENCE CLASSIFICATION

`core/evidence/` and `core/etc-snapshots/` contain point-in-time captured machine evidence from earlier work.

They are **non-authoritative evidence/reference**, not desired state merely because they are committed.
Their presence does not transfer lifecycle ownership away from the native system.

Known hygiene debt, currently P2:
- some old docs still describe baseline snapshots with stronger restore authority than Personal Arch v2 now intends;
- evidence-retention/privacy/publication policy is not yet fully normalized.

Do not interrupt the active rc.xml path to clean this unless it becomes causally blocking.
Do not add new raw machine snapshots merely for completeness.

## PROVEN DEPLOYMENT CLASS

The bounded deployment mechanism has real implementation and live proof. It is not doctrine-only.

For managed file slices the proven flow is:

```text
canonical
→ validate/preflight
→ optimistic reviewed-live precondition
→ bounded rollback capture + validation
→ staged materialization
→ post-apply proof
→ latest-successful receipt update
```

Failure before successful proof/receipt must not advance the successful receipt.
Rollback/recovery remains slice-bounded.

Generated receipts/rollback state live under:
`${XDG_STATE_HOME:-$HOME/.local/state}/personal-arch-v2/...`
and are not canonical Git history.

Do not generalize the wrappers into a framework merely because several files now share a class.

## GREEN / CLOSED USER-SESSION SLICES

The following are already closed and must not be rediscovered without staleness evidence:

- Alacritty — canonicalized, deployed, independently GREEN/CLOSED.
- `~/.bashrc` — exact approved live baseline; host-scoped; GREEN/CLOSED.
- `~/.bash_profile` — exact approved portable baseline; GREEN/CLOSED.
- `~/.local/bin/openbox-session-start` — exact approved portable baseline; GREEN/CLOSED.
- `~/.xinitrc` — portable desired payload; historical-dotfiles symlink ownership replaced by regular materialized file; GREEN/CLOSED.
- `~/.config/openbox/environment` — intentionally unmanaged/inert under current evidence; no deployment lifecycle.
- `~/.config/openbox/autostart` — exact approved host-scoped baseline; GREEN/CLOSED.

Openbox autostart external wallpaper remains personal-data state, not canonical config ownership.

Exact canonical payloads are under `desired/`.
Bounded deployment implementations are under `pilot/`.
Do not duplicate their full payload/proof transcripts here.

## CURRENT SELECTED SLICE — OPENBOX RC.XML

Selected slice:
`~/.config/openbox/rc.xml`

Current live proof:
- target is a regular non-symlink file;
- mode `0644`;
- size `29639` bytes;
- SHA-256 `cea32a3118d15a9d496149dfbf741fb8d1c84d8ba9ca77efdb6fb3c82f55b316`;
- `xmllint --noout`: PASS;
- direct keybinding command surface was captured;
- six bindings directly invoke `~/.local/bin/secure-launch`: Brave, Chromium, Steam, Telegram, WhatsApp, and ChatGPT;
- persisted secure-launch/PAM/Howdy dependency evidence remains authoritative and is reused rather than re-probed.

Operator decision:
- exact-current rc.xml is NOT approved unchanged;
- dead `W-e → kfmclient openProfile filemanagement` is classified as stale defect and must not be promoted;
- `kfmclient` does not resolve in live PATH;
- working `W-f → thunar` remains preserved;
- exact validated candidate SHA-256 `4c7dc78ee7ee7456da9304cee5c1982193388ddfb5c74b05f490d747db2c6889` is APPROVED for promotion as HOST-SCOPED desired intent for `zenbook`;
- approved desired mode is `0644`;
- literal `/home/asyraf/...` paths remain unchanged and are the reason this representation is host-scoped;
- `secure-launch`, `/home/asyraf/bin/android`, `/home/asyraf/bin/ss`, and `/home/asyraf/.config/rofi/emoji-grid.rasi` remain external dependency boundaries;
- no abstraction/template to `$HOME`, cleanup, normalization, reformatting, keybinding redesign, or unrelated dependency promotion is authorized;
- removal of dead `W-e` is the only approved behavior/content change.

Bounded candidate:
- source baseline was rechecked against the reviewed live SHA-256 before candidate creation;
- only raw source lines 260–268, the exact `W-e` keybind node, were removed;
- candidate path used for proof: `/tmp/rc.xml.candidate`;
- candidate SHA-256: `4c7dc78ee7ee7456da9304cee5c1982193388ddfb5c74b05f490d747db2c6889`;
- candidate size: `29392` bytes;
- candidate XML validation: PASS;
- unified diff proves only the nine-line `W-e` node was removed;
- XPath count for `W-e` in candidate: `0`.

Remaining direct candidate dependencies observed:
- all remaining bare executables checked from the captured command surface resolve under `/usr/bin`;
- local direct paths `/home/asyraf/bin/android`, `/home/asyraf/bin/ss`, and `/home/asyraf/.config/rofi/emoji-grid.rasi` exist as regular files;
- neither `/home/asyraf/bin` nor `/home/asyraf/.config/rofi` is inside a Git worktree;
- none of those three files is owned by a pacman package;
- repository search found no canonical source for those local payloads in `arch-blueprint`; historical dotfiles only references them from rc.xml;
- they are therefore current local-only external dependencies of the rc.xml candidate under present evidence;
- this classification does not promote or absorb those dependency payloads into the rc.xml slice.

The candidate is therefore distinct from the current live file. Any later promotion, canonical hash, preflight, rollback, deployment, or receipt proof must use the candidate identity above, not the rejected exact-current live identity.

## EPISTEMIC STATE

FACT:
- current architecture and deployment semantics are closed sufficiently to continue Stage 5;
- the existing GREEN/CLOSED slices remain contracts;
- exact-current rc.xml promotion has been rejected by operator decision;
- a bounded replacement candidate exists and has passed XML and exact-diff proof;
- stale `W-e` is absent from that candidate and no other rc.xml semantics were changed;
- secure-launch/auth dependency facts are already persisted;
- remaining checked direct command targets are present after removal of the dead `kfmclient` binding.

CONFLICT:
- none currently blocking this boundary.

GAP:
- canonical promotion is complete; bounded rc.xml deployment wrapper has not yet been built/validated against the promoted payload.

UNKNOWN-GAP:
- none. Do not reopen broad Discovery.

## INTERRUPTS / DEFERRED

P2 and deferred unless they become causal:
- Drive Sync previously observed failed/inactive state;
- sbctl signing-key off-machine recovery is not proven;
- systemd-boot 261.2 vs installed systemd 261.3 drift observation;
- historical docs/evidence retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

Do not harden or clean these while the selected rc.xml boundary remains valid.

## NEXT VALID STEP

Canonical promotion is complete on remote `main` at commit `0fb36062fa3fb41dc8f1f79c3bbd8af7cc20bdec`.

1. build bounded `pilot/openbox-rcxml.sh` by reusing the proven regular-file deployment class;
2. use canonical `desired/host/zenbook/openbox/rc.xml`, target `~/.config/openbox/rc.xml`, desired mode `0644`, XML validation via `xmllint --noout`, and slice-specific state/temporary names;
3. validate wrapper syntax plus canonical validation/observe/preflight on the actual machine before rollback preparation;
4. preserve external dependency boundaries without absorbing them into rc.xml ownership;
5. no live rc.xml mutation is authorized before rollback preparation is proven and explicit apply approval is given.

Do not:
- mutate rc.xml, secure-launch, PAM/auth/Howdy, or historical dotfiles;
- canonicalize referenced local dependencies merely because rc.xml invokes them;
- clean/reformat/normalize unrelated rc.xml content;
- create generalized deployment machinery.

## PROOF EXPECTED FOR THIS SLICE

Canonical promotion proof is complete:
- remote `main` commit `0fb36062fa3fb41dc8f1f79c3bbd8af7cc20bdec` adds `desired/host/zenbook/openbox/rc.xml`;
- remote Git blob `e15a4aad888977ae4de239209083de4e7c4cacaf` matches the staged blob previously proven to have SHA-256 `4c7dc78ee7ee7456da9304cee5c1982193388ddfb5c74b05f490d747db2c6889`, mode `100644`, and valid XML.

The next checkpoint must prove:
- bounded `pilot/openbox-rcxml.sh` reuses the proven regular-file deployment class with only slice-specific path/mode/XML-validation changes;
- wrapper syntax/validation/observe/preflight pass on the actual machine;
- live mutation remains blocked until rollback preparation is proven and explicit apply approval is given.

All implementation proof is anchored to the approved candidate identity above, never the rejected exact-current live baseline.

## HANDOFF MAINTENANCE RULE

When this slice closes:
- update the compact GREEN/CLOSED list;
- replace the selected-slice section with the next valid slice;
- keep only decision-bearing current facts;
- do **not** append the whole execution chronology.

Git history already preserves how the project got here.
