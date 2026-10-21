# Encrypted native keyring without repeated GNOME dialogs

Spotify SUPER+S reproduced a **new Default Keyring creation** prompt. Face/password
authentication already worked. No persistent vault/default alias existed; changing
browser flags could not fix Spotify. Operator rejected a passwordless vault.

Use the package-owned `gnome-keyring-daemon.service` and socket, with one drop-in
that starts the same foreground daemon through `~/bin/.keyring/helper`.
The helper reads an independent random 256-bit vault password from the existing
system-scoped TPM credential mechanism, passes exactly 64 hexadecimal bytes on
stdin, and execs the native daemon. No resident helper, extra service, PAM change,
package installation, browser backend downgrade or changed face fallback.

Normal `gnome-keyring-daemon --unlock` against an already running daemon returned0
while leaving the collection LOCKED on GNOME Keyring51.1. This design uses startup
stdin instead; native isolated restart proof includes a stored dummy item.

## Ownership and files

| File | Classification |
|---|---|
| This directory | Git canonical implementation/config/lifecycle |
| `~/bin/.keyring/helper` | Materialized executable,0755 |
| `~/.config/systemd/user/gnome-keyring-daemon.service.d/10-blueprint-tpm.conf` | Materialized native drop-in,0644 |
| `/etc/credstore.encrypted/zenbook-keyring.cred` | Root0600 TPM ciphertext; private, never Git |
| `~/.local/share/keyrings/` | Native encrypted vault/generated private state; explicit export to the approved private credentials repo, never blueprint |
| `~/.local/state/arch-blueprint/keyring/recovery.age` | Private0600 armored recovery; explicit private recovery input, never blueprint |

`age` and `gnome-keyring` are existing installed native packages. `age` is added
to the native manifest so recovery is also available after reconstruction.
Existing operator SSH public key is only a recovery encryption recipient; its
passphrase is never reused as the vault password. Existing SSH credential is
never decrypted or changed by this feature.

## Explicit lifecycle

From the repository root, as the operator:

```sh
python3 -B desired/host/zenbook/keyring/reconcile.py setup
python3 -B desired/host/zenbook/keyring/reconcile.py verify
```

`setup` is first enrollment only. Requires exact mapped host, baseline XDG paths,
TPM2, accepted noninteractive sudo policy, no persistent vault/default alias and
no transient session items. It writes encrypted recovery first, seals/verifies
the independent password, materializes files and restarts the native provider.
It refuses to regenerate over an existing credential/recovery/vault. An interrupted
enrollment retains its encrypted artifacts: investigate and recover, never delete
them just to make setup succeed. Native restart is refused if session items exist.

`apply` reuses an already decryptable credential and materializes/verifies canonical
files. It restarts the native provider; schedule outside a concurrent keyring
operation. Unknown drop-ins, file drift or transient session items stop it.
`verify` does not restart, create, unlock or enumerate application secrets. It
checks native unit ownership of the Secret Service, unlocked persistent default,
encrypted binary vault, exact source/modes, TPM decrypt and private recovery copy.
It does not claim that external backup or clean reconstruction has been proven.

On apply failure the owned drop-in is removed and stock native startup restored;
vault, encrypted credential, helper and recovery are retained. Subsequent
application prompts are possible until repair. A failure restoring the native
unit remains an error, not an automatic success claim.

Disable automatic startup without deleting any app data:

```sh
python3 -B desired/host/zenbook/keyring/reconcile.py disable
```

The current daemon is left alone. At its next start, stock behavior resumes and
may prompt for the existing vault password. For implementation rollback select
the previous Git version and review materialized drift; do not erase the vault.
To re-enable use `apply`. No new public CLI/help entry is needed. `pc-health` reports AUTO/MANUAL and
UNLOCKED/LOCKED through query-only D-Bus with auto-start disabled; it never reads
application secrets or decrypts the TPM credential.

## Recovery before reinstall, TPM clear or replacement

The latest operator policy selects the private credentials README as the sole
guide. Its `./start keyring-input` explicitly exports native encrypted files and
re-envelopes the unchanged independent vault password to the already-selected
private age identity. The previous recovery ciphertext is retained privately;
the source daemon/vault/password are unchanged. The agent does not run that export
as an audit. A target uses bounded `./start keyring`: hash-checked import, native
recover/reseal and apply. Native application writes are preserved after provider
handoff. No setup over an existing vault or extra external store is required.

When ARCH_BLUEPRINT_CREDENTIALS_DIR selects a valid prepared manifest, recover
uses that private age identity without a TTY. Outside that explicit path the
existing SSH-recipient/TTY recovery below remains available. A missing user bus
is an error; an absent Secret Service is a valid fresh-target state and native
apply starts the package-owned provider. An existing provider still must have no
transient session items before restart.

Keep **both** the encrypted native `~/.local/share/keyrings/` directory and
`recovery.age` in the two approved private recovery repositories. Prepared input
is an explicit operator action; it is not silently assumed done. Never put their
contents in a public blueprint or Issue.
The existing SSH private key and its known passphrase must remain independently
recoverable through the accepted Bitwarden path (`docs/19-private-recovery.md`).

After restoring private files and the SSH key with correct permissions:

```sh
python3 -B desired/host/zenbook/keyring/reconcile.py recover
python3 -B desired/host/zenbook/keyring/reconcile.py apply
```

`recover` requires an operator TTY. Native age may ask once for the SSH private-key
passphrase; its decrypted vault password stays in process memory/stdin. It reseals
to the current TPM, preserving any previous encrypted credential. It does not
change the native vault password or reset application credentials. The same
procedure handles PCR-policy/TPM changes. Losing both TPM access and the recovery
artifact/SSH recovery key loses the ability to unlock this vault; a fresh empty
vault would require deliberate app re-authentication, not a silent reset.

## Live proof — 16 October 2026

Native setup sealed the credential and created the encrypted vault. Initial final
verification correctly rejected helper mode0700 instead of0755: private umask
masked creation modes. Fixed explicit fchmod, added regression proof and reapplied
the same credential/vault. Final apply reports defaultUNLOCKED, TPMPASS, native
encryptionPASS and canonicalPASS; native unit owns Secret Service. Private backup/
logs: `~/.local/state/arch-blueprint/keyring-deploy.wj20zy6d`. Original files absent;
package unit snapshot retained. Operator confirmed Spotify/Brave no-dialog A/B SUCCESS, face/password retained.
Next login/boot and external private backup are still pending. No automatic reboot/merge.

## Security boundary and proof

Vault remains encrypted at rest; copied TPM ciphertext requires the TPM and its
policy. The independent recovery copy requires the SSH private key. This is
automatic session storage opening, **not cryptographic binding to a face scan**.
The existing operator NOPASSWD sudo/session trust boundary is unchanged; a
compromised logged-in session can already use the unlocked Secret Service.
No additional GNOME dialog is expected once the default vault is available, but
application-specific and next-boot behavior still require actual proof.

```sh
python3 -B tests/test-keyring-tpm.py
python3 -B tests/test-keyring-tpm.py --native
```

The optional native fixture uses a private D-Bus/HOME, public dummy vectors and
disposable SSH key. It exercises the real helper stdin/exec, encrypted GNOME
vault, item preservation over restart and native age SSH-recipient recovery.
It does not touch the actual keyring or seal TPM credentials.

Primary references: [GNOME daemon startup](https://wiki.gnome.org/Projects/GnomeKeyring/RunningDaemon),
[systemd credentials](https://systemd.io/CREDENTIALS/),
[age SSH recipients](https://github.com/FiloSottile/age#ssh-keys).
