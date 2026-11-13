# Android USB screen and control

Operator-approved CLI: `hp on/off`; no arguments shows current state and usage.
Default OFF, no startup hook, saved ON preference or systemd service. This is
the Android USB screen/control subset of GlideX, not ASUS protocol parity,
wireless display, iOS support, or a second monitor for the laptop.

## Native ownership and limits

Arch packages `scrcpy` and `android-tools` own rendering, encoding/transport,
input injection, phone-side server cleanup and updates. Existing Python,
util-linux/setpriv and xdotool suffice for the small controller. Initial native
proof: scrcpy5.0.1-1 and android-tools37.0.0.p1-1. No permanent Android companion
app, pip stack or custom streaming provider is added. Native scrcpy temporarily
pushes its packaged server to the authorized phone and normally removes it on
exit. The operator must enable USB debugging and approve this computer on the
phone; this cannot be silently bypassed. Some manufacturers require an additional
input/security permission. Protected Android content may remain black.

ON starts a foreground native ADB server owned by this invocation on an unused
loopback port. Native socket-inode/PID ownership is verified before selection;
another listener is never adopted. The normal shared ADB server/port5037 is not
used, killed or reconfigured. The server has mDNS auto-connect and emulator
scanning disabled. Clients use explicit `tcp:127.0.0.1:PORT`: the tested native
ADB refuses to launch a replacement daemon at this address after server death.
This behavior is upstream-version-sensitive and included in opt-in native proof.
Only native `-d`/`--select-usb` selects the unique USB phone; no TCP/IP debugging,
pairing, root/remount/reboot, wireless discovery or recording command is issued.

The initial viewing budget is longest edge1600px, at most30fps, zero added video
buffer. Aspect ratio remains native. `--no-audio` preserves phone audio; this is
not audio forwarding. Clipboard auto-sync is disabled; explicit native clipboard
shortcuts remain available. For PC-centric use, scrcpy starts with
`--turn-screen-off` so the physical Android panel stays dark while the
mirroring window remains interactive. No persistent Android screen setting
is changed; `--stay-awake` remains disabled. Device/OEM behavior still needs
real-device verification. A visible X11 window with the exact title and
launched scrcpy PID is
required before ON is acknowledged. Native scrcpy creates its video window
hidden and shows it after the first video frame; see upstream v5.0.1 `screen.c`
below. X search explicitly combines all criteria. The additional legacy
`Texture:` log condition rejected real working video when that log was not
observed through the output pipe. No arbitrary window or log alone is adopted.
This proves native render startup, not control
permission, actual30fps, latency, image quality, or phone compatibility.

Unauthorized/offline/ambiguous/no-permission/missing device/provider/unsupported
video failures are UNAVAILABLE with nonzero exit. An absent phone while OFF is
not a failure: status only describes the inactive workflow and never probes USB.
Native optional `android-udev` rules may be needed if a connected phone reports
no USB permissions; review the actual interface/rule rather than running as root
or granting arbitrary device access. No such permission failure has been probed
on the operator's phone yet. During the19October Redmi12 trial, native USB
ff:42:01 permissions were already user-readable/writable; no udev change was
needed. Android's computer-trust prompt was explicitly accepted by the operator.

## Lifecycle and recovery

The public ON invocation returns after readiness, leaving one X-session worker
plus the native ADB/scrcpy processes. Repeated ON reuses the verified worker;
status/no arguments never launches ADB or reads phone contents. OFF, normal
window close and X-session exit stop scrcpy and the private ADB server. Native
setpriv parent-death SIGKILL prevents an unexpectedly killed worker from leaving
its already-started direct providers capturing. Normal shutdown first allows
native cleanup; only exact owned processes are force-stopped after a bounded
grace period. No separately discovered/shared ADB process is signalled.

Private runtime `$XDG_RUNTIME_DIR/arch-blueprint/hp` (0700/0600) contains only
generated PID/starttime/argv, random owner token, script hash, X identity and
phase/reason. Provider output is continuously drained/discarded, never written
to a phone/session log or used as a rendering-readiness signal. There is no
image/recording/clipboard history.
After a crash, status reports UNAVAILABLE until explicit `hp off` checks that
recorded children are gone and clears the failed receipt. A mismatched live
owner or surviving stale child is refused for review, not killed by name.
Runtime receipts are not desired state or recovery inputs; never copy them to a
new boot/machine. Native `~/.android/adbkey*` is private generated ADB trust, not
Git; a fresh computer can generate a new key and be reauthorized on the phone.
OFF does not revoke phone debugging authorization; that remains Android policy.

Reconstruction/apply:

1. Install the two declared native packages through the normal manifest workflow.
2. Materialize `bin/hp` and matching `bin/pc-health` via the existing bounded CLI
   workflow,0755. Do not replay the entire host or touch other CLI files.
3. Verify source/live hashes, modes and the full CLI receipt. `hp` and
   `pc-health --features` must report OFF without creating a worker/USB session.
4. Complete the real-device acceptance below; only then append the accepted
   `hp on/off : ...` entry to the bottom of helpme and consider the relevant
   matrix subset GREEN.

Disable with `hp off`. For file rollback, first verify OFF/no owned children,
compare the installed files with the deployed candidate, then restore the backed
up pc-health and remove the new hp file only if it still matches that candidate.
Refresh the full CLI receipt. Refuse drift, retain received documents and native
ADB trust, and remove packages only if explicitly no longer needed. No native
camera/microphone/audio/network preference needs restoring.

## Proof and deferred operator test

`tests/test-android-mirror.py` has13tests using private Xvfb windows with fake USB/render
providers: no real device enumeration/capture. It verifies truthful readiness,
idempotency, query-only status, unauthorized/ambiguous/permission/offline/absent
failure, foreign-owner refusal, window/provider/worker/X-session cleanup. This
does not establish phone compatibility or control quality. The fake video
window stays hidden until a frame is available, matching native upstream.
Regression cases cover first-frame visibility without a texture log, hidden/
no-frame and log-only cases, wrong-title/wrong-PID refusal, and owned cleanup.

Actual19October trial (Issue113): the operator saw the phone screen appear then
close after12s. Instrumented metadata confirmed the exact visible provider window
but no legacy texture log. The new no-log regression fails the original
controller and passes with the correction. Only ~/bin/hp plus its CLI receipt
were updated with a guarded backup; no package/phone-setting/audio/camera-mode
change. Corrected native hp on returns HP=ON and remains active. An operator
control success report was followed by a request to repeat; native OFF/ON passed,
and the operator accepted repeated view/click/scroll/type and window-close.
Follow-up metadata confirms HP=OFF, no visible HP window and both recorded native
children plus worker gone. An initial eight-second observation did not yet see
the close complete; do not present it as a measured shutdown latency bound.
The HP USB subset is accepted and helpme appended; other phones, unplug/reconnect,
new computer trust and long-run/latency remain separate gaps.
Instrumented proof stores window/PID/renderer metadata only,
never phone pixels/content; it is not a replay input.

Opt-in `tests/proof-android-mirror-native.py` requires explicit root mount/net/PID
namespaces. It hides `/dev/bus/usb` and `/sys/bus/usb` before dropping privileges,
then proves the actual installed ADB private-loopback ownership, absent-USB
selection, scrcpy failure, cleanup and refusal to auto-spawn a replacement. No
physical phone access. The native proof is not a deployment/CI/root hook.

The operator resumed feature testing on19October. Phone/data-cable readiness is
the first gate; do not access a phone or start ADB before the chosen test setup.
Proceed one step at a time:

- Connect one Android with a data USB cable; unlock it and enable USB debugging.
  `hp on`; approve the computer on the phone. If initial ON says unauthorized,
  approve and retry after `hp off`. Check the screen and click/type/scroll.
- Check phone audio remains normal, then `hp off`: window closes. ON again and
  close the window with ×: `hp` must show OFF. Unplugging during use should stop
  the workflow and report the missing/disconnected device honestly.
- If permissions/control fail, report the exact UNAVAILABLE or phone warning;
  assess that boundary before changing udev or phone settings.

## Primary behavior references

- [scrcpy connection/select-usb](https://github.com/Genymobile/scrcpy/blob/v5.0.1/doc/connection.md)
- [scrcpy video window and first-frame visibility](https://github.com/Genymobile/scrcpy/blob/v5.0.1/app/src/screen.c)
- [scrcpy audio](https://github.com/Genymobile/scrcpy/blob/v5.0.1/doc/audio.md)
- [Arch scrcpy provider](https://archlinux.org/packages/extra/x86_64/scrcpy/)
- [ADB native client manual](https://android.googlesource.com/platform/packages/modules/adb/+/refs/heads/main/docs/user/adb.1.md)
- [ADB client daemon startup](https://android.googlesource.com/platform/packages/modules/adb/+/refs/heads/main/client/adb_client.cpp)
- [ADB loopback/socket classification](https://android.googlesource.com/platform/packages/modules/adb/+/refs/heads/main/socket_spec.cpp)

## Stable-device wireless discovery (POCO F6 / KDE Connect)

On 13 Nov 2026, the PC changed networks from `192.168.11.x` to
`172.30.20.x`. The already-paired KDE Connect device ID
`d3ff6f8a73ad439f9aabea4b14a8efab` reported the POCO at
`172.30.20.21`. Native ADB connection to `172.30.20.21:5555` succeeded,
`hp-wireless adopt 172.30.20.21:5555` verified trust, and
`hp-wireless on` returned `HP_WIRELESS=ON` with no USB.

After adopting the active endpoint, bind the persistent identity **once**:

```sh
hp-wireless bind-kde d3ff6f8a73ad439f9aabea4b14a8efab
```

Binding checks that the paired/reachable KDE Connect LAN IP **matches** the
verified ADB endpoint, then saves the KDE device ID privately with mode 0600.
For each subsequent Copilot+H ON, the controller resolves that specific device
ID with native `kdeconnect-cli -a`, attempts authenticated ADB on its **current**
IP with the saved port, and updates the cached endpoint only after successful
authorization. A stale endpoint is never attempted if the bound identity is
missing; it fails closed rather than connecting to a different phone. OFF
does not require KDE or ADB; it stops the owned mirroring session.

KDE Connect provides **discovery only**. It cannot enable the Android
`adbd` TCP listener; after phone reboot, developer option changes, or
certain network resets, the port 5555 listener might need native scrcpy
USB bootstrap again. This is an Android platform limitation, not a reason to
hardcode IPs or use Bluetooth MAC as a scrcpy transport. USB `hp` stays
independent. End-to-end physical-keyboard acceptance still requires Copilot+H
ON/OFF and mouse, keyboard and physical-screen-off checks on the actual phone.

## Proven native POCO F6 bootstrap (13 Nov 2026)

On POCO F6 (Android 16), native `scrcpy --tcpip --turn-screen-off`
successfully switched an authorized USB connection to Wi-Fi
`192.168.11.79:5555`, displayed 1220x2712 video in the Zenbook OpenGL
window, and turned off the physical phone display. This proof is for the
native scrcpy path, not yet an end-to-end acceptance of Copilot+H.

To preserve the same verified wireless endpoint, while native scrcpy is still
running: `hp-wireless adopt 192.168.11.79:5555`. The command checks
`adb -s 192.168.11.79:5555 get-state` equals `device` before storing the
address privately. It does not pair or reconnect through mDNS. Close the
original native scrcpy window before testing Copilot+H ON/OFF, to avoid two
independent mirrors.

After changing Wi-Fi networks or an Android reboot, the IP/ADB TCP listener
may change; reconnect with native scrcpy and adopt the new authorized address.
Existing ADB authorization and a running ADB TCP listener are separate
requirements. No claim of permanent Android-side TCP/IP enablement is made.

## Wireless Copilot+H (Android 11+)

The USB-only `hp on/off` remains a separate, working provider. Copilot+H
uses `~/bin/hp-wireless toggle`, with native Android Platform Tools (`adb`)
for authentication/connection and native scrcpy for rendering, input and
`--turn-screen-off`. KDE Connect pairing is independent and cannot replace
ADB wireless authorization.

One-time interactive onboarding, only when ADB cannot discover a paired phone:

1. On Android, open Developer options → Wireless debugging (ON) and read
   the main page's **IP address & Port** (the connection port).
2. Run `hp-wireless setup` in the Zenbook's desktop terminal. It first
   attempts native `adb connect IP:port`.
3. Only if native ADB is not already authorized, select **Pair device with
   pairing code** on the phone. Enter its distinct pairing IP:port and
   six-digit code when prompted. The one-time code is passed to `adb pair`
   on stdin, not saved or included in process arguments. `adb connect`
   and `adb -s ... get-state` verify trust before saving configuration.
4. Once `HP_WIRELESS_CONFIG=READY` is shown, Copilot+H toggles native scrcpy
   mirroring ON/OFF. No USB cable, KDE Connect panel or repeated permission
   prompt is part of the normal path.

Only the verified connection IP:port is stored with mode 0600 in
`~/.config/arch-blueprint/hp-wireless.json` (or XDG_CONFIG_HOME).
ADB owns its persistent pairing keys; no keys or pairing codes enter Git.
If the port or network changes, the native ADB/mDNS discovery may refresh
the transport. When multicast is blocked and the phone's endpoint changes,
rerun `hp-wireless setup` with the new connection port; stored pairing trust
can still be reused. Android can disable wireless debugging after a reboot
or network-trust change. Neither the script nor KDE Connect bypasses this
Android policy. The phone must be reachable on the network; guest Wi-Fi
client isolation can block direct TCP even when both devices share one SSID.

The controller reports SETUP_REQUIRED (no saved endpoint and mDNS absent),
SAVED_ENDPOINT_UNREACHABLE (saved endpoint inaccessible), or
ADB_NOT_AUTHORIZED (mDNS found but ADB did not authenticate). Status does
not contact the phone. Deployment must use source-diff comparison/backup,
not `hp` USB status, and acceptance is actual phone screen/control plus
physical screen-off and Copilot+H OFF.
