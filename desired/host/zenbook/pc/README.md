# Critical-device bypass

`pc` shows selected mode and usage. `pc default` bypasses the experiment layer
for microphone, speaker, RGB camera and keyboard lighting. `pc ai` restores the
experiment choices observed before bypass. Existing experiment behavior remains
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

AI restores only previously observed ON effects; it does not turn on every effect.
The startx hook retains existing AI-mode behavior (kbd auto and on-demand Camera
AI broker). In DEFAULT the same hook enforces bypass. Existing browser/call apps
may need their camera reopened and physical `USB2.0 FHD UVC WebCam` selected in
DEFAULT, `Camera AI` in AI mode. An already open file descriptor cannot be
transparently redirected to another camera by V4L2. Use mode switches between
calls; manual invocation is an explicit routing/worker change.

State: `${XDG_CONFIG_HOME:-~/.config}/arch-blueprint/pc-mode` stores `ai` or
`default`,0600. `${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/pc/resume.json`
remembers experiment ON/OFF choices, not audio/image data. Repeating DEFAULT
keeps the original resume choices. Unknown/broken hardware/controllers may
prevent restoration; review the reported error. DEFAULT intent remains saved
on failure and independent branches are still attempted. No background manager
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
   On a new install default policy for this operator is AI mode; no secret resume
   file is required. For a chosen persistent bypass run `pc default`.
4. Check `pc` (DEFAULT verifies actual device/routes/absence of owned DSP),
   `pc-health --features`, native mic/vol and camera/keyboard behavior. Do not
   capture operator media merely for deployment proof.

The controller changes only the existing `/etc/udev/rules.d/71-zenbook-camera-ai.rules`
through native sudo install/mv/udevadm. It refuses a rule that matches neither
pinned variant, touches identified onboard RGB nodes only and retains IR policy.
Failed DEFAULT does not automatically re-enable AI. Retry DEFAULT after resolving
the reported device/ownership condition. `pc ai` is explicit recovery to the
prior experimental choices, with honest failure if an effect cannot restart.

For deployment rollback: enter DEFAULT first; compare current CLI, assets,
autostart and receipts against the deployment hashes, restore only matching
files from the private deployment backup and refresh the matching receipts.
Restore the prior camera rule/ACL using the native camera lifecycle if required;
do not restore old device numbers across a boot. Keep DEFAULT intent until a
reviewed replacement owns it. Do not remove the fallback while AI is active.

## Evidence

Twelve private tests cover missing-marker policy, query-only behavior, broken
feature scripts, partial failure/remaining branches, repeated default, damaged
mode recovery, saved experimental selections, startx policy, symlink refusal,
exact native worker stop with a foreign process left alive, orphan-caption refusal, and all activation
gates. Activation-gate tests deny subprocess execution and use private HOME/
config/runtime: a fixture path error must fail before touching live providers.
An initial fixture mistake is recorded in CURRENT_STATE; its accidental workers
were explicitly stopped and the prior native state restored. Native device proof
covers real DEFAULT, feature-CLI-unavailable fallback, direct RGB permission/IR
protection, AI activation refusal and return to prior AI selections without
recording. Actual next-startx/reboot and app/device quality remain operator tests.
