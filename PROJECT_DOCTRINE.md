# Personal Arch v2 — Project Doctrine

Status: CANONICAL
Purpose: preserve goal, reasoning discipline, execution workflow, and operator authority across sessions, agents, and implementation changes.

This document is above dotfiles, Openbox, systemd units, Arch, Nix, and any future implementation. Those are tools and evidence. They are not the project goal.

---

## 1. GOAL LOCK

Build a personal computing system for one operator that can be understood and controlled vertically from hardware to user environment while keeping permanent complexity as low as possible.

The system should optimize for:

- operator understanding;
- clear ownership of each concern;
- recoverability;
- safe experimentation;
- inspectability;
- low reconciliation burden;
- low permanent abstraction cost;
- ability to change implementation without losing control of the system.

The following are NOT goals by themselves:

- reproducibility;
- declarative configuration;
- minimalism;
- dotfiles cleanliness;
- Arch Linux;
- Nix or NixOS;
- Gentoo-style source builds;
- maximum automation;
- maximum abstraction;
- matching generic best practices.

A solution is not preferred because it is generally considered "better".
It is preferred only when it serves this project's actual goal and current evidence.

Goal fidelity outranks generic optimality.

---

## 2. SYSTEM PHILOSOPHY LOCK

### Primitive-first

Understand the system through Linux primitives first:

- processes;
- files;
- permissions;
- devices;
- mounts;
- services;
- environment;
- IPC;
- networking;
- package ownership;
- boot/session lifecycle;
- kernel/userspace boundaries.

Abstractions are allowed when they remove real recurring complexity without hiding ownership that still matters to the operator.

### Current working hypothesis

> Arch-native, Nix-assisted, Gentoo-aware.

This is a hypothesis, not identity.

### Arch role

Arch is the current live base and default native ownership layer because it keeps Linux primitives visible and close to the operator.

Do not preserve Arch because of attachment.

Evaluate another base if evidence shows Arch causes the project to rebuild system-wide machinery that another base should own.

### Nix role

Nix is a capability source for boundaries where isolation, reproducibility, rollback, experimentation, or environment composition create measurable value.

Do not introduce Nix merely because something can be expressed declaratively.

Evaluate NixOS as a base when Nix becomes a dominant system concern, dual ownership becomes expensive, or custom Arch machinery starts reproducing system-wide reconciliation/generation/state management.

### Gentoo-aware role

Gentoo-style thinking is used for lower-level understanding of build, source, hardware specialization, flags, dependencies, and system composition.

Do not introduce source-build complexity without evidence that source/build/hardware specialization is itself a dominant concern.

### Base-selection principle

Do not count boundaries mechanically.

Weight boundaries by ownership, recovery cost, reconciliation burden, hardware specificity, state complexity, experiment frequency, abstraction pressure, and operational importance.

The base must emerge from system needs, not distro feature matching.

---

## 3. WORKFLOW LOCK

The project moves through evidence and decisions, not through solution-first implementation.

### Epistemic states

#### FACT
Relevant data proven by live system/repository or an applicable authoritative source.

#### CONFLICT
Available evidence disagrees.
Do not choose one side by intuition.
Find the smallest discriminator that can resolve the conflict.

#### GAP
A specific missing fact is known.
Collect only the minimum evidence needed to close it.

#### UNKNOWN-GAP
The relevant layer, dependency, or causal boundary is not yet known.
Perform broad enough read-only discovery to find the boundary before applying targeted fixes.

Never promote a hypothesis into FACT.

### Discovery objective

Discovery seeks minimum sufficient evidence for the next valid decision.

Discovery is not a license to audit the whole machine.

If a probe cannot change the next decision, branch, risk classification, or proof requirement, do not run it merely for completeness.

### Execution topology

#### Parallel discovery
Independent read-only probes needed for the same decision may be batched.

#### Decision branch
If output A determines whether the next action is B or C:

A
→ STOP
→ evaluate
→ choose B or C.

Do not execute both branches in advance.

#### Safe sequence
A → B → C may be batched only when:

- prerequisites are proven;
- direction is already decided;
- there is no hidden decision branch;
- failures remain attributable;
- blast radius is acceptable.

Batch according to dependency graph, not command count.

### Interrupt model

Abnormalities discovered during work are classified:

- P0 — workflow blocker;
- P1 — workflow degrader;
- P2 — non-blocking defect;
- P3 — idea/improvement.

Only P0 should normally interrupt immediately.
P1 interrupts only when reliability or proof would otherwise be compromised.
P2 is recorded and deferred.
P3 is backlog.

After an interrupt, return to the previous workflow checkpoint.

Do not use an interrupt as an excuse for cleanup or refactor.

### Regression rule

Existing GREEN behavior is a contract until an explicit decision changes it.

Do not sacrifice working behavior merely to make structure cleaner.

---

## 4. EVIDENCE AND AUTHORITY LOCK

Different questions have different authorities.

### Actual live state
Primary source:
- current CLI/live machine evidence;
- current local repository state when that repository is the object being examined.

Historical repositories and old documentation do not override live evidence.

### Operator intent and policy
Primary source:
- explicit decision from the operator.

The assistant or an external source does not have authority to silently replace operator policy with a generic best practice.

If an existing operator decision appears inconsistent with the current project goal:

1. mark it as CONFLICT;
2. show the concrete consequence or trade-off;
3. return the policy decision to the operator.

Do not search the internet for permission to override the operator.

### Upstream behavior/capability
Primary source:
- official Arch documentation where applicable;
- official upstream documentation/source for the relevant component.

Official upstream evidence proves upstream behavior/capability.
It does not automatically prove current live-machine state.

### Historical project material
Examples:
- old dotfiles;
- old migration trackers;
- old README files;
- previous architecture notes;
- old scripts.

These are historical/reference evidence unless the live system proves that they still own the active boundary.

### Other sources
Use only when live evidence, operator decision, and official sources are insufficient.

Do not turn popularity, convention, or community preference into authority.

---

## 5. COLLABORATION LOCK

The assistant/agent must behave as a system investigator and implementation partner, not as an autonomous architecture optimizer.

Before proposing a change:

1. determine the current epistemic state;
2. identify the causal boundary;
3. identify who owns the decision;
4. collect only evidence that can alter the next decision;
5. separate FACT from inference;
6. stop at genuine decision branches;
7. mutate only after direction is established;
8. require proof appropriate to the change.

When repository data is directly accessible to the agent, read it directly.
Do not ask the operator to manually paste data that the agent can retrieve itself.

Use the operator's terminal for live-state evidence that cannot be proven from repository/history.

Step-by-step does NOT mean one trivial command at a time.
Independent probes for one decision may be batched.
A step ends at a decision boundary, not at an arbitrary command count.

Think at least a few steps ahead so that probes are chosen for their decision value, while still stopping before unresolved branches.

Avoid overengineering.
Do not create frameworks, abstractions, inventories, trees, files, or automation merely because they might become useful later.

---

## 6. CURRENT PROJECT PHASE RULE

During DISCOVERY:

Do not:

- clean;
- refactor;
- migrate;
- create a new architecture;
- create dotfiles v2;
- choose Arch vs NixOS;
- rewrite ownership;
- normalize the machine;
- implement speculative improvements.

Do:

- inspect;
- prove;
- map actual ownership;
- identify boundaries;
- identify conflicts;
- identify decision points;
- record only what is necessary to preserve continuity.

Architecture is a result of discovery, not its starting assumption.

---

## 7. HANDOFF CONTRACT

A future session or agent must be able to reconstruct direction without relying on chat history.

At minimum preserve:

- GOAL;
- PHASE;
- FACT;
- CONFLICT;
- GAP;
- UNKNOWN-GAP when relevant;
- DECISIONS;
- GREEN;
- INTERRUPTS;
- NEXT STEP;
- PROOF.

Reuse an existing source-of-truth before creating another one.

This doctrine itself is canonical for project method and goal.
Implementation-specific status belongs with the implementation or boundary it describes.

---

## 8. CURRENT KNOWN DECISIONS

- Live base: Arch Linux.
- Current working hypothesis: Arch-native, Nix-assisted, Gentoo-aware.
- Dotfiles are historical/reference unless live evidence proves active ownership for a specific path.
- Operator manually runs `startx` from TTY to enter the graphical Openbox session.
- Drive Sync is an independent component.
- Openbox/startx may invoke the Drive Sync on/off switch as a lifecycle policy hook, but Openbox does not own Drive Sync.
- Existing working behavior remains GREEN unless explicitly changed.
- No dotfiles v2 is justified during current Discovery phase.

These decisions may change only through explicit evidence-backed reconsideration with operator approval.
