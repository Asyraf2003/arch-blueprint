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
batch independent read-only probes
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

DISCOVERY.

Primary task:
map the actual personal computing system and its ownership boundaries with minimum sufficient evidence.

Not current tasks:
cleanup, refactor, migration, distro selection, reproducibility redesign, or architecture implementation.

## Current known system direction

Working hypothesis:

> Arch-native, Nix-assisted, Gentoo-aware.

Linux primitives remain the primary mental model.

Arch is the live base.
Nix is a boundary capability when justified.
Gentoo-style source/build awareness is diagnostic/specialization knowledge, not a mandate to increase build complexity.

The hypothesis may be rejected when evidence warrants it.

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
