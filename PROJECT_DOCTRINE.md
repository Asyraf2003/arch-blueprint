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

Operator acceptance lock (21 October 2026): the README in the private credentials
repository is the sole operator guide, readable on the operator's phone. It must
include initial GitHub access/clone and every instruction needed to reach the
accepted workstation. Requiring another guide, AI directions, improvised commands
or trial-and-error fails that reconstruction attempt even if manual repair later
works. Correct the cause/guide and prove the corrected path.

Latest recovery decisions (22 October 2026; implementation pending): Android
and PC are the primary reciprocal recovery sources for Vault, credentials and
reconstruction inputs. The operator retains four emergency anchors: main email,
Google password, Google backup codes and a separate recovery-package passphrase.
No mandatory USB is introduced. Code/intent and the sole guide remain in the
selected repositories; new raw credentials and package-opening keys are not
Git payload. Existing private inputs are not removed/rotated until a focused
migration proves recovery. The encrypted package storage/transfer and off-device
emergency copy remain explicit design choices; a Google login/Authenticator
does not itself establish backup-decryption capability.

Google Drive holds only the approved media, documents and downloads trees as
original browsable files under `mypc`. Local deletion does not delete their
Drive copies. It is not a home-directory backup or an implicit recovery-kit
store. Other nonregenerable project/application state requires explicit owner
mapping; a source repository alone does not establish its recovery.

These decisions supersede the 21 October permission to hold all recovery
material, including raw secrets, in the two private repositories. Reuse existing
native backup/restore and lifecycle owners; design discussion does not authorize
secret migration, upload or runtime activation. Use stored inputs automatically
where the native boundary permits; necessary manual/provider input remains
prompted and explained in the same private guide.
24 October operator interaction policy: the ordinary paired PC/Android path
should be clone → connect → automatic native recovery using previously enrolled
keys. Keep routine opening material in private local/device storage outside Git
and transfer it only through the authenticated paired channel. The independent
passphrase capsule is the emergency route, not a recurring normal-path prompt.
Hashes bind the selected bytes; native keys perform decryption. Enroll/pin the
pair once, preserve its material, and ask only a native device/account action
that cannot actually be automated. Continue the ordered A–H goal through stage8;
closing a code/metadata slice alone is not an end-of-goal scheduling gate.
24 October Actions quota steering: the operator reports the included2,000
minutes exhausted and selects local continuation while costs are unclear. Keep
working and committing locally; hold pushes/merges that trigger new hosted CI.
Do not change billing, budgets, visibility or workflow/account settings implicitly.
Preserve accepted GREEN evidence and distinguish local proof from hosted proof;
this does not authorize unrelated feature-stack promotion to main.

Latest operator decisions override historical policy. Escalate an older fact
only for a concrete critical consequence that remains undecided.

Failure handling (latest operator clarification, 21 October 2026): record a
component failure and continue all independent work. Mark dependent work BLOCKED
with its missing prerequisite; do not run it blindly. The final "Welcome to Arch
Frankenstein" includes a short successful/failed/skipped/blocked summary, including
partial results. The welcome text is not a readiness certificate: only a target
with all required contracts proven may be reported GREEN. Foundation failures
block their dependents, not independent reporting or recovery instructions.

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

### Three-foundation architecture

Personal Arch v2 is built around three conceptual foundations. The names Nix and Gentoo describe **borrowed design ideas**, not required products or future distro migrations.

#### Foundation 1 — Arch-native base

Arch is the real operating-system base for this project version.

- pacman owns normal package lifecycle;
- systemd/native mechanisms own their normal runtime/lifecycle state;
- `pacman -Syu` should remain a normal update path;
- the current machine must first become reconstructable from explicit repository intent plus explicitly classified recovery inputs;
- do not create a parallel package/config universe merely to imitate another distro.

The immediate project mission is to turn the current working Arch installation into a reproducible, inspectable baseline that can be wiped and rebuilt back to GREEN.

#### Foundation 2 — Nix-inspired switch semantics

Borrow these ideas when a boundary actually benefits from them:

- stable/current/experiment/previous-GREEN states;
- explicit promotion of a tested experiment;
- fast rollback to a known-good implementation;
- portability across machines by separating portable intent from host-specific adapters;
- isolation of experiments from the stable path;
- deterministic selection of which implementation is active.

This does **not** imply installing Nix, using the Nix language/store/daemon, writing flakes, Home Manager, or migrating to NixOS.

Implement the idea with the smallest native primitive that fits the boundary, for example:

- Git commit/history;
- Git branch/ref when a real parallel experiment needs it;
- symlink/selector;
- wrapper;
- explicit materialized file;
- bounded adapter switch.

Package updates and local creativity are separate concerns. A broken experiment should be switchable back to stock or previous-GREEN without requiring the whole Arch system to stop updating.

#### Foundation 3 — Gentoo-inspired specialization

Borrow Gentoo-style thinking only where a concrete component deserves deeper tuning or experimentation:

- runtime flags;
- feature enable/disable choices;
- wrappers/environment policy;
- patches;
- Arch PKGBUILD/build options;
- source-level optimization;
- hardware/workload-specific specialization.

Escalate gradually. Prefer stock package + config first, then runtime specialization, then source/build specialization only when evidence justifies it.

Whenever practical, pacman remains the installed-package lifecycle owner even for a locally specialized Arch package.

Do not turn the whole machine into a source-build project because one application benefits from tuning.

### Hexagonal switch principle

For boundaries that genuinely need alternatives, model the system as:

```text
stable capability / operator intent
          |
          +-- stock/native adapter
          +-- experimental adapter
          +-- optimized/specialized adapter
```

The center should not depend on one experimental implementation. If an edge breaks, the system should be able to select a previous-GREEN or stock adapter where the boundary permits it.

Do not add switches to stable one-path configuration merely for architectural aesthetics.

### Git backbone

Git is the history and collaboration mechanism for operator-authored canonical state.

- use Git history instead of manual `version-1/version-2/final2` archives;
- use a separate experimental branch/ref only when a real parallel experiment needs one;
- promotion means the chosen state becomes canonical intent;
- historical rollback means selecting/reverting to a known-good Git state;
- deployment rollback remains a separate short-term safety mechanism for a failed live apply.

Git history is not a reason to symlink every live file into a repository. Live representation remains boundary-specific and follows the explicit materialization policy.

### Current priority lock

Optional Nix-inspired experiment switching and Gentoo-inspired specialization are **future capabilities**, not work that must be invented during baseline migration.

Until the current Arch baseline is reconstructable:

```text
foundation
→ map the current machine sufficiently
→ canonicalize intended current state
→ deploy/prove it
→ reconstruct fresh Arch
→ prove GREEN
```

Only open a new experiment/specialization area earlier when a concrete current requirement demands it.

The project must not branch into speculative Nix/Gentoo-style machinery while ordinary current Arch state still needs to be captured and made reconstructable.

---
## 3. WORKFLOW LOCK

The project moves through evidence and decisions, not through solution-first implementation.

### Macro workflow

The project has a simple direction:

```text
FOUNDATION
→ MAP
→ MIGRATE/CANONICALIZE
→ DEPLOY + PROVE
→ CLEAN RECONSTRUCTION
→ OPTIONAL EXPERIMENT / SPECIALIZATION
```

Foundation defines ownership and safety rules.
Mapping discovers enough of the existing machine to know what must be preserved, regenerated, externalized, or intentionally dropped.
Migration turns already-understood intended state into canonical/reconstructable state.
Reconstruction proves the repository and recovery model actually work.
Experiment/specialization is a later optional layer, not a prerequisite for baseline reconstruction.

### Mapping closure rule

Once a boundary has been mapped sufficiently and the decision-bearing proof is persisted, **stop mapping it** unless:

- plausible staleness could change the current decision;
- a new dependency becomes causal;
- a reconstruction/proof failure contradicts the persisted model.

During migration, prefer moving known intended state into canonical/reconstructable form over repeatedly re-checking already-closed facts.

Do not confuse rigor with re-measuring the same file before every nearby step.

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

3. **Candidate implementation models**
   Consider only candidates justified by that boundary:
   - preserve the stock Arch-native path;
   - add a bounded Nix-inspired switch/variant semantic using ordinary Git/Linux primitives when experimentation, portability, or quick rollback has concrete value;
   - add a bounded Gentoo-inspired specialization adapter when tuning, patching, build options, or hardware/workload optimization has concrete value;
   - preserve intentional local/generated/secret state outside canonical desired ownership when that is the correct native boundary.

4. **Decision gate**
   Prefer the least permanent machinery that satisfies the proven need.
   - Arch remains the actual base and native lifecycle owner.
   - Nix-inspired means generation/switch/rollback/portability semantics, not a requirement to install or adopt Nix tooling.
   - Gentoo-inspired means bounded specialization, not a requirement to install Gentoo or source-build the whole system.
   - Keep stock/previous-GREEN fallback where a replaceable experimental or specialized adapter justifies it.
   - Do not invent an experimental/specialization layer for a stable single-path boundary merely because the pattern exists.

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
- introduce speculative experiment/specialization machinery unrelated to the active requirement;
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

## 8. STABLE KNOWN DECISIONS

- Arch is the actual base for Personal Arch v2.
- The first major success criterion is faithful clean reconstruction of the current Arch machine to GREEN from explicit repository intent plus explicitly classified recovery inputs.
- Nix-inspired and Gentoo-inspired are conceptual patterns only unless the operator later explicitly requests an actual tool for a concrete need.
- Nix-inspired semantics cover portability, stable/current/experiment/previous-GREEN selection, promotion, and rollback using the simplest appropriate Git/Linux primitive.
- Gentoo-inspired semantics cover bounded optimization/specialization using flags, wrappers, patches, PKGBUILD/build options, or source-level tuning where evidence justifies it.
- Hexagonal switching is used only at boundaries that genuinely benefit from replaceable stock/experimental/optimized adapters.
- `pacman -Syu` remains the normal package-update path; local experiments should not unnecessarily freeze the base lifecycle.
- Git is canonical history for operator-authored intent; do not create manual version-directory history that duplicates Git.
- Historical dotfiles are reference unless active ownership is proven for a specific path.
- Existing GREEN behavior remains contract unless an explicit decision changes it.
- Once a boundary is sufficiently mapped, migration should consume that proof rather than repeatedly rediscovering it without staleness or a new causal GAP.
- Optional experiment/specialization areas must not distract from completing the reconstructable Arch baseline.

Mutable phase, active slice, and next step belong only in `CURRENT_STATE.md`.
