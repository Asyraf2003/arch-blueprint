# Automatic paired opening and foreground USB transport

Maintainer contract. The private credentials README is the sole operator guide.
Latest operator policy is clone → connect → automatic normal recovery. Enrollment
is once per pair; the independent passphrase capsule remains the emergency path.
It is not a prompt on normal transfers, copies or opening. Installer consumer
and full fresh-VM/reverse recovery still need their later proof.

## Native routine key

`paired_opening.py` creates a dedicated native age key in a private0700 folder
outside Git. `identity.txt`, `recipient.txt` and manifest are0600. This routine
identity deliberately stays usable in private local/device storage; native OS
and app storage protect it. It is distinct from the already enrolled encrypted
emergency identity. Neither raw routine key nor passphrase is a Git input.

The manifest binds the native routine public key/private-file hashes and the
independently selected emergency capsule hash/public recipient. New kits target
both recipients. Native age can open through the stored routine identity with
stdin closed; only emergency opening prompts for the fourth anchor. Hashes
identify bytes and native keys perform decryption.

After authenticated transfer, publish validates a stable private copy with
native opening before reserving an exclusive sink; manifest is last. An
existing matching key is idempotent. Different/corrupt keys never rotate or
overwrite a previous identity. Cleanup only removes its reserved inode.

## Native device transport

`recovery_phone.py` is a finite PC job using the C-selected native ADB USB
forward/reverse and OpenSSH/SFTP foreground provider. It owns its ADB/HTTP
children and no-rebind mappings, selects the proven serial/user0 Termux UID,
and preserves an unknown existing ADB owner. It never resets a global server.
Source/private paths are outside Git and the only HTTP content is public
bootstrap/code and public metadata. Routine private-key bytes travel by SFTP.

The Phone bootstrap installs Python/Git only when missing, for the same Python
validators instead of another package/crypto implementation. Existing C age/SSH
packages are reused. Its public code ZIP comes from selected Git code objects
and is hash-checked before execution. It does not copy private repo inputs.

To avoid typing a command on routine connection, native Android opens Termux
and uses a fresh terminal session. Before typing the public bootstrap command,
require exactly one newly observed Termux shell and Termux foreground focus.
The supported create-session shortcut is from the installed version's
[Termux0.118.3 source](https://github.com/termux/termux-app/blob/v0.118.3/app/src/main/java/com/termux/app/terminal/TermuxTerminalViewClient.java#L205).
Android [DisplayContent owns mCurrentFocus](https://github.com/aosp-mirror/platform_frameworks_base/blob/master/services/core/java/com/android/server/wm/DisplayContent.java);
the guard reads `dumpsys window displays`, waits before injecting the shortcut,
and accepts only one user0 Termux terminal focus. Numeric UID and task names
from [native Toybox ps](https://github.com/landley/toybox/blob/master/toys/posix/ps.c)
bind observed shells without recording command arguments. Failures preserve
selected process/focus metadata and a private display for the next discriminator.
No unknown existing shell receives the command. Native Android input/USB/unlock
restrictions remain explicit real-device capabilities, not inferred from docs.

`phone_recovery_peer.py` keeps a native persistent SSH host key in Termux private
storage; per-session public client authorization and data are separate private
temporary directories. Password/shell forwarding/login are disabled; native
internal SFTP is the only SSH command. Its `-d` is an initial directory, not a
chroot: the authenticated paired client is trusted at the Termux UID boundary.
The child is independently bounded by native timeout; ordinary cleanup stops
only its own child/group. First peer enrollment requires the fingerprint from
the selected Phone display, separately from keyscan. Thereafter the pinned host
key and fixed host alias verify it automatically despite dynamic forward ports.

Push mode publishes the routine key plus encrypted emergency bundle separately
from the recovery kit. A fresh PC uses pull mode, its new SSH client authorized
through the selected USB bootstrap; it does not need the old PC's private SSH
key or type the emergency passphrase. The Phone checks the independently
selected manifests and their cross-binding. A PC-generated random challenge
is encrypted to the routine recipient; its plaintext/hash is not given to the
Phone. Native opening with stdin closed must return the matching digest.
Context/session mismatch or any incomplete check cannot report readiness.

STOP/expiry closes the foreground Phone session, preserves its persistent keys,
removes session raw-key copies, and PC removes/waits only owned mappings/servers.
Unproven cleanup is PARTIAL, never PASS. No background lifetime, biometric,
Keystore, lost-both-devices emergency location or full workstation claim is added.

## Proof boundary

New eleven-case native routine-key proof covers unattended opening plus emergency
fallback of the same D1 kit, key/public binding, hashes/privacy/Git/links, stable
private copy/idempotence, no rotation and failure/replacement preservation.
Native SSH public comments are canonicalized to type/blob before authorization
or bootstrap interpolation, including user@host and shell metacharacters.
Six isolated Linux SFTP cases cover push then a fresh-PC pull with a new
client key, stable host pin/no phrase; wrong host pin refusal; changed inbound
key refusal. Linux StrictModes uses a private ancestor in the NSS home and PAM;
Termux omits unsupported PAM. Dedicated CI supplies the native SSH provider.

Real Android additionally required atomic marker publication: the caller writes
OPENING_CHECK/STOP/KIT_CHECK to a private temporary name then renames it, so an
empty in-flight file cannot be mistaken for a complete session nonce. Termux
Python omits hard links; exclusive0600 copies with inode-owned failure cleanup
provide its native publication path. The selected real Phone proved automatic
routine opening after these guards, independently of the Linux fixtures.

The same authenticated foreground session optionally transfers a complete kit.
Caller-selected context/hash travel separately from its ciphertext and are bound
to the current session. Phone native age/D1 validation and immutable promotion
must finish before KIT_READY. A fresh PC can pull the selected ciphertext and
promote it with the restored routine key. Wrong context preserves the previous
Phone current. The proven fresh shell is replaced with the foreground bootstrap;
Termux natively removes its successful session, avoiding accumulation of tabs.

These are new seams, not a repetition of accepted C's8 real-Phone cases or D1's
14 cases. Actual Android UI injection, provider installation and automatic
Phone opening/publication still require the selected real-device job. A bound
USB cable or an operator permission statement is not that proof. Existing
main PC data and Phone state are preserved; no formatting/reset is involved.
