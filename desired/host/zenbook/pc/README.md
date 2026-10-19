# Critical-device bypass

`pc` shows selected mode, current critical-device states and usage. It reads
native mic/speaker defaults and mute, keyboard AUTO/MANUAL plus actual lamp
ON/OFF, on-demand camera state, and each manual effect ON/OFF. Missing, stale,
timed-out or malformed providers report UNAVAILABLE, not an invented OFF. The
eight existing feature queries run concurrently with individual three-second
deadlines; no feature activation or media capture is requested. Other system
features remain in `pc-health --features`.

`pc default` bypasses the experiment layer
for microphone, speaker, RGB camera and keyboard lighting. `pc ai` starts the
critical-device experiment layer like a fresh startx. Experiment behavior remains
the initial mode when there is no marker; this is the operator's explicit policy,
not a request to enable every AI effect. `pc default` persists until `pc ai`,
including across startx/reboot. No package removal, OS reset or new service.

DEFAULT:
- Calls existing OFF/recovery paths, then independently stops only exact owned
  experiment workers and restores physical audio routing with native tools.
  Fallback does not import an AI module/model. PID/start/script/argument checks
  plus pidfd guard signals; a hung exact owned worker may be killed after TERM.
- Mic/speaker default and already attached custom-filter streams return to a
  native ALSA/BlueZ source/sink. Native gain/mute are preserved. Recovery can
  conservatively retain mute if a crashed filter lost its privacy intent; use
  existing `mic unmute` deliberately. No playback/recording test is implicit.
- Stops the camera broker and removes only its proven dead owned loopback node.
  A pinned udev variant gives onboard RGB the normal active-session uaccess/video
  ownership. IR remains root-only for Howdy/PAM. No IR image capture or auth reset.
- Keyboard automation stops; F4 keeps native manual brightness. This does not
  disable the keyboard, touchpad, NumberPad or existing vol/mic/F4 controls.
- Activation of existing AI/DSP/keyboard-auto controls is refused until `pc ai`.
  Query/OFF/recovery remain available. `pc-health` shows selected mode and DEFAULT
  verification; failed recovery returns UNAVAILABLE, never a false PASS.
  Verification also requires no remaining Camera AI loopback, including one with
  an absent/old receipt. Read-only `pc` prints BYPASS=INCOMPLETE and the remaining
  status rows on failure. It never retries recovery or switches mode implicitly.

AI and the AI-mode startx hook use the same initialization, including when AI
is already selected:
- Stop prior critical-device effects and verify the native bypass first.
- Start keyboard AUTO and a fresh on-demand Camera AI broker: blur ON, framing
  and eye correction OFF. The broker opens RGB capture only when an app uses it.
- Leave AI mic/speaker, OEM speaker tuning and live captions OFF. These manual
  effects, framing and eye correction need their usual individual ON commands.
- Preserve native volume/mute. Do not reset wallpaper, Night Light, networking,
  authentication or other unrelated settings; their existing owners remain.

In DEFAULT the startx hook enforces bypass. Existing browser/call apps
may need their camera reopened and physical `USB2.0 FHD UVC WebCam` selected in
DEFAULT, `Camera AI` in AI mode. An already open file descriptor cannot be
transparently redirected to another camera by V4L2. Use mode switches between
calls; manual invocation is an explicit routing/worker change.

If OBS/a browser still holds Camera AI, native loopback deletion can return
EBUSY after other independent native recovery branches have succeeded. The
controller keeps the ownership receipt, names observable device holders using
only `/proc` metadata and asks you to disable that camera source/close its app
before retrying `pc default`. It does not kill the app or force-detach its open
descriptor. `pc ai` also waits for that native recovery boundary. Releasing the
old source permits a later retry; a newly running broker is not a stale node to
delete. Unknown/changing device identity remains an error, never force-cleaned.

State: `${XDG_CONFIG_HOME:-~/.config}/arch-blueprint/pc-mode` stores `ai` or
`default`,0600. No saved ON/OFF snapshot is consumed or created. An obsolete
`${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/pc/resume.json` from the first
candidate is ignored and left untouched; it is not a reconstruction input.
Unknown/broken hardware/controllers may prevent startup; review the reported
error. Failed AI startup attempts the independent native bypass again; DEFAULT
intent remains saved and an incomplete recovery is reported as UNAVAILABLE.
DEFAULT branches are still attempted independently. No background manager
or claim of transactional restoration of every unrelated OS setting.

## Reconstruct, apply and verify

1. Materialize `bin/pc` and the matching modified ai/audio/kbd/zenbook-camera/
   zenbook-captions/pc-health and Openbox autostart via the existing bounded CLI
   and user-config workflow,0755. Keep matching source/live/full receipts.
2. Install the two canonical rule assets as ordinary user-owned files:
   `install -d -m0700 ~/bin/.pc`
   `install -m0600 camera-ai.rules camera-default.rules ~/bin/.pc/`
   `pc` verifies their compiled-in SHA values before changing native rules.
3. Keep the original camera/model/IR/Howdy setup from its existing lifecycle.
   On a new install initial policy for this operator is AI mode; no prior effect
   state is required. For a chosen persistent bypass run `pc default`.
4. Check `pc` (DEFAULT verifies actual device/routes/absence of owned DSP),
   `pc-health --features`, native mic/vol and camera/keyboard behavior. Do not
   capture operator media merely for deployment proof.

The controller changes only the existing `/etc/udev/rules.d/71-zenbook-camera-ai.rules`
through native sudo install/mv/udevadm. It refuses a rule that matches neither
pinned variant, touches identified onboard RGB nodes only and retains IR policy.
Failed DEFAULT does not automatically re-enable AI. Retry DEFAULT after resolving
the reported device/ownership condition. `pc ai` explicitly restarts the automatic
experiment owners with manual effects OFF, and reports failure if startup or
its fallback cannot complete. Repeating `pc ai` resets this same critical scope.

For deployment rollback: enter DEFAULT first; compare current CLI, assets,
autostart and receipts against the deployment hashes, restore only matching
files from the private deployment backup and refresh the matching receipts.
Restore the prior camera rule/ACL using the native camera lifecycle if required;
do not restore old device numbers across a boot. Keep DEFAULT intent until a
reviewed replacement owns it. Do not remove the fallback while AI is active.

## Evidence

Twenty-three private tests cover missing-marker policy, query-only behavior, broken
feature scripts, partial failure/remaining branches, repeated default, damaged
mode recovery, ignored old snapshots, identical AI/startx initialization,
repeated AI/manual-effect reset, startup failure/fallback and failed fallback,
symlink refusal, exact native worker stop with a foreign process left alive,
orphan-caption refusal, busy-device receipt retention/application guidance,
leftover-camera verification with/without a receipt, exact node cleanup and
foreign identity refusal, actual AUTO/MANUAL/ON/OFF status, provider failure
reporting without hiding later rows, and all activation
gates. Activation-gate tests deny subprocess execution and use private HOME/
config/runtime: a fixture path error must fail before touching live providers.
An initial fixture mistake is recorded in CURRENT_STATE; its accidental workers
were explicitly stopped and the prior native state restored. Native device proof
covers real DEFAULT, feature-CLI-unavailable fallback, direct RGB permission/IR
protection and AI activation refusal without recording. The earlier native
roundtrip restored prior selections and does NOT prove the corrected fresh-start
semantics. This correction is tested in private fixtures and only the CLI file
is materialized: the operator is remote, so no host mode switch/provider restart
is performed. Operator subsequently hit the real OBS-held EBUSY boundary and
released the source. Read-only metadata then showed mode AI with a new broker;
the corrected status query confirmed native unmuted audio, keyboard AUTO,
camera ON/IDLE and manual effects OFF. The agent did not switch modes or restart
providers. Native query output is proof of observed state, not acceptance of call
quality, a new startx or reboot. Those app/device tests remain pending.
