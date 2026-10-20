# PC AI and manual critical devices

`pc` queries the actual native mic/speaker route/mute, keyboard AUTO/MANUAL and
lamp ON/OFF, Camera AI and individual effects. Eight provider queries run
concurrently with three-second deadlines. Missing/stale/malformed providers are
UNAVAILABLE; status never activates a feature or captures media.

`pc ai` initializes the daily automatic critical devices: keyboard AUTO and
on-demand Camera AI, blur ON, framing/eye OFF. AI mic/speaker and captions start
OFF and remain individually selectable. OEM speaker tuning starts ON.

`pc ai off` replaces the old public `pc default` command. It stops critical AI
workers/captions and keyboard automation, restores native mic/speaker defaults
and physical RGB access, and leaves F4 manual. OEM tuning stays ON: its worker,
PipeWire client and nodes are excluded from AI cleanup and verification.
Individual ON commands remain available after successful OFF. The exact onboard
RGB/IR identity, pinned rules, pidfd worker ownership, busy-camera refusal and
native audio volume/mute preservation remain unchanged.

This increment covers critical devices, OEM audio and the requested startup
50/50 defaults. The wider work mode (wallpaper, Night Light, Drive Sync, Smart
Wi-Fi, TaskFirst, backup timer and 1/10-minute idle) is not implemented yet.
Touchégg, Tailscale, Docker/Vaultwarden and normal input remain independent.

## Policy and recovery

`${XDG_CONFIG_HOME:-~/.config}/arch-blueprint/pc-mode` stores `ai` or `off`,0600.
Missing marker means AI. This increment retains the existing selected-mode
persistence across startx/reboot; a distinct session-only OFF policy remains an
operator decision. No ON/OFF snapshot is consumed or generated.

The old `default` marker remains an internal interrupted-recovery/legacy marker.
It maps to OFF in status and blocks individual AI ON until `pc ai off` or `pc ai`
completes recovery. A successful OFF writes `off`, allowing individual commands.
A normal OFF policy is not a claim that every individually selected effect must
remain OFF: `pc` reports those actual manual states without a false incomplete
bypass. An interrupted recovery still reports verification errors honestly.

OFF paths run independently. Even if a feature CLI breaks, native process/audio/
permission recovery is attempted. OEM startup failure is reported separately;
never claim the requested baseline completed when tuning failed. Failed AI
initialization attempts native OFF recovery. Busy Camera AI nodes retain their
receipt and report observable application holders; never kill an application or
force-detach its camera. Close that source before retrying. IR/Howdy stays
root-only; no authentication reset or image/audio recording is implied.

## Startup brightness and volume

The existing `pc _session` hook applies `light 50` and `vol 50` once per boot,
independently of critical initialization success. Native readback checks backlight
half-range and output volume0.50; mute is preserved. Both preferences are
attempted, and `${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/pc/startup-boot`
is recorded only after both succeed. The boot-ID receipt is generated state,
not a recovery input. Status and manual mode switches never reset these values;
later choices within the same boot survive another startx. No extra daemon/unit.
The setting takes effect when the Openbox session starts, not in early firmware.

## Materialization and proof

Materialize matching `pc`, `ai`, `audio`, `kbd`, `zenbook-camera`,
`zenbook-captions`, `pc-health` and helpme through the bounded CLI workflow.
Use audio/reconcile.py for the matching CLI/assets receipt. Retain the existing
Openbox hook and pinned ~/bin/.pc camera rule assets; no whole-host replay.
Camera reconstruction recognizes both `off` and legacy `default` markers and
preserves the native rule instead of reactivating AI. Reconcile helpers install
files/permissions only, never bypass the operator-selected mode for a trial.

Tests cover syntax/dispatch, independent native recovery, exact owned cleanup,
busy/foreign camera identity, OEM retention, manual effects in OFF, startup
failure/readback and once-per-boot behavior with private fixtures. Existing
accepted tuning/routing and camera/input quality proof is reused. Native status
or simulated startup is not acceptance of the next actual boot or call quality.

For rollback, preserve the chosen mode, stop only a proven active OEM worker if
its file needs replacement, verify deployed hashes/receipts and restore only
matching files from the private deployment backup. Never restore runtime PIDs or
old video-node numbers. Changing files does not require restarting unrelated
providers. Exact current proof and pending boundaries belong in CURRENT_STATE.
