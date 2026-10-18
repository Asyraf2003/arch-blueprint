# Native Wireless Display

`cast on/off` opens/stops an owned GNOME Network Displays picker on the current
local X11 session. No arguments reads our receipt and prints help. Default OFF;
no service, startx hook, saved ON preference or background scan. ON initiates
native receiver discovery and may request screencast permission. Select the
receiver in the native window. `PILIH_PENERIMA` is readiness, not connection;
`MENGHUBUNGKAN` is negotiation; `STREAMING` reflects the provider's RTSP PLAY
state, not proof that a TV actually displays correct video/audio.

This is Miracast userspace parity with Windows Wireless Display, not the Windows
Cast protocol implementation or full GlideX. Upstream also offers MICE and
Chromecast; those transports and actual TV interoperability are untested here.
The laptop exposes managed NetworkManager wifi-p2p with wpa_supplicant already;
no replacement backend, autoconnect policy or physical Wi-Fi setting is added.

## Provider and reconstruction

Native GNOME Network Displays owns discovery, encoding, streaming and connection
lifetime. Native activation is `bind-activation=dbus-client`, `persist=volatile`.
The wrapper does not implement P2P, an encoder/server, audio rerouting or a
firewall framework. Existing X11/pactl/pw-dump/busctl/setpriv primitives suffice.
GStreamer ximagesrc/x264enc/faac readiness is checked. Encoder acceleration,
codec quality, power cost, throughput and latency require receiver/workload proof.

Stock AUR0.99.0-1 was built/reviewed first. A private native normal-window-close
probe reproducibly unloaded its audio sink then aborted (SIGABRT/double-free).
GDB identified the unscoped g_autofree variable in the PulseAudio state switch.
The exact existing upstream fix9512cac8197e66ea6ee8eccbdf67b54ef4b03a76 adds
case scope; the patched native normal close exits0. This is an official bounded
backport, not a new streaming engine or speculative workaround.

Build/install with the standard Arch toolchain as the operator:

```sh
cd desired/host/zenbook/cast/package
makepkg -si
```

Review pacman's explicit conflict replacement if stock gnome-network-displays is
present. `gnome-network-displays-blueprint`0.99.0-2 is a LOCAL RECIPE entry in
foreign.txt, not an AUR target. The pinned upstream archive and unchanged official
patch have explicit SHA256 values in PKGBUILD. Pacman owns installed files/deps;
no install script, systemd unit or D-Bus activation service is installed by this
package. First deployment added38 runtime dependency packages49.3MiB plus
build-only glib2-devel; provider0.78MiB. Dependencies are not auto-enabled.

Materialize canonical bin/cast and matching bin/pc-health0755 with the existing
bounded CLI workflow; verify source/live/full CLI receipt. Noargs must show OFF
without a runtime directory, provider launch, capture or network scan. Querying
pc-health is similarly passive. Leave OFF; real receiver tests are deferred.
Do not run the whole host apply merely to deploy this slice.

Updates: review upstream/AUR changes, preserve the shutdown fix until released,
rebase/drop this backport when included, build/test normally, and update the
preflight verified-version gate together. Run native close/crash recovery tests
before replacing an active provider. Do not downgrade to known-crashing stock
just to satisfy a package name. Custom name avoids silently losing this patch
through a normal AUR stock update. Normal pacman system updates remain native.

## Ownership, failure, audio and recovery

Private0700 XDG runtime,0600 receipt, serialized ON/OFF and worker lock. Receipt
binds exact worker/child UID, PID/start/argv, script hash and current local X
server PID/start. Repeated ON does not launch additional windows/providers.
Foreign existing application/sink/module is refused, never adopted. Off/query
with no state starts no provider and creates no state.

The native picker creates the fixed PulseAudio null sink
`gnome_network_displays_gnome-ne`. Its application client PID must match our
native child; receipt records the actual PipeWire server cookie, node ID/serial,
module ID and exact upstream module arguments. Native audio defaults/gain/mute
remain unchanged. Sending audio to the receiver still requires native output
selection; ON does not silently reroute speaker/AI/headset streams. Physical
receiver/audio-sync tests are NOT PASSED. Do not claim automatic audio routing.

OFF/window close/X-session end stop only the owned provider. The worker first
requests normal WM close, then bounded TERM/KILL if necessary. Parent-death KILL
bounds the native child if the worker dies; the next `cast off` recovers an
exactly receipted leftover audio module. Never unload a sink just by name:
changed server/node serial/module args or another native client means
UNAVAILABLE/RECOVERY_FAILED and manual owner review. A forced kill during the
small startup interval before audio receipt may likewise require review; do not
claim crash-proof cleanup without identity evidence. A failed native provider
is UNAVAILABLE, not successful streaming. No raw native logs/receiver names or
addresses are persisted; readiness parsing keeps a bounded64KiB RAM tail.

Firewalld has a native path that can add/reload a WFD zone. Preflight refuses
both running and activatable firewalld rather than silently invoking that path;
a future firewall integration needs a separate reviewed policy. No firewall
service is started/enabled, zone added or firewall disabled by this wrapper.
Existing other firewall/driver constraints can still prevent a connection;
absence of firewalld is not universal proof of connectivity.

Recovery: `cast off` on the original session first, then compare deployed hashes,
restore only matching cast/pc-health files from the deployment backup and refresh
the full CLI receipt. Refuse later drift. Do not overwrite other accepted CLI,
network/audio state or helpme. Generated runtime receipt is not a recovery input.
Remove/revert the pacman provider only when unused; dependencies stay native.
No user documents, credentials or captured media need reconstruction.

## Proof and deferred operator tests

Nine contract tests cover no-activation queries, foreign-process refusal, native
error reporting, private state, exact guarded module cleanup, drift/reused ID/
server/client refusal and the firewalld no-reload guard.
`tests/native-wireless-display.py` requires fresh root mount/net/PID namespaces,
then drops to the operator and uses private Xvfb, D-Bus and PipeWire with physical
monitors disabled. Only its explicit private fixture enables upstream dummy mode;
public ON strips that and GStreamer/debug overrides. Six native checks PASS:
query/OFF, real picker/idempotent ON, native WM close, provider SIGKILL, worker
SIGKILL +explicit recovery, explicit OFF; defaults unchanged, no leftover owned
module. Fake only system-bus/NM readiness; native user D-Bus, GND, audio, WM and
actual process cleanup are exercised. This is not real P2P/TV/stream proof.

Later with a compatible TV: `cast on`, select it, inspect full screen/video,
explicitly select receiver audio if needed, assess latency/sync and `cast off`.
Check Wi-Fi/internet and original audio choices afterward; repeat ON/window×.
No monitor/TV is available now, so operator acceptance/helpme/G remain deferred.

Sources: [native upstream requirements and dummy mode](https://github.com/GNOME/gnome-network-displays/blob/master/README.md),
[official shutdown fix](https://github.com/GNOME/gnome-network-displays/commit/9512cac8197e66ea6ee8eccbdf67b54ef4b03a76),
[upstream native source](https://gitlab.gnome.org/GNOME/gnome-network-displays/-/tree/0.99.0/src),
[Arch package builds](https://wiki.archlinux.org/title/Makepkg).
