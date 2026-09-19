# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-19
Phase: STAGE 5 — SESSION AND SYSTEM DESIRED-STATE MIGRATION
Status: OPENBOX AUTOSTART GREEN / CLOSED — RC.XML DEPENDENCY-AWARE READ-ONLY DISCOVERY NEXT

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

Canonical method and authority:
- `PROJECT_DOCTRINE.md` — goal, philosophy, authority, architecture laws;
- `AGENTS.md` — stable execution/anti-drift rules;
- `CURRENT_STATE.md` — current phase and next step;
- live machine/repository — actual current state;
- explicit operator decision — intent/policy.

## CURRENT ARCHITECTURE INVARIANTS

- Arch is the target base under current evidence, not an `Arch forever` identity.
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

Selected next slice:
`~/.config/openbox/rc.xml`

Why it is next:
- it is behavior-bearing;
- it is part of the active Openbox user-control surface;
- persisted evidence proves it differs from historical dotfiles state;
- several bindings depend directly on local-only `~/.local/bin/secure-launch`;
- promotion therefore cannot responsibly treat rc.xml as an isolated XML blob.

Known persisted facts that should be reused:
- live rc.xml is a regular local file, not currently canonicalized by Personal Arch v2;
- historical dotfiles rc.xml is non-authoritative and differs behaviorally;
- Brave, Chromium, Steam, Telegram, WhatsApp, and ChatGPT bindings are known to delegate through `secure-launch`;
- `secure-launch` is a local executable under `~/.local/bin`, not package-owned and not previously tracked as canonical source;
- proven `secure-launch` behavior:
  - choose an allowlisted application;
  - try `pamtester browser-auth "$USER" authenticate`;
  - on failure, collect password through rofi;
  - authenticate through `pamtester system-auth`;
  - execute only after authentication succeeds;
- `/etc/pam.d/browser-auth` is local unowned PAM policy;
- it uses `pam_howdy.so` as sufficient and falls through to `system-auth`;
- `pam_howdy.so` is package-owned by `howdy-git`;
- TTY login PAM/Howdy/GNOME-Keyring ownership was already mapped earlier and should not be blindly re-probed.

These are dependency facts, not authorization to canonicalize or mutate auth state.

## EPISTEMIC STATE

FACT:
- current architecture and deployment semantics are closed sufficiently to continue Stage 5;
- the GREEN/CLOSED slices above are already proven;
- rc.xml is the next behavior-bearing selected slice;
- rc.xml directly depends on local-only secure-launch behavior;
- relevant secure-launch/PAM/Howdy ownership facts already exist.

CONFLICT:
- none currently blocking the selected rc.xml boundary.

GAP:
- refresh exact current live rc.xml identity/metadata;
- capture the direct active keybinding command surface;
- identify exactly which current bindings depend on `secure-launch`;
- determine the minimum remaining dependency fact, if any, required before an rc.xml promotion-intent decision.

UNKNOWN-GAP:
- none currently. Do not reopen broad Discovery.

## INTERRUPTS / DEFERRED

P2 and deferred unless they become causal:
- Drive Sync previously observed failed/inactive state;
- sbctl signing-key off-machine recovery is not proven;
- systemd-boot 261.2 vs installed systemd 261.3 drift observation;
- historical docs/evidence retention and publication/privacy cleanup;
- other stale historical dotfiles/documentation mismatches.

Do not harden or clean these while the selected rc.xml boundary remains valid.

## NEXT VALID STEP

Start/continue the rc.xml slice with **bounded read-only discovery only**:

1. refresh exact live `~/.config/openbox/rc.xml` type/mode/size/content identity;
2. capture its current direct active keybinding command surface;
3. classify which bindings directly invoke `secure-launch`;
4. reuse persisted secure-launch/PAM/Howdy facts;
5. collect only a missing dependency fact that can change the promotion decision;
6. if no such GAP remains, present the genuine operator promotion-intent gate.

Do not:
- mutate rc.xml;
- mutate `secure-launch`;
- mutate PAM/auth/Howdy;
- clean historical dotfiles;
- reopen broad Discovery;
- create a generalized deployment framework;
- re-probe already-persisted facts without plausible staleness plus decision value.

## PROOF EXPECTED FOR THIS SLICE

The next checkpoint should be one of:

- sufficient evidence for an rc.xml promotion-intent decision with dependency ownership explicit; or
- one precise GAP whose answer can change that decision.

Anything deeper is premature until that branch requires it.

## HANDOFF MAINTENANCE RULE

When this slice closes:
- update the compact GREEN/CLOSED list;
- replace the selected-slice section with the next valid slice;
- keep only decision-bearing current facts;
- do **not** append the whole execution chronology.

Git history already preserves how the project got here.
