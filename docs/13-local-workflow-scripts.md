# Local Workflow Scripts

Status: LOCAL WORKFLOW PAYLOADS GREEN/CLOSED — maintenance capability explicitly deferred.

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
- canonical Openbox shortcut invoking it was removed;
- operator later approved full Steam/Waydroid discard;
- live `~/bin/android`, Waydroid packages/runtime/data, and Steam packages/data were removed and proven absent;
- optional Waydroid support may return later as a separate application/experiment boundary.

### Remaining ~/bin script classification

Live content for the previously observed remaining scripts was reviewed on 2026-09-20.

Operator intent:

**KEEP capability / continue toward reconstruction ownership**
- `bat` — Zenbook battery charge-threshold helper; host-specific candidate;
- `bt` — Bluetooth workflow helper;
- `maria` — local MariaDB/PHP-FPM/nginx stack helper;
- `pc-health` — read-only RAM/zram/storage/NVMe health helper;
- `sai` — Git pull/push convenience helper;
- `wifi` — NetworkManager Wi-Fi helper; current implementation contains Zenbook interface-specific behavior;
- `helpme` — keep the help/manual capability, but the current live payload is stale Hyprland-era content and is **not** promoted as-is. A later Openbox-aligned payload must be derived from current accepted behavior.

**KEEP capability direction, current payloads not promoted**
- `clean-system`;
- `update`;
- `update-pc`.

The operator intends the maintenance/update concern to become one combined command later. This is only a direction/classification decision. Do not design or implement that merged command during this slice.

Reasons current payloads are not promoted as-is:
- `update-pc` automatically removes all `pacman -Qdtq` results, conflicting with the canonical policy that orphan status alone is not removal authorization;
- `clean-system` and `update-pc` currently encode different package-cache retention policies;
- therefore the current implementations are reference material for a later bounded maintenance-command decision, not reconstruction payloads yet.

**EXCLUDE from reconstruction intent as historical/redundant residue**
- `hypr-session-init` — Hyprland-specific session environment/service behavior;
- `livewp` — Hyprland/hyprpaper/mpvpaper workspace-wallpaper workflow;
- `startx.hyprland-backup` — Hyprland launcher backup;
- `startx` — redundant wrapper that only execs `/usr/bin/startx`; canonical `.xinitrc` and `openbox-session-start` already own the session path.

Presence of excluded files on the current machine is historical state only. Classification does not itself authorize live deletion.

## Dependency notes

- `secure-launch` depends on PAM services, `pamtester`, `rofi`, and application providers. This document owns the launcher payload, not those external boundaries.
- `ss` depends on `xfce4-screenshooter`, already represented in the Zenbook package intent.
- `ds` depends on user units `drive-sync.timer` and `drive-sync.service`. Promoting the wrapper does not declare those units GREEN; their service boundary remains separately owned.

### Kept payload dependency closure

Live dependency proof for `bat`, `bt`, `maria`, `pc-health`, `sai`, and `wifi` is CLOSED:
- shell syntax: PASS for all six;
- directly invoked command owners were identified from live package ownership;
- required higher-level providers are already represented in accepted package intent, including `bluez-utils`, `git`, `networkmanager`, `nvme-cli`, `mariadb`, `php-fpm`, and `nginx`;
- ordinary base/runtime utilities remain dependency-owned and are not promoted merely because scripts invoke them;
- Zenbook host assumptions are proven live for `BAT0/charge_control_end_threshold` and interface `wlp98s0`;
- operator preference is to use `rg`/`fd` instead of `grep`/`find` where those tools fit the task. No kept payload uses `find`; `findmnt` is retained because it is a mount-query utility, not file discovery;
- canonical `bt` and `sai` use `rg` instead of the reviewed live `grep` calls.

Canonical host-scoped payloads now exist at:
- `desired/host/zenbook/bin/bat`;
- `desired/host/zenbook/bin/bt`;
- `desired/host/zenbook/bin/maria`;
- `desired/host/zenbook/bin/pc-health`;
- `desired/host/zenbook/bin/sai`;
- `desired/host/zenbook/bin/wifi`.

These six payloads are now materialized to live `~/bin` and GREEN/CLOSED.

Deployment closure proof:
- pilot: `pilot/local-workflow-scripts.sh`;
- canonical batch = live batch = receipt:
  `sha256:16e69048aaa5196e3e27a6972e99aac202afced61d03735927d9e3d9699b06f0`;
- apply: PASS;
- post-apply proof: PASS;
- receipt: UPDATED;
- canonical/live/receipt relations: MATCH/MATCH/MATCH;
- live executable mode and shell syntax were proven by the pilot after materialization.

## Next step

The exact kept-payload deployment boundary is GREEN/CLOSED.

The `helpme` capability is now GREEN/CLOSED:
- canonical: `desired/host/zenbook/bin/helpme`;
- pilot: `pilot/helpme.sh`;
- apply: PASS;
- post-apply proof: PASS;
- receipt: UPDATED;
- live payload is now Openbox-aligned and no longer carries Hyprland/Steam/Waydroid workflow instructions.

The only intentionally unfinished local-workflow concern is maintenance/update:
- keep the capability direction;
- later combine `clean-system` with `update`/`update-pc`;
- current implementations remain non-canonical reference material;
- this concern is explicitly deferred and does not block progression to the next workstation-readiness boundary.

Historical Hyprland/redundant residues remain excluded unless a later mutation explicitly removes them.


## Green closure

Post-apply proof:
- Openbox rc.xml canonical = receipt = live:
  `sha256:977f1b70800dbee23beb393614c173d570d99c36f4943650ef0d5efafae44d3`;
- removed Steam/Android shortcut check: PASS;
- secure-launch canonical = receipt = live:
  `sha256:9977bb9ee466216149163432ebd0716cf03f71873b898f890dbd1e7e093de53c`;
- removed Steam case check: PASS.

The reopened critical local-script/config slice is CLOSED again.

The later Steam/Waydroid cleanup slice is also GREEN/CLOSED; its package/runtime/data state and `~/bin/android` are proven absent.
