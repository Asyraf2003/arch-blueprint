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
- `environment` is identical to the historical dotfiles version.
- `rc.xml` differs behaviorally:
  - Brave, Chromium, Steam, Telegram, and WhatsApp are delegated to `~/.local/bin/secure-launch` instead of being launched directly.
  - ChatGPT has a live keybinding that also delegates to `secure-launch`.
- `autostart` differs behaviorally:
  - live autostart runs `dbus-update-activation-environment --systemd --all`;
  - live autostart runs `thunar --daemon`;
  - live autostart sets wallpaper through `feh`;
  - historical explicit startup of PipeWire/WirePlumber/PipeWire Pulse and GTK portal is absent from live autostart.

This does not make historical dotfiles canonical.
It establishes the current behavioral drift only.

### Application-launch authentication boundary
Live `~/.local/bin/secure-launch` is a custom executable used by Openbox keybindings.

Its proven behavior:
- select an allowlisted application command;
- try `pamtester browser-auth "$USER" authenticate`;
- if that fails, collect the user password through `rofi`;
- authenticate the password through `pamtester system-auth`;
- execute the selected application only after successful authentication.

The custom PAM service `/etc/pam.d/browser-auth`:
- is not owned by any pacman package;
- uses `pam_howdy.so` as `sufficient`;
- falls through to `system-auth`.

`/usr/lib/security/pam_howdy.so` is owned by `howdy-git r592.d3ab993-1`.

No `secure-launch`, `browser-auth`, or `pam_howdy.so` reference was found in the checked `arch-blueprint` or historical `dotfiles` repositories.

Openbox therefore owns the keybinding/delegation point, not the face-recognition implementation.

### Session services displaced from historical Openbox autostart
At the latest live proof:
- `pipewire.service` active; triggered by `pipewire.socket`;
- `pipewire-pulse.service` active; triggered by `pipewire-pulse.socket`;
- `wireplumber.service` active and enabled;
- `xdg-desktop-portal.service` active;
- `xdg-desktop-portal-gtk.service` active.

The systemd user environment contained:
- `DBUS_SESSION_BUS_ADDRESS`;
- `DISPLAY=:0`;
- `XAUTHORITY=/home/asyraf/.Xauthority`.

`XDG_CURRENT_DESKTOP` was not present in that proof.

No current symptom makes the missing variable a blocker, so it is not an active investigation target.

## CONFLICT

Historical dotfiles documentation states several symlinks/config ownership relationships that are not true on the current live machine.

Therefore historical migration documents are reference evidence only unless revalidated live.

Historical `arch-blueprint` references also mention files that are absent from current `main`; this is P2 and not a Discovery blocker.

## GAP

The Openbox behavioral-drift gap is closed sufficiently for Discovery:
- application-launch policy delegates to the independent `secure-launch` / PAM / Howdy boundary;
- session audio/portal services remain active under systemd user ownership rather than requiring the historical explicit autostart commands;
- live Openbox autostart directly owns only the currently observed session-environment propagation, Thunar daemon launch, and wallpaper launch.

Next adjacent gap:

Determine whether Bash is the configured login shell for the operator before treating live `~/.bash_profile` and `~/.bashrc` as part of the proven TTY → manual `startx` causal path.

Do not diff or analyze those files until the login shell is proven.

## UNKNOWN-GAP

None required at this checkpoint.

The next discriminator is known: configured operator login shell.

## DECISIONS

- Current working hypothesis: Arch-native, Nix-assisted, Gentoo-aware.
- Live state outranks historical project material for actual-state questions.
- Operator decisions own intent/policy.
- Official Arch/upstream sources own upstream behavior/capability questions.
- Generic best practice does not override project goal.
- No dotfiles v2 during current Discovery phase.
- Drive Sync is independent; Openbox only invokes its lifecycle switch.
- Manual `startx` is intentional current operator workflow.
- Openbox keybindings may delegate application-launch authentication to `secure-launch`; this does not make Openbox the owner of PAM/Howdy.
- Do not restore historical Openbox autostart commands merely because they are absent from the live file while the corresponding services remain active elsewhere.

## GREEN

Preserve unless explicitly reconsidered:
- Arch live base is working.
- Manual TTY → `startx` → Openbox flow works.
- Current Openbox session works.
- Current application-launch authentication path is part of the observed live behavior and must not be normalized away during Discovery.
- PipeWire/WirePlumber/portal services are currently active.
- Existing live user environment behavior should not be normalized merely to match historical dotfiles.
- `PROJECT_DOCTRINE.md` and `AGENTS.md` are canonical and synchronized to the local `arch-blueprint` checkout.

## INTERRUPTS

- Drive Sync failed state: P2, deferred.
- Stale historical documentation references: P2, deferred.

No P0/P1 blocker currently open.

## NEXT STEP

Prove the configured login shell only:

```bash
printf '%s\n' '=== LOGIN SHELL ==='
getent passwd "$USER" | awk -F: '{print "USER=" $1 "\nLOGIN_SHELL=" $7}'
```

Stop after this output.

If the configured login shell is Bash, the next branch may inspect the already-known live-vs-historical Bash startup-file drift.

If it is not Bash, do not inspect Bash startup files as though they were proven owners of the TTY login path.

## PROOF EXPECTED

The `LOGIN_SHELL` output above.
