# Local Workflow Scripts

Status: CRITICAL BASELINE DEPENDENCIES GREEN/CLOSED — excluded app cleanup deferred to separate slice.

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

### Android launcher excluded from initial baseline

Live evidence established:
- `hyprctl=ABSENT`;
- current window-manager process is Openbox;
- no Hyprland process/session is active.

The existing `~/bin/android` script therefore contains stale Hyprland-specific behavior.

Operator explicitly excluded the Android/Waydroid PC ecosystem from the initial reconstruction baseline.

Decision:
- do not adapt or promote `~/bin/android`;
- remove the canonical Openbox shortcut that invoked it;
- keep the live script only as historical/residual state until a separate cleanup mutation is explicitly approved;
- optional Waydroid support may return later as a separate application/experiment boundary.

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

## Next step

The Android discriminator is closed by live evidence plus operator intent.

Continue classifying remaining local scripts by reconstruction relevance. Do not promote Hyprland/session leftovers merely because they still exist on disk.


## Green closure

Post-apply proof:
- Openbox rc.xml canonical = receipt = live:
  `sha256:977f1b70800dbee23beb393614c173d570d99c36f4943650ef0d5efafae44d3`;
- removed Steam/Android shortcut check: PASS;
- secure-launch canonical = receipt = live:
  `sha256:9977bb9ee466216149163432ebd0716cf03f71873b898f890dbd1e7e093de53c`;
- removed Steam case check: PASS.

The reopened critical local-script/config slice is CLOSED again.

Installed Steam/Waydroid software and residual user data/scripts are intentionally left to a separate cleanup mutation slice.
