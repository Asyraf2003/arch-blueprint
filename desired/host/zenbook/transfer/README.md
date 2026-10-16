# Android QR transfers

Operator-selected interface: `kirim FILE` and `terima FOLDER`; no arguments give
help. One regular file per send; receive creates a private, unique `terima-*`
subdirectory under the selected existing folder. It never overwrites existing
documents. Select files on the phone's upload page, not in the laptop command.
Both devices must share a private LAN, including the existing laptop hotspot.
No cloud relay, companion phone app, persistent enable setting or service.

The controller binds a single RFC1918 IPv4 address on a physical active
Wi-Fi/Ethernet interface, preferring the owned `bp-hotspot0` when active. VPN,
Docker and other virtual links are excluded. Ambiguous/missing addresses are
UNAVAILABLE rather than binding every interface. It does not scan, disconnect,
configure NetworkManager, enable the hotspot, alter firewall rules or change
TaskFirst. AP isolation can prevent peer connectivity even on the same Wi-Fi.

## Native providers and scope

`qrcp-bin` (AUR) supplies the Go transfer program; `python-opencv`, `ip`,
`setpriv` (util-linux) and `xdg-open` already exist in the baseline. No new QR
library or custom HTTP/multipart framework. Scripts live in `~/bin` through the
existing CLI materialization path. No autostart hook is added.

Reviewed provider: qrcp0.11.7 / AUR0.11.7-1, official Linux amd64 archive SHA256
`84220cc93e6e33ba63658b46619c9946c65a86d62ba063d4eac5be34753e786e`.
The AUR recipe downloads that upstream artifact, installs one executable,
completions, license and docs, with no install script or service. Inspect recipe
and checksums again if the package changes; use normal pacman/AUR ownership,
not an untracked binary copied to a system path. Existing manifest dependencies
remain their normal native owners.

qrcp's short default route and LAN-accessible `/qr` browser page are not used.
The controller supplies a fresh 192-bit random route and creates a **local file**
QR page with existing OpenCV. It does not expose `/qr` on the LAN. The generated
page has embedded PNG, no scripts or external assets. qrcp configuration is
temporary and inherited `QRCP_*` overrides are removed. Its working directory is
an empty private scratch directory, not HOME or the selected source directory:
upstream registers both send and receive handlers even for a one-way transfer.
An opposite-direction request therefore cannot write into those user folders.
This is not a hostile-client sandbox or disk quota; the QR URL is a bearer link.

HTTP is deliberately limited to the selected private-network workflow. It is
not HTTPS, pairing authentication, Windows Quick Share protocol compatibility,
or a claim of safety against observers on an untrusted network. Do not publish
the live QR/URL. Phone receipt is operator-verified: qrcp can finish a send request
without proving the phone saved every byte, so the CLI says the sending session
ended, not `PASS`/cryptographic delivery proof.

## Lifecycle, verification and recovery

Every invocation runs in the foreground for at most15minutes. Ctrl+C cancels.
SIGTERM/HUP run cleanup; native `setpriv --pdeathsig KILL` also terminates the
provider if the controller is killed without Python cleanup. The controller
waits for its child to end before deleting private runtime pages/config/logs.
It never signals a separately discovered PID or starts a resident service.
Crash leftovers under XDG_RUNTIME_DIR are generated state, not recovery inputs.

Receiving begins with `.INCOMPLETE` in the new private inbox. It is removed only
after a successful provider completion report. Interrupted uploads retain their
partial inbox and marker; an entirely empty cancelled inbox is removed. Review
the reported folder manually, then retry into a new inbox. Original documents
and successful inboxes are retained. A stale QR page after completion does not
restart a transfer; run the command again for a new token.

Reconstruction: install the declared foreign provider with the normal reviewed
AUR/pacman workflow, materialize the two executable CLI files with the existing
CLI workflow, verify source/live hashes and0755 modes. Run the query-only help
paths before a native operator test. Neither deployment nor help opens a port.
Do not replay a current-session temporary config/QR/inbox marker as desired state.
Removing only these two matching CLI files and, if no longer needed, the normal
qrcp package disables the new workflow without changing saved received files or
any network policy. Refresh the full CLI receipt after reviewed source changes;
do not apply the entire CLI/host batch merely to deploy these files.

Proof: `tests/test-android-transfer.py`, native loopback qrcp0.11.7, no browser
launch/HOME writes. Covers exact downloaded/uploaded bytes, duplicate/traversal
basenames, local QR decode, absent LAN QR/foreign paths, cancellation, timeout,
browser-open failure, empty-upload rejection, truncated upload with retained partial and parent death.
Actual Android scan, transfer both directions and browser appearance remain the
operator acceptance gate; only then append usable controls to bottom of helpme.

References: [qrcp upstream](https://github.com/claudiodangelis/qrcp),
[reviewed server source](https://github.com/claudiodangelis/qrcp/blob/v0.11.7/server/server.go),
[Arch AUR recipe](https://aur.archlinux.org/cgit/aur.git/plain/PKGBUILD?h=qrcp-bin).
