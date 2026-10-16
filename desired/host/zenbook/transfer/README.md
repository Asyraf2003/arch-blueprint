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

`qrcp-blueprint` (local native pacman package, provides qrcp) supplies the Go transfer program; `python-opencv`, `ip`,
`setpriv` (util-linux) and `xdg-open` already exist in the baseline. No new QR
library or custom HTTP/multipart framework. Scripts live in `~/bin` through the
existing CLI materialization path. No autostart hook is added.

Current provider: qrcp0.11.7 + the one-line HTML form fallback patch in
`package/0001-native-upload-form.patch`, packaged as `qrcp-blueprint0.11.7-2`.
The upstream source archive SHA256 is
`e3dcc23b85e2f37f378cf95b41a7a7c2ee5cd9941e3935a3325e3a0c8c770a06`;
source and patch checksums are enforced by canonical `package/PKGBUILD`.
Go and its module checksums build the existing upstream HTTP/multipart provider;
this is a bounded source patch, not a new transfer framework. The private build
cache/archive/binary is not a reconstruction input. The package installs only
/usr/bin/qrcp, license and docs; no service/install script. The distinct package
name prevents an unrelated AUR qrcp update silently replacing the required patch.
Updates to this provider require reviewing/rebuilding the canonical recipe;
ordinary pacman updates and all other AUR packages retain their existing path.

The original AUR qrcp-bin0.11.7-1 was reviewed, built and installed first, then
replaced after the operator reported the phone upload form reloading without a
file. Native inspection proved the form omitted method/action/multipart encoding;
the new regression fails on that stock binary (GET default) and passes on the
patched build. Whether the phone's script was blocked/failed is still unknown;
the patch makes file upload work through native HTML without depending on that
script. Initial local API tests had not exercised the HTML submit declaration.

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

Reconstruction: build the declared local foreign provider from the canonical
recipe (do not ask yay to find qrcp-blueprint on AUR), then materialize the two executable CLI files with the existing
CLI workflow, verify source/live hashes and0755 modes. Build in a disposable directory as the normal user, keeping source/build state
outside Git; existing Go is in the native manifest:

```sh
repo_dir=/path/to/arch-blueprint
build_dir=$(mktemp -d)
cp "$repo_dir/desired/host/zenbook/transfer/package/"* "$build_dir/"
(cd "$build_dir" && makepkg --syncdeps)
sudo pacman -U "$build_dir/qrcp-blueprint-0.11.7-2-x86_64.pkg.tar.zst"
```

Review the proposed native replacement if qrcp/qrcp-bin is installed. Do not use
stock qrcp-bin as recovery for the broken receive workflow; preserve the last
proven patched package/recipe. Run the query-only help paths before a native operator test. Neither deployment nor help opens a port.
Do not replay a current-session temporary config/QR/inbox marker as desired state.
Removing only these two matching CLI files and, if no longer needed, the normal
qrcp-blueprint package disables the new workflow without changing saved received files or
any network policy. Refresh the full CLI receipt after reviewed source changes;
do not apply the entire CLI/host batch merely to deploy these files.

Proof: `tests/test-android-transfer.py`, native loopback qrcp0.11.7, no browser
launch/HOME writes. Covers exact downloaded/uploaded bytes, duplicate/traversal
basenames, local QR decode, absent LAN QR/foreign paths, cancellation, timeout,
browser-open failure, empty-upload rejection, truncated upload with retained partial, parent death and native HTML multipart fallback.
Operator actual Android receive completed into one2681636-byte file with no
partial marker; sending/download/open and Ctrl+C were also accepted. The two
controls were then appended at the bottom of helpme. Broader networks, file sizes
and clean reconstruction remain separate proof.

References: [qrcp upstream](https://github.com/claudiodangelis/qrcp),
[reviewed server source](https://github.com/claudiodangelis/qrcp/blob/v0.11.7/server/server.go),
[Arch AUR recipe](https://aur.archlinux.org/cgit/aur.git/plain/PKGBUILD?h=qrcp-bin).
