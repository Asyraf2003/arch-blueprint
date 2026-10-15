# Target Mode: fokus

`fokus on` keeps the active window and its Openbox frame unchanged, dimming the
rest of the primary monitor with 55% black. `fokus off` destroys the overlays and
stops only a compositor started by this worker. No arguments reports state and
usage. Default OFF, no autostart or saved ON preference. Other monitors are left
alone; an active window on another monitor dims the whole primary monitor. If
there is no active application, overlays are hidden. This follows the primary
display scope of [ASUS Target Mode](https://www.asus.com/support/faq/1045651/),
using Linux mechanisms rather than ASUS services.

Four override-redirect X11 windows partition the primary monitor outside the
active frame. Their XShape input regions are empty, so clicks reach underlying
applications. EWMH active-window/frame properties and RandR monitor geometry
control placement. Input is never grabbed or injected by the feature. Updates
follow root events with a 500ms fallback. Transient menu/popup regions outside
the active frame may be dimmed; shaped/rounded windows use rectangular bounds.
No pixels, audio, camera frames, gamma or brightness are read or rewritten.
`light`, `malam`, existing keyboard bindings and global CLI keep their contracts.

Transparency needs a compositor on this Xorg session. The worker reuses one
already owning `_NET_WM_CM_S0`; otherwise it starts installed `picom` with an
explicit minimal XRender config: no blur, shadow, fading or automatic unredirect.
This is an on-demand child, not a new service/session-wide autostart. External
compositor configuration remains externally owned. [Picom's config option](https://github.com/yshui/picom/blob/v13/man/picom.1.adoc)
selects the explicit config; the worker does not load operator dotfiles.

## Reconstruction

Install canonical native packages, including `picom`; `base-devel` provides the
compiler and X11/Xext/RandR libraries come from the normal graphical stack.

```sh
python desired/host/zenbook/fokus/reconcile.py apply
python desired/host/zenbook/fokus/reconcile.py verify
```

Apply compiles `overlay.c` with the native compiler, writes `~/bin/fokus`,
`~/bin/.fokus/overlay` and its source/binary hash receipt. It never activates
the feature, changes the display, or stops running applications. Source belongs
to Git; native binary/build receipt is generated and rebuilt on a fresh host.
Missing provider/compiler/library is UNAVAILABLE/nonzero. Existing unowned files
or post-deployment drift are refused. The generic CLI materializer alone does
not build hidden assets: use this reconciler before `fokus on`.

Deployment recovery is file-only, with reviewed deployed hashes and before data:

```sh
fokus off
python desired/host/zenbook/fokus/reconcile.py rollback BACKUP
```

An active known worker blocks apply/rollback. Later manual file changes must be
reviewed, not overwritten. Package removal is separate pacman ownership; recovery
does not remove an installed compositor that other features may now use.
After operator acceptance, the host aggregate includes this files-only reconciler.
Runtime ON remains explicit and is never part of reconstruction.

## Runtime and recovery

Private state is `$XDG_RUNTIME_DIR/arch-blueprint/fokus-<display-hash>/`:
flock, owner PID/starttime/exact argv/token/X-server identity, worker status,
explicit compositor config and log. It is not Git intent or a persistent ON
preference. Local X-server identity uses Unix `SO_PEERCRED`, not a guessed PID.
Idempotent ON keeps the same worker; stale/reused/foreign PIDs are never signalled.
Status verifies a recent READY heartbeat. Missing worker/provider/compositor
reports UNAVAILABLE rather than pretending the effect still works.

OFF sends TERM only to the verified worker. X11 destroys its overlays on
connection close, including crashes. The worker reaps only its own compositor;
Linux parent-death signalling terminates that child after abrupt worker death.
An external compositor is never signalled. If compositor ownership changes or
disappears, the worker removes overlays and exits FAILED, preventing opaque black
regions from remaining. `fokus off` clears a dead worker receipt, then ON can be
tried again. No SIGKILL recovery against operator processes; a nonresponsive
worker retains its receipt for diagnosis.

## Proof

`python tests/test-fokus.py`: partition invariants over clipped/offscreen/fullscreen
rectangles, process/session identity, missing/changed helper and failure handling.
`python tests/native-fokus.py`: private Xvfb + Openbox, synthetic wallpaper/apps;
pixel values, input click-through, active-window tracking/move/resize/fullscreen,
idempotence, exact OFF restore, foreign compositor retention, compositor loss,
abrupt worker death, file apply/verify/rollback and drift refusal. The test refuses
the operator's display and never records real screen contents.

Tests need Xvfb and graphical development headers; these are test dependencies,
not new runtime services. Native Arch proof used an extracted Xvfb binary without
installing its package. Operator visual comfort, real dialogs and session behavior
remain separate acceptance proof. No measured OLED power or burn-in claim.
