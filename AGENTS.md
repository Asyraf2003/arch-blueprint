# AGENTS.md — Personal Arch v2

Read `PROJECT_DOCTRINE.md` and `CURRENT_STATE.md` before doing any project work.

This file is the operational entry point for AI agents and future sessions.
If chat history conflicts with current live evidence or the doctrine, stop and classify the conflict instead of guessing.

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

## Current phase

STAGE 5 USER-SESSION DESIRED-STATE MIGRATION; OPENBOX ENVIRONMENT INTENTIONALLY UNMANAGED / INERT; OPENBOX AUTOSTART READ-ONLY CAPTURE NEXT.

Broad Discovery is CLOSED. Architecture Planning Boundaries 1–10 are CLOSED and the synthesis is operator-approved.

Primary task:
preserve the closed GREEN Alacritty, Bashrc, Bash-profile, openbox-session-start, and xinitrc slices without generalizing them into framework machinery. Openbox `environment` is intentionally unmanaged/inert under current evidence: no canonical payload, wrapper, receipt, rollback, mutation, or mode normalization. Next selected behavior-bearing sibling is `~/.config/openbox/autostart`; refresh only its exact current live content/metadata, shell validity, direct command surface, and comparison to historical reference. Keep rc.xml, secure-launch, PAM/auth, and unrelated historical drift out of scope.

Do not perform distro feature-matching or choose a platform by counting managed boundaries.

For each boundary, assess only decision-relevant aspects of:
- ownership;
- coupling;
- state complexity;
- recovery cost;
- reproducibility value;
- rollback value;
- reconciliation burden;
- hardware specificity;
- experiment frequency;
- abstraction pressure.

Current direction:
- Arch is the target base for this Personal Arch v2 architecture version under current evidence, not an `Arch forever` identity.
- Git owns operator-approved desired intent; deployment is explicit and materialized; native package/system/application mechanisms retain their lifecycle ownership.
- Nix is allowed only as a bounded local mechanism when concrete evidence justifies it; accumulated broad/system-wide pressure is required to reopen NixOS/base evaluation.
- Gentoo/source-level mechanisms remain bounded tools for concrete build/patch/specialization needs; accumulated source/build pressure is required to reopen a source-oriented base evaluation.
- Continuous reconciliation and automatic live→canonical reverse sync are not part of the target architecture.
- Existing GREEN remains a contract.
- P2 findings remain recorded/deferred and must not become side quests.

If a planning boundary exposes a decision-relevant GAP/UNKNOWN-GAP, run only minimum targeted read-only discovery, persist the result, and return to the same planning boundary. Do not reopen broad Discovery.

Current task:
Stage 5 `~/.xinitrc` mutation gate is READY. Concrete rollback artifact `/home/asyraf/.local/state/personal-arch-v2/xinitrc/rollback.pending.lsJTdU` faithfully records type SYMLINK, exact target `/home/asyraf/projects/arch/dotfiles/openbox/xinitrc`, resolved SHA-256 `2df74dc8b88186e29d3602fe335f9c0e8e3e38fb9689b496e2ac8854cb874364`, and mode 0755; live stayed unchanged after capture. Await explicit approval for the exact symlink→regular materialization command. Do not mutate the live target, clean historical state, harden P2 findings, or widen beyond the selected Bash slice. Stage 4 Alacritty is already GREEN/CLOSED; Stage 5 mutations remain gated per slice.

Before any live mutation, require explicit approval of the concrete implementation slice plus its ownership, candidate validation, rollback/recovery, preflight, bounded apply, live proof, failure, and checkpoint gates.

If implementation planning exposes a real decision-relevant GAP/CONFLICT, investigate only that bounded question. Do not reopen broad Discovery or invent new architecture boundaries merely because implementation details remain undecided.

## Implementation-planning batching rule

- Batch decision gates by dependency graph, not one decision per conversation.
- Present together every evidence-sufficient, independent, non-mutating gate that preserves existing GREEN.
- If decision B depends on decision A, close A first, then emit the full next independent batch.
- A GAP/CONFLICT/UNKNOWN-GAP blocks only its dependent branch; unrelated independent decisions may continue.
- Do not create operator gates for semantics already implied by closed architecture decisions, deterministic consequences, or premature implementation details.
- After an operator answers a batch, persist all decisions, update the planning state, and immediately derive the next valid independent batch.
- Live mutation and irreversible/high-blast-radius changes still require explicit operator approval and applicable proof/rollback gates.

## Output discipline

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
