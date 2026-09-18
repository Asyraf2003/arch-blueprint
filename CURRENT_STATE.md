# CURRENT_STATE — Personal Arch v2

Updated: 2026-09-18
Phase: DISCOVERY
Status: ACTIVE CHECKPOINT

This file is the current operational handoff.
It records only evidence and decisions needed to continue Discovery.
Historical material belongs elsewhere.

## GOAL

Understand and control the personal computing system vertically from hardware to user environment while keeping permanent complexity as low as possible.

Canonical method and authority rules:
- `PROJECT_DOCTRINE.md`
- `AGENTS.md`

## PHASE

DISCOVERY.

Do not clean, refactor, migrate, create dotfiles v2, choose Arch/NixOS, or implement speculative architecture.

## FACT

### Live base
- Arch Linux.
- Kernel observed: `7.2.6-arch2-1`.
- ASUS Zenbook 14 UM3406GA.
- Openbox is the active graphical window manager.

### Repository state
- `~/projects/arch/arch-blueprint` is the canonical project-doctrine repository.
- `arch-blueprint/main` was synchronized with `origin/main` after doctrine/agent creation.
- `~/projects/arch/dotfiles` is historical/reference by default, not global live truth.
- Dotfiles active ownership must be proven per path.

### Dotfiles local changes observed
At the last proof:
- `nvim/lazy-lock.json` modified.
- `openbox/rc.xml` modified.
- `openbox/xinitrc` modified.

Do not reset, discard, overwrite, clean, or commit these changes merely for hygiene.

### Graphical session startup
Operator-controlled startup is proven:

```text
login TTY1
→ operator manually runs startx
→ /usr/bin/startx
→ xinit
→ ~/.xinitrc
→ ~/projects/arch/dotfiles/openbox/xinitrc
→ ~/.local/bin/openbox-session-start
→ /usr/bin/openbox-session
→ Openbox
```

There is no hidden automatic `startx` trigger in the proven path.

### Drive Sync
- `~/.local/bin/openbox-session-start` calls `ds on` before Openbox and `ds off` when the session exits.
- `ds` controls:
  - `drive-sync.timer`
  - `drive-sync.service`
- Operator decision: Drive Sync is an independent component.
- Openbox/startx may use its on/off switch as a lifecycle policy hook.
- Openbox does not own Drive Sync.
- Last observed state:
  - timer disabled;
  - timer inactive;
  - service failed.
- This is currently P2 because it does not block the active Discovery workflow or Openbox session.

### Live user-config ownership already proven
- `~/.xinitrc` → symlink to `~/projects/arch/dotfiles/openbox/xinitrc`.
- `~/.config/nvim` → symlink to `~/projects/arch/dotfiles/nvim`.
- `~/.config/openbox/rc.xml` → regular live file.
- `~/.config/openbox/autostart` → regular live file.
- `~/.config/openbox/environment` → regular live file.
- `~/.config/alacritty/alacritty.toml` → regular live file.
- `~/.bashrc`, `~/.bash_profile`, `~/.gitconfig` are regular live files and differ from their historical dotfiles equivalents.
- `dot` command was not present in PATH during live proof.

### Openbox live-vs-historical comparison
Latest discriminator:
- `rc.xml` → DIFFERS from historical dotfiles version.
- `autostart` → DIFFERS from historical dotfiles version.
- `environment` → IDENTICAL to historical dotfiles version.

This does not make dotfiles canonical.
It only establishes per-file relationship.

## CONFLICT

Historical dotfiles documentation states several symlinks/config ownership relationships that are not true on the current live machine.

Therefore historical migration documents are reference evidence only unless revalidated live.

Historical `arch-blueprint` references also mention files that are absent from current `main`; this is P2 and not a Discovery blocker.

## GAP

Current active Discovery gap:

Determine the behavioral drift in:
- live `~/.config/openbox/rc.xml` versus historical `dotfiles/openbox/rc.xml`;
- live `~/.config/openbox/autostart` versus historical `dotfiles/openbox/autostart`.

The purpose is NOT cleanup.
The purpose is to discover current Openbox ownership/evolution and the next relevant dependency boundary.

`environment` does not need further comparison now because it is already proven identical.

## UNKNOWN-GAP

None required at this checkpoint.
The current causal boundary is known: active Openbox user configuration.

## DECISIONS

- Current working hypothesis: Arch-native, Nix-assisted, Gentoo-aware.
- Live state outranks historical project material for actual-state questions.
- Operator decisions own intent/policy.
- Official Arch/upstream sources own upstream behavior/capability questions.
- Generic best practice does not override project goal.
- No dotfiles v2 during current Discovery phase.
- Drive Sync is independent; Openbox only invokes its lifecycle switch.
- Manual `startx` is intentional current operator workflow.

## GREEN

Preserve unless explicitly reconsidered:
- Arch live base is working.
- Manual TTY → `startx` → Openbox flow works.
- Current Openbox session works.
- Existing live user environment behavior should not be normalized merely to match historical dotfiles.
- `PROJECT_DOCTRINE.md` and `AGENTS.md` are canonical and synchronized to the local `arch-blueprint` checkout.

## INTERRUPTS

- Drive Sync failed state: P2, deferred.
- Stale historical documentation references: P2, deferred.

No P0/P1 blocker currently open.

## NEXT STEP

Read-only diff of ONLY the two Openbox files already proven to differ:

```bash
diff -u   "$HOME/projects/arch/dotfiles/openbox/rc.xml"   "$HOME/.config/openbox/rc.xml" || true

printf '\n=== AUTOSTART DIFF ===\n'

diff -u   "$HOME/projects/arch/dotfiles/openbox/autostart"   "$HOME/.config/openbox/autostart" || true
```

Stop after this output.
Do not fix or normalize either side.

## PROOF EXPECTED

The two diffs above.

The next decision must be based on what behavioral ownership/dependencies those diffs reveal.
