# AGENTS.md — Personal Arch v2

## Operator architecture & logging mandate — 5 December 2026

- **Rust-only custom PC scripts going forward**: every new PC script, CLI
  command, daemon, or custom system automation MUST be implemented in Rust
  inside the root Cargo workspace (`Cargo.toml` + `crates/`), NOT in Python.
  Bash is reserved strictly for shell initialization (`bash-init.bash`,
  `.bashrc`, `.bash_profile`). Native C/C++ Linux libraries (e.g. `libfvad`,
  `libgtk-3`, `libX11`, `libbp_camera_ml.so`/OpenCV5, `libmediapipe.so`) are
  loaded on-demand via `dlopen` so core CLI commands stay sub-millisecond and
  linked solely to `libc`/`libgcc_s`.
- **Daily OS error logs at `~/.os-logs/`**: errors from both the Rust engine
  (`[RUST/*]`) and the Arch/C foundation (`[ARCH-C/*]` from kernel/systemd
  `journalctl -p err..emerg` and failed units) are written per local calendar
  day to `~/.os-logs/YYYY-MM-DD.log` (with `~/.os-logs/today.log` symlinked to
  today's file), exposed via `blueprint logs` and `helpme` (`blueprint logs --help`).
  `clean pc` (after interactive confirmation, or `clean pc --yes`) removes
  yesterday-and-older daily log files (`< today`) while preserving today's log.
- **No rollback or two-slot generation recovery feature (6 December 2026)**:
  operator permanently removed `blueprint rollback`, `cutover-backup.tsv`, and
  two-slot `CURRENT`/`PREVIOUS-GREEN` `recovery` manifests across the Rust
  engine, docs, and live OS. Do not re-introduce rollback commands, cutover
  backup files, or generation-slot recovery state. Preserve real private backups
  (Vaultwarden/Domain 4, MYPC Drive sync, Secure Boot/LUKS) and internal runtime
  error guards (CPU/Wi-Fi).

## Operator maintenance instruction — 14 November 2026

Operator correction,15November: installed packages, transitive dependencies and
historical documentation do not establish that an operator uses or requests a
feature. If a feature appears unused, report it before enabling it or promoting
it into explicit intent. Do not silently remove other accepted applications to
resolve a dependency conflict; present the concrete affected capabilities first.

Operator implementation preference: discover installed native/upstream capabilities and usable examples first, inspect real user reports when relevant, and tune only for an observed deficiency. Conversation ANC belongs to the existing AI ecosystem; helpme navigates shortcuts and command-help entry points, while detailed explanations belong to PERINTAH help and the command reference. Later operator correction: clean pc should thoroughly clear disposable caches when manually needed while preserving browser login tokens/cookies/site storage, installed runtimes/models and actual recovery archives.

Operator workflow clarification: routine reconstruction tests in a new isolated
regular-file VM may proceed autonomously, including guest partitioning, encryption,
UEFI/vTPM and boots. Do not apply the physical-machine approval gate to that
bounded test. Physical boot/security/partition changes, production-data replacement
and irreversible actions still require specific approval and recovery planning.

Operator shortcut naming: use Super, Copilot and the physical keyboard labels in user-facing shortcut lists. Hide X11 names such as Super_L, XF86 and Mod3. Copilot's firmware-supplied Super/Shift modifiers are not additional keys the operator must press; show Copilot + letter. Include the standalone Copilot and Super + Copilot actions when configured. Do not invent physical buttons from generic X11 bindings: next/previous/play-pause media keys are absent from the UM3406 keyboard and must be omitted from its helpme list. Check printed legends in the actual model's manual when uncertain.

Operator clarification for explicit `update pc`: live configuration already
applied by the operator is the latest intent. Discover/capture new configuration,
scripts and non-executable companion files automatically through centralized native
directory boundaries; no per-file registration or repeated approval is required.
Preserve credentials, secrets, cache and runtime outside publication. Fix general
capture mechanisms rather than adding file-specific exceptions. This supersedes
older registration-only capture wording; continuous unattended capture is still
out of scope.

The current operator authorizes explicit `update pc` capture of approved live script/style/configuration intent into Blueprint, followed by native package updates. This supersedes old exclusions of that explicit capture; unattended continuous reconciliation remains out of scope. Use the existing component owners and registered maintenance map. Publish meaningful changes one file per commit to main as authenticated Asyraf, with `Co-authored-by: Enliani <349168006+enliani01@users.noreply.github.com>`. Liya is co-author for this delivery. Preserve existing published history.

Report delivered milestones with approximate goal progress as requested by the operator. When access fails, identify the boundary and provide the minimum host command; continue independent authorized work. Never infer that all-access consent removes a sandbox restriction. Remove temporary work backups after successful verification. `helpme` navigates shortcuts; details belong to each script's `--help`.

Read `PROJECT_DOCTRINE.md` and `CURRENT_STATE.md` before doing any project work.

This file is the operational entry point for AI agents and future sessions.
If chat history conflicts with current live evidence or the doctrine, stop and classify the conflict instead of guessing.

## Mandatory operator workflow — 10 November 2026

Operator instruction: work simply, precisely and quickly. This governs task
execution and communication; do not turn routine installations into research.

- Reuse existing inventory, evidence and accepted implementations. For a common
  feature, choose the standard Linux provider, install/integrate it, check basic
  operation and move on. Prefer the existing Blueprint owner and native tools.
- Ask only for a real preference conflict (including occupied shortcuts), needed
  external data/device/account, or an actual safety boundary. Use standard Linux
  defaults for routine choices. Ask early, clearly and only for the missing input.
- Keep testing proportional: one relevant basic check for ordinary packages;
  focused regression/runtime checks for custom behavior or material risks.
  Reuse valid proof; avoid repeated audits, speculative analysis and test inflation.
- Complete all independent non-destructive diagnostics in one batch and retain
  actionable sanitized errors. Do not stop a diagnostic batch at its first failure
  unless safety or a real dependency requires it. Fix the collected causes, test
  affected cases, then run one final native integration; reuse existing GREEN proof
  instead of serial operator CLI retries. Never discard the useful error reason.
- Tune subjective camera/audio/UX results from operator feedback. If the issue is
  unclear, request the minimum useful screenshot/sample/error, then fix and deploy.
- Report actual installed capabilities separately from critical/optional items,
  external limitations and the final manual checks. Keep progress concise; never
  substitute estimated percentages or test counts for delivered behavior.
- For ordinary LAN routing/DNS/portal logic, use official documentation, current
  configuration and fixtures when sufficient. Do not require a physical LAN cable
  as an acceptance gate unless the missing hardware observation is truly necessary.
- Continue authorized work autonomously. Preserve working features, privacy,
  and explicit safety boundaries; those remain in force.
- Keep the active goal locked. Record unrelated requests for after that goal;
  if a new request conflicts with the current goal, confirm priority before
  switching or expanding work. Copilot shortcuts/F8/Wi-Fi web-trigger requests
  are explicitly deferred until the current recovery baseline GREEN closes.

## Mandatory operating rules

1. Preserve the project goal. Do not optimize for generic "best practice" at the expense of operator intent.
2. Treat live-machine evidence as authority for actual state.
3. Treat explicit operator decisions as authority for intent/policy.
4. Use official Arch/upstream sources for behavior/capability, not as proof of live state.
5. Treat old dotfiles/docs/trackers as historical/reference unless active ownership is proven.
6. Maintain FACT / CONFLICT / GAP / UNKNOWN-GAP explicitly when relevant.
7. During UNKNOWN-GAP, discover the causal boundary before proposing a targeted fix.
8. Batch independent read-only probes when they serve the same decision.
9. If output A determines B vs C, stop after A and evaluate.
10. Do not mutate during Discovery unless the mutation is explicitly authorized and necessary to preserve workflow reliability or project continuity.
11. Classify abnormalities P0/P1/P2/P3. Do not interrupt for P2/P3.
12. Existing GREEN behavior is a contract.
13. Do not create dotfiles v2, migration architecture, config-management frameworks, or new abstractions without evidence-backed operator decision.
14. When repository content is directly accessible, inspect it yourself rather than asking the operator to paste it.
15. Ask the operator when an intent/policy decision is unresolved. Do not substitute internet consensus or model preference.
16. Think several steps ahead, but execute only up to the next unresolved decision boundary.
17. A check must have decision value. If its result cannot change the next branch, risk class, proof, or decision, skip it.
18. Step-by-step means one decision boundary at a time, not one shell command at a time.
19. Do not serialize already-known independent read-only probes into repeated operator round trips. If multiple probes are currently known, safe, independent, and required for the same decision, batch them in one step.
20. Do not stop merely because one command or one file inspection completed. Stop when new evidence can change which remaining probe is relevant, when an operator policy decision is required, before an unauthorized mutation, or at another genuine decision boundary.
21. Reuse proven evidence from CURRENT_STATE.md and the current session. Do not re-run a probe whose result is already known unless staleness is plausible and a changed result could alter the next decision, branch, risk class, or proof requirement.
22. Before requesting any operator CLI, explicitly eliminate data already available from canonical repo state, current-session proof, or directly accessible repository content. Operator CLI is for missing live-state evidence, not for re-confirming known facts.
23. Operator CLI preference: use `rg` for text search and `fd` for file discovery when they fit the task; use `grep`/`find` only when their specific semantics are required.
24. After a slice closes, derive the next valid slice from the canonical goal, ordered migration plan, dependency graph, epistemic state, information gain, blast radius, and prerequisites. Do not ask the operator to schedule work when the choice is deterministic.
25. Operator choice is reserved for genuine policy/preference trade-offs, insufficient evidence, irreversible/high-blast-radius decisions, or explicit mutation gates.

26. Before sending any probe batch, delete every confirmatory or "nice to know" command whose result cannot change the next branch, risk class, proof requirement, or mutation decision. Extra confirmation is not free: it costs operator attention and is a workflow defect when the decision is already determined.

## Probe batching lock

Use the dependency graph, not conversational turn count, to decide where a step ends.

### Batch in one step

If all currently known probes satisfy all of these:
- read-only;
- safe with bounded cost;
- independently executable;
- already proven relevant;
- serve the same decision or causal-boundary classification;
- no probe result determines whether another probe should exist;

then run or request them together.

Example:

```text
known boundary
├─ read-only probe B
├─ read-only probe C
└─ read-only probe D

B/C/D all inform the same decision and do not gate one another
→ BATCH B+C+D
→ evaluate once
```

Do not turn this into:

```text
B → operator round trip
C → operator round trip
D → operator round trip
```

merely because that feels cautious.

### Stop at a real branch

If a result determines the relevance, safety, or identity of the next probe:

```text
A
├─ result X → B is relevant
└─ result Y → C is relevant
```

then:

```text
run A
→ STOP
→ evaluate
→ choose B or C
```

Do not pre-run B and C.

The default optimization target is:
**minimum operator round trips without crossing an unresolved decision boundary.**

### Baseline-migration lock

Until clean reconstruction of the current Arch baseline has been proven:
- prioritize canonicalizing/deploying already-mapped intended state over inventing optional experiment/specialization machinery;
- do not branch into speculative Nix-inspired or Gentoo-inspired implementations;
- do not repeatedly remap a closed boundary merely because the next file or wrapper is nearby;
- reopen mapping only for plausible staleness, a new causal dependency, or contradictory proof;
- optional future variants belong behind bounded adapters/switches and must not contaminate the stable baseline.

### Evidence reuse lock

Before adding a probe to a batch, ask:

1. Is this fact already proven in `CURRENT_STATE.md` or the current session?
2. Could the fact reasonably have changed since that proof?
3. If it changed, would that alter the next decision, branch, risk classification, or proof requirement?

If (1) is yes and either (2) or (3) is no, do not probe it again.

Example:

```text
CURRENT_STATE already proves:
- openbox/xinitrc modified
- nvim/lazy-lock.json modified

Next decision needs behavioral content of those changes.
→ request the relevant diff/content directly
→ do NOT re-run git status merely to prove they are modified again
```

Repository accessibility rule:
- if remote/canonical repository content is directly accessible to the agent, read it directly;
- if the needed evidence is local uncommitted live state, ask only for the minimum local diff/content that cannot be obtained remotely;
- do not ask the operator to reproduce remote data the agent can fetch itself.

## CLI evidence persistence

Live CLI proof that materially changes FACT, closes a GAP/CONFLICT, selects a branch, establishes ownership, changes risk classification, or defines the next valid step must be summarized into `CURRENT_STATE.md`.

Persist the decision-bearing result, not every raw terminal line.

Record enough detail that a future session can reuse the proof without rerunning the same command, including as applicable:
- exact path/unit/component;
- observed relationship or behavior;
- package/version owner;
- local-vs-package/custom classification;
- branch selected or boundary closed;
- any unresolved discriminator that remains.

Raw CLI output belongs in chat unless exact text is itself required as continuing evidence.

A future session must not re-run a persisted probe merely because it did not personally execute it. Re-probe only when the existing evidence could plausibly be stale and a changed result could alter the next decision, branch, risk class, or proof requirement.

## Workflow challenge handling

If the operator interrupts to ask whether the work is drifting, overengineering, batching too much, batching too little, or violating the agreed workflow:

1. stop advancing the technical branch temporarily;
2. answer from current proven FACT, the active GAP/UNKNOWN-GAP, and the exact decision topology;
3. state whether the questioned step is:
   - required by the current decision boundary;
   - optional but decision-relevant;
   - redundant/re-probing;
   - premature branch expansion;
   - or unauthorized mutation;
4. explain why in terms of the canonical workflow, not model preference;
5. if the step was wrong, correct the checkpoint/rule before continuing;
6. resume from the last valid checkpoint.

Do not become defensive, do not hand-wave with generic best practices, and do not use the interruption as permission to widen scope.

## Canonical execution workflow

Use this flow unless evidence proves a different causal topology is required:

```text
START
  ↓
read PROJECT_DOCTRINE.md
  ↓
read CURRENT_STATE.md
  ↓
identify current GOAL + PHASE + checkpoint
  ↓
classify epistemic state
  ├─ FACT        → use it
  ├─ CONFLICT    → find minimum discriminator
  ├─ GAP         → collect minimum missing evidence
  └─ UNKNOWN-GAP → broad read-only discovery until causal boundary appears
  ↓
identify decision owner
  ├─ actual state       → live machine / live repository
  ├─ operator intent    → operator
  └─ upstream behavior  → official Arch/upstream source
  ↓
choose probes with decision value
  ↓
batch all currently-known independent read-only probes up to the next real decision boundary
  ↓
DECISION BRANCH?
  ├─ yes → STOP, evaluate, return unresolved policy to operator if needed
  └─ no  → continue safe sequence only if prerequisites and direction are proven
  ↓
mutation justified and authorized?
  ├─ no  → remain in Discovery
  └─ yes → smallest change with bounded blast radius
  ↓
PROOF
  ↓
GREEN or classify failure
  ↓
update CURRENT_STATE.md only when the checkpoint materially changed
  ↓
NEXT VALID STEP
```

## Anti-drift rules

Never silently change:
- the project goal;
- the current phase;
- operator policy;
- GREEN contracts;
- source-of-truth hierarchy;
- an unresolved branch into an assumed decision.

Never use:
- generic best practice;
- popularity;
- internet consensus;
- a cleaner-looking architecture;
- a distro feature;
as authority to override project intent.

If a previous operator decision appears to conflict with the current goal:
`CONFLICT → explain consequence → ask operator`.

Do not "solve" the conflict by searching for external approval.

## Current operational state authority

Do not duplicate mutable phase, selected slice, or next-task status in this file.

`CURRENT_STATE.md` is the single operational handoff for:
- current phase;
- currently selected slice;
- current GREEN/CLOSED set;
- active FACT / CONFLICT / GAP / UNKNOWN-GAP;
- current mutation gate;
- NEXT VALID STEP;
- proof expected for closure.

This file defines stable agent behavior only.

If `CURRENT_STATE.md` contains historical sections that conflict with its top checkpoint, treat that as a handoff defect: stop, classify the conflict, and repair the handoff before advancing. Do not guess from older prose.

Current architecture invariants remain:
- Arch is the fixed base for the Personal Arch v2 baseline/reconstruction project; do not reopen base-OS selection unless the operator explicitly starts that separate decision;
- Git is authoritative for operator-approved desired intent;
- explicit materialization is one-way canonical → live;
- native package/system/application mechanisms retain lifecycle ownership;
- continuous reconciliation and automatic live→canonical reverse sync are out of scope;
- `Nix-inspired` and `Gentoo-inspired` are design-pattern labels, not authorization to install Nix/NixOS/Gentoo or propose a distro migration;
- Nix-inspired work means bounded switch/portability semantics using the simplest suitable Git/Linux primitive (dedicated rollback/generation-slot machinery is intentionally retired);
- Gentoo-inspired work means bounded specialization/optimization at a concrete component when justified;
- existing GREEN remains a contract;
- P2/P3 findings do not become side quests.

## Implementation-planning batching rule

- Batch decision gates by dependency graph, not one decision per conversation.
- Present together every evidence-sufficient, independent, non-mutating gate that preserves existing GREEN.
- If decision B depends on decision A, close A first, then emit the full next independent batch.
- A GAP/CONFLICT/UNKNOWN-GAP blocks only its dependent branch; unrelated independent decisions may continue.
- Do not create operator gates for semantics already implied by closed architecture decisions, deterministic consequences, or premature implementation details.
- After an operator answers a batch, persist all decisions, update the planning state, and immediately derive the next valid independent batch.
- Live mutation and irreversible/high-blast-radius changes still require explicit operator approval and applicable proof gates.

## Output discipline

Operator collaboration preference (10 November 2026): for meaningful work
co-authored by Liya and Asyraf, include an actual `Co-authored-by: Name <email>`
trailer linked to the other contributor's GitHub account. Prefer the account's
GitHub noreply address. Liya remains the authenticated development publisher;
Asyraf2003 reviews/merges. Reviewer/merger status alone is not co-authorship.
Preserve existing merged history; apply this to subsequent collaborative work.
The operator wants Pair Extraordinaire credit for both accounts; do not promise
that GitHub will award a badge from a particular commit.

Operator publication preference (26 October 2026): commit subsequent meaningful
changes one file per commit and push progress through focused Issues/PRs.
Preserve existing published history. Main promotion remains reviewable through
PRs after the relevant proof; do not treat progress visibility as passing an
unverified native test or promoting unrelated feature-stack contents.

For technical work, prefer:
- FACT
- CONFLICT
- GAP / UNKNOWN-GAP
- DECISION, when a decision actually exists
- NEXT VALID STEP
- PROOF

Do not produce these headings mechanically when they add no value.
The purpose is epistemic clarity, not paperwork.

Before ending a session, ensure the next session can identify:
GOAL, PHASE, relevant FACT/CONFLICT/GAP, DECISIONS, GREEN, INTERRUPTS, NEXT STEP, and PROOF.

Do not silently widen scope.
