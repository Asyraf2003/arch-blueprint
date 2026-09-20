# Local Workflow Scripts

Status: ACTIVE — critical desktop/session dependencies partially promoted.

## Live inventory classification

Current roots:
- `~/bin`: regular user-owned directory;
- `~/.local/bin`: regular user-owned directory.

No inspected local script is owned by pacman.

### Promoted operator-authored payloads

The following exact current scripts are required by already accepted desktop/session behavior and are promoted host-scoped for the first Zenbook reconstruction:

- `~/.local/bin/secure-launch` → `desired/host/zenbook/bin/secure-launch`;
- `~/bin/ss` → `desired/host/zenbook/bin/ss`;
- `~/.local/bin/ds` → `desired/host/zenbook/bin/ds`.

They remain host-scoped for the first clean reconstruction proof. Portable extraction is deferred until a concrete second-host requirement justifies it.

### Provider/generated entries

Do not copy these as operator-authored payloads:

- `~/.local/bin/codex` is a symlink into the Codex standalone installation under `~/.codex/packages/standalone/...`;
- `~/.local/bin/rembg` is a symlink into a pipx-managed virtual environment.

These must be reconstructed by their owning installer/provider workflow.

### Backup residue

The files:
- `secure-launch.bak-20260918-090657`;
- `secure-launch.bak-chatgpt`;
- `secure-launch.bak-pre-libsecret`

are backup artifacts and are not canonical reconstruction intent.

### Active conflict: android launcher

`~/bin/android` is operator-owned and referenced by canonical Openbox `rc.xml`, but the current script still uses `hyprctl` for Waydroid window detection/focus.

The accepted desktop/session baseline is Openbox.

Do not promote this script until live evidence determines whether `hyprctl` is still available/required or the launcher is stale from the previous Hyprland session model.

### Remaining ~/bin scripts

Other currently observed scripts remain unpromoted until they become causal or are classified:
- `bat`;
- `bt`;
- `clean-system`;
- `helpme`;
- `hypr-session-init`;
- `livewp`;
- `maria`;
- `pc-health`;
- `sai`;
- `startx`;
- `startx.hyprland-backup`;
- `update`;
- `update-pc`;
- `wifi`.

Presence alone does not make them reconstruction intent.

## Dependency notes

- `secure-launch` depends on PAM services, `pamtester`, `rofi`, and application providers. This document owns the launcher payload, not those external boundaries.
- `ss` depends on `xfce4-screenshooter`, already represented in the Zenbook package intent.
- `ds` depends on user units `drive-sync.timer` and `drive-sync.service`. Promoting the wrapper does not declare those units GREEN; their service boundary remains separately owned.

## Next discriminator

Check only whether `hyprctl` is present/resolvable and whether the canonical Openbox session currently has any legitimate Hyprland runtime ownership.

That result determines whether `android` can be retained, must be adapted, or should be replaced.
