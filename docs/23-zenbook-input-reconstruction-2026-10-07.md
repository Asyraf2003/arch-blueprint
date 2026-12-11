# Zenbook Input Reconstruction — 2026-10-07

Status: RUNTIME GREEN / CANONICALIZATION IMPLEMENTED / REBOOT PROOF PENDING

## Goal

Preserve the proven touchpad + integrated NumberPad behavior on ASUS Zenbook 14 UM3406GA so the same functional state can be restored after package updates, NumberPad driver replacement, or a fresh Arch reinstall without repeating Windows/Linux discovery.

## FACT

Exact device evidence already captured outside this repository and re-proven on the fresh Arch target:

- laptop: ASUS Zenbook 14 UM3406GA;
- touchpad: `ASUP1415:00 093A:300C Touchpad`;
- Linux path: `i2c-2` / `i2c-ASUP1415:00`;
- integrated NumberPad protocol responds at I2C address `0x15`;
- upstream Linux implementation: `asus-linux-drivers/asus-numberpad-driver`;
- accepted upstream baseline: tag `v7.2.3`, commit `61448f1e04e10081205012cbf31712115c386ddb`;
- accepted layout: `up5401ea`;
- required account groups: `input`, `i2c`, `uinput`, `numberpad`.

The first user-service start failed because the already-running login session had only `asyraf wheel`; after a full logout/login the supplementary groups were active and the service reached `active (running)` under X11. This is a session-membership lifecycle fact, not a hardware failure.

## ACCEPTED UX

Touchpad:

- pointer works normally;
- physical click remains available;
- one-finger tap is left click;
- two-finger tap is right click.
- accepted pointer acceleration is `libinput AccelSpeed = 0.7`; this makes roughly half a touchpad-width sufficient for a full-screen pointer traverse on the current display/feel baseline.

NumberPad:

- OFF -> hold top-right for `0.5s` -> ON;
- ON -> single tap top-right -> OFF;
- while ON, single tap top-left toggles only minimum/max brightness;
- normal touchpad behavior remains the accepted baseline when NumberPad is OFF.

## DECISION

One bounded reconciler owns this host-specific behavior:

```text
desired/host/zenbook/input/reconcile.sh
```

It is deliberately guarded to the exact UM3406GA + ASUP1415/093A:300C path. A different host or touchpad fails closed rather than inheriting assumptions from generic ASUS support.

The reconciler owns only this input boundary:

- materialize `/etc/X11/xorg.conf.d/30-touchpad.conf` (historical; X11 retired 9 December 2026 — touchpad options now live in labwc `rc.xml` `<libinput>` and 3/4-finger gestures are native in labwc-blueprint);
- ensure the NumberPad runtime dependencies that are missing;
- ensure `input/i2c/uinput/numberpad` account groups;
- ensure `uinput` + `i2c-dev` module/udev access;
- restore pinned upstream NumberPad source when missing;
- maintain its Python virtualenv;
- apply the canonical UX patch idempotently;
- enforce `activation_time = 0.5` and min/max-only brightness;
- install a user service that is **not** enabled from `default.target`;
- start/restart that service only when an eligible X11 session and current supplementary groups exist;
- ensure the Openbox startup trigger exists.

A global pacman hook is intentionally not the primary mechanism. This boundary depends on the operator user and X11 lifecycle, while package transactions may run when neither is ready.

## PACKAGE UPDATE PATH

Canonical `update-pc` runs the reconciler after `yay -Syu --devel` and before orphan/cache cleanup:

```bash
bash desired/host/zenbook/input/reconcile.sh apply
bash desired/host/zenbook/input/reconcile.sh verify
```

This means a package update can repair drift in the accepted input behavior rather than merely report that it broke.

## FRESH REINSTALL PATH

After the operator/package/session foundation exists on the same UM3406GA:

```bash
cd ~/projects/arch/arch-blueprint
bash desired/host/zenbook/input/reconcile.sh apply
```

If the command prints:

```text
SESSION_RELOGIN_REQUIRED=1
```

perform one full logout/login before runtime proof so the current session receives the new supplementary groups. Then enter X/Openbox and run:

```bash
bash desired/host/zenbook/input/reconcile.sh verify
```

The future top-level reconstruction executor should call this reconciler instead of reimplementing the NumberPad procedure.

## PROOF ALREADY GREEN

- libinput tap-to-click runtime proof;
- persistent Xorg touchpad rule tested across a new X session;
- direct upstream I2C activation test lit the physical NumberPad on `i2c-2 @ 0x15`;
- NumberPad user service reached `active (running)` after the required relogin;
- numeric NumberPad behavior and the accepted custom ON/OFF/brightness UX were confirmed interactively.

## GAP

One input-slice proof remains before marking this boundary fully CLOSED:

1. reboot/login fresh;
2. `startx` -> Openbox;
3. NumberPad service starts only after X;
4. tap-to-click still works;
5. accepted NumberPad ON/OFF/brightness behavior still works;
6. `reconcile.sh verify` returns `ZENBOOK_INPUT_RECONCILE=PASS`.

Do not reopen Windows hardware discovery unless new contradictory evidence appears.
