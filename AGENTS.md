# AGENTS.md — Personal Arch v2

Read `PROJECT_DOCTRINE.md` before doing any project work.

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

## Session startup fact

Current graphical-session path is operator-controlled:

`TTY login → manual startx → xinit → ~/.xinitrc → openbox-session-start → openbox-session → Openbox`

Drive Sync is an independent component.
The Openbox session may switch it on/off as lifecycle policy, but does not own it.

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
