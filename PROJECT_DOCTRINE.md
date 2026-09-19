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

### Operational definition of done

The primary operational goal is reached only when the project can prove reconstruction, not merely documentation.

For the current machine:
1. operator-approved desired intent is canonical and inspectable;
2. required native/generated/security recovery inputs are explicitly classified outside canonical desired state;
3. a fresh Arch installation can be rebuilt from those inputs without depending on undocumented state from the previous installation;
4. the resulting system is independently proven GREEN against the accepted behavioral contracts.

For compatible future hardware:
1. portable intent is reused unchanged where valid;
2. host-specific intent is adapted explicitly from fresh evidence;
3. reconstruction reaches an independently proven GREEN state without pretending machine-specific facts are portable.

A temporary detour through another OS, disk replacement, or machine replacement is only a test scenario. The invariant is clean reconstruction from explicit sources, not preservation of the old installation.

Understanding, discovery, documentation, declarative state, and automation are means toward that capability. They are not substitutes for reconstruction proof.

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

### Current architecture direction

Arch is the target base for Personal Arch v2 under the current completed Architecture Planning evidence. This is not an `Arch forever` decision and is not justified merely by migration cost or incumbency.

Nix may be introduced only at concrete boundaries where it materially improves ownership/reproducibility/recovery without excessive reconciliation burden. Reopen NixOS/base evaluation only when accumulated pressure becomes broad/system-wide: dominant Nix ownership, significant pacman/Nix dual ownership, multiple important boundaries needing declarative generation/convergence, coordinated generations becoming dominant, or custom system-wide reconciliation/generation machinery substantially duplicating a declarative OS.

Gentoo/source-level mechanisms remain available for concrete build, patching, or hardware-specialization needs; they are not a default system-ownership mandate.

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

### Repository retention is not lifecycle ownership

The canonical repository may retain multiple explicitly classified epistemic classes:

- authoritative operator-approved desired intent;
- non-authoritative point-in-time evidence/reference;
- implementation mechanisms;
- architecture and decision records.

Retaining a captured copy does **not** transfer lifecycle ownership from the native system that owns or generated the live state.

`core/evidence/` and `core/etc-snapshots/` are therefore evidence/reference unless a later explicit decision promotes a specific operator intent derived from them. They must never be treated as desired state merely because they are committed.

New captured evidence must earn retention by future decision value. Sensitive machine facts require an explicit retention/publication policy; private Git is not a secret vault.

### Other sources
Use only when live evidence, operator decision, and official sources are insufficient.

Do not turn popularity, convention, or community preference into authority.

---

## 5. COLLABORATION LOCK

The assistant/agent must behave as a system investigator and implementation partner, not as an autonomous architecture optimizer.

Workflow orchestration is assistant-owned once goal, architecture, dependency, risk, and evidence constraints make the next step deterministic. The operator is not the manual scheduler for already-decided architecture. After a slice closes, the assistant must derive remaining work, build the dependency graph, classify candidate slices epistemically, and select the next valid slice by prerequisite, information gain, blast radius, and evidence sufficiency.

Return a choice to the operator only when there is a genuine policy/preference trade-off, an irreversible or high-blast-radius decision, intent cannot be derived from existing decisions, evidence is insufficient to select objectively, or a live mutation gate requires approval.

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

## 6. CURRENT STATE AUTHORITY

The exact current phase, selected slice, mutation gate, GREEN/CLOSED set, and NEXT VALID STEP belong only in `CURRENT_STATE.md`.

Do not duplicate mutable operational state in this doctrine, README, or AGENTS.md. Those files define stable goal/method/agent rules and otherwise become stale competing authorities.

When a phase changes, update `CURRENT_STATE.md` rather than appending another current-phase narrative here.

### Architecture Planning objective

Transform proven live ownership/recoverability evidence into explicit boundary decisions while preserving existing GREEN and minimizing permanent complexity.

Planning is not distro feature-matching and is not a raw count of how many boundaries a tool can manage.

For each concrete boundary, reason from:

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

Use qualitative reasoning. A numeric score is optional and must never replace the causal explanation.

### Planning workflow

For one decision-bearing boundary at a time:

1. **Boundary statement**
   - name the concrete live boundary;
   - state current owner(s), current GREEN behavior, and relevant persisted evidence;
   - state why this boundary matters architecturally.

2. **Pressure assessment**
   - assess only the dimensions above that can change the decision;
   - distinguish intrinsic complexity from complexity introduced by an abstraction layer;
   - do not reward a mechanism merely for being declarative.

3. **Candidate ownership models**
   Consider only candidates justified by that boundary:
   - preserve Arch-native ownership;
   - add a local Nix boundary;
   - use source/build-level control where patching or specialization requires it;
   - preserve intentional local/generated/secret state outside declarative ownership;
   - evaluate a base-OS change only when cross-boundary evidence justifies it.

4. **Decision gate**
   Prefer the least permanent machinery that satisfies the proven need.
   - Arch remains the incumbent/preferred base while added abstraction stays local and ownership cost stays low.
   - Nix may enter locally when it materially improves a concrete boundary.
   - If Nix becomes a dominant system concern, creates significant dual ownership, or planning starts inventing system-wide reconciliation/generation machinery, treat that as evidence to evaluate NixOS as the base instead of recreating it badly on top of Arch.
   - Gentoo/source-level mechanisms are considered only where source/build specialization has concrete value; they are not a mandate for source-based system ownership.

5. **Cross-boundary coherence check**
   Before accepting a boundary decision, check whether it:
   - duplicates ownership;
   - creates bidirectional reconciliation;
   - weakens rollback or recovery;
   - introduces hidden coupling;
   - converts stable local state into unnecessary abstraction;
   - creates a system-wide concern from a local problem.

6. **Decision record**
   Persist:
   - FACT;
   - relevant GAP/UNKNOWN-GAP;
   - options actually considered;
   - decision and owner;
   - rationale;
   - preserved GREEN;
   - rollback expectation;
   - proof required before any later implementation.

7. **Planning progression**
   Continue to the next decision-bearing boundary only after the current one is decided or explicitly deferred.

### Targeted discovery escape hatch

If Architecture Planning reaches a GAP or UNKNOWN-GAP whose answer can change the boundary decision:

```text
planning boundary
→ GAP / UNKNOWN-GAP
→ minimum targeted read-only discovery
→ persist decision-bearing proof
→ return to the same planning boundary
```

Do not reopen broad Discovery.
Do not inspect adjacent subsystems unless they become causal to the same decision.
If the missing fact cannot change the decision, do not probe it.

### Mutation gate

During ARCHITECTURE PLANNING, do not:

- implement;
- clean up;
- refactor;
- harden deferred P2 findings;
- normalize live state;
- migrate;
- introduce Nix;
- create dotfiles v2;
- alter package/service ownership;
- mutate the live system merely to test an architecture idea.

Mutation becomes eligible only after:
1. the relevant boundary decision is explicit;
2. the operator approves the implementation direction;
3. rollback/proof requirements are known.

Existing GREEN remains a contract throughout planning.

### Phase exit

Architecture Planning ends only when the operator has an evidence-backed target ownership model and an ordered implementation plan with rollback/proof gates.

Implementation must not begin merely because one boundary has an obvious-looking solution.

When a phase exit is satisfied, record the transition in `CURRENT_STATE.md`. Live implementation remains gated per slice: ownership, candidate validation, rollback/recovery, preflight, bounded apply, live proof, failure handling, and checkpoint requirements must be explicit before mutation.

Architecture is a result of evidence and operator decisions, not distro ideology.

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

`CURRENT_STATE.md` is a current handoff, not an append-only project diary:
- keep only facts/decisions needed to continue from the present checkpoint;
- when a slice closes, replace its active handoff detail with a compact GREEN/CLOSED summary;
- do not preserve execution transcripts there merely because they once mattered;
- Git history is the history system;
- raw evidence belongs in evidence/history locations only when retention itself is justified.

A future agent should be able to read the current handoff quickly enough to identify the next valid decision without replaying the whole project chronology.

---

## 8. CURRENT KNOWN DECISIONS

- Live base: Arch Linux.
- Broad Discovery is CLOSED; Architecture Planning Boundaries 1–10 are CLOSED; final synthesis is approved; the bounded Alacritty pilot is GREEN / CLOSED; ordered migration has advanced to Stage 5 and `~/.bashrc` is the selected next user-session slice for read-only capture/validation.
- Arch is the target base for this Personal Arch v2 architecture version under current evidence; base selection remains reopenable only on accumulated architectural pressure.
- Nix/NixOS and Gentoo/source-level mechanisms may be considered only at concrete evidence-backed boundaries.
- Dotfiles are historical/reference unless live evidence proves active ownership for a specific path.
- Operator manually runs `startx` from TTY to enter the graphical Openbox session.
- Drive Sync is an independent component.
- Openbox/startx may invoke the Drive Sync on/off switch as a lifecycle policy hook, but Openbox does not own Drive Sync.
- Existing working behavior remains GREEN unless explicitly changed.
- Final synthesis defines Git-canonical operator intent, explicit materialized deployment, native package/system/application ownership, layered recovery, and explicit two-origin promotion without continuous reconciliation.
- Implementation Planning is authorized. Live mutation is still unauthorized until the first concrete implementation slice and its rollback/proof gates are explicitly approved.
- No dotfiles v2, cleanup, migration, hardening, or live mutation is authorized during Architecture Planning unless a later explicit boundary decision and operator approval require it.

These decisions may change only through explicit evidence-backed reconsideration with operator approval.
