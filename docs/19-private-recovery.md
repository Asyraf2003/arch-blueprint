# Private Recovery Ownership

The selected recovery root is the independent Google-first encrypted kit below.
The September Bitwarden Secure Notes procedure is historical; it is not proof
that today's files or a fresh Vaultwarden client have been restored.

Git owns reconstruction intent, target paths, permissions and procedures.
Keep private keys, OAuth/session state, Wi-Fi secrets, biometric models, account
passwords and recovery codes outside Blueprint. The three private repositories
remain separate; see [repository boundaries](40b-repository-boundaries.md).

After isolated old-vault client recovery, consume only explicitly selected
artifacts through their existing owner. Preserve root/user rclone configs
separately (0600, correct owner); never substitute the old encrypted-archive
remote for current MYPC. Preserve the existing SSH identity. Its legacy
passphrase is currently unrecovered and autoload is disabled; accepted GitHub
HTTPS works independently. Do not repeat credential probes or rotate keys.

Provider sessions are re-authenticated, Howdy faces re-enrolled, NetworkManager
profiles recreated and local development data regenerated from project seeds.
The historical Bitwarden note names/hashes remain available in Git history;
they cannot establish current materialization. Current proof and remaining
acceptance belong in [CURRENT_STATE.md](../CURRENT_STATE.md).

## Domain 4 — four remembered inputs, independent Google recovery kit (12 November 2026)

**Operator-selected policy (supersedes the 11 November Domain 4 proposals above):**
the operator independently retains only (1) Gmail address, (2) Google password,
(3) the eight remaining Google 2FA backup codes, and (4) one strong unique
recovery passphrase. The eight Google backup codes are **single-use**; retain
current unused codes somewhere independent of Gmail, the Zenbook and the
recovered vault. The passphrase also belongs off-device, separately from the
downloaded ciphertext. Never type any of these values into Git, chat, command
arguments, saved shell scripts or public documentation.

The independent recovery chain is:

```text
off-device Gmail + password + Google 2FA backup codes
    -> Google My Drive / ArchBlueprintRecovery / v1 / COMPLETE run
    -> recovery-bootstrap.json.age  -- operator passphrase -->
       original age private identity + old Vaultwarden account email/master password
    -> vaultwarden-data.tar.gz.age  -- original age identity -->
       isolated restored Vaultwarden server data
    -> use recovered old account/master password to unlock client vault
    -> recover other service credentials and 2FA stored in that vault
```

This **does not** assume that GitHub private account or private repositories
can be reached before restoring the vault. The public Blueprint remains an
intended future publication, not a current visibility claim. The recovery
bundle includes its own non-secret Python restoration tool so GitHub access
is not needed for the cryptographic/data-restore step. Do not publish
`vault` or `arch-credentials`.

The existing Domain3 native backup continues to encrypt to the original
age recipient. Domain4 never replaces that encryption or rotates its key.
The source age identity and the **existing** old-vault master credential
already held by the reviewed private recovery inputs are wrapped in a
*separate passphrase-encrypted age file*. The master credential is essential:
restoring the Vaultwarden database alone does not decrypt encrypted account
items. Only that narrowly scoped identity/email/master triplet is sealed;
GitHub, Google, Tailscale, SSH and other private credentials are **not**
copied into the bundle.

### Owner and placement

Canonical tool: `scripts/domain4-recovery.py`, with modes
`enroll` and `recover <download-directory>`.

- `enroll` runs on the existing operator Zenbook as an interactive user.
  The reviewed existing `~/projects/vault/scripts/backup.sh` takes a
  consistent SQLite backup and encrypts it with age, including attachments,
  sends and server keys. It is pinned against the reviewed backup-script
  bytes. It does not alter the running Vaultwarden container.
- The tool prompts interactively through `age -p`; the passphrase never
  appears in argv, environment variables, stored CLI output or Git. The
  age private identity and Vaultwarden master are assembled in memory,
  never staged as plaintext in the recovery upload. A second passphrase
  entry verifies decryption.
- A temporary private rclone configuration copies the authenticated
  `MYPC` Google OAuth parameters but clears only `root_folder_id`
  **in the temporary copy**. Google My Drive root, not `MYPC:` and
  not any of the seven bisync-managed directories, owns the new directory
  `ArchBlueprintRecovery/v1/<unique-run>`. Existing MYPC remote config,
  root ID, folder receipts/history, OAuth token and PC mode are untouched.
- Upload only encrypted backup, encrypted bootstrap, the non-secret
  restorer, HOW-TO and hash manifest. Download from Google to verify
  byte-identical ciphertext and successful age opening. Publish
  `COMPLETE.txt` **only after** the checks pass. Older completed
  snapshots are not deleted or overwritten. Partial folders with no
  COMPLETE marker are never accepted recovery sources.
- The local enrollment receipt at
  `~/.local/state/arch-blueprint/domain4-recovery/latest-enrollment.json`
  records folder, ciphertext hashes and verified result, **no secrets**.
- `recover <folder>` on another machine asks the same passphrase,
  verifies the complete marker/digests and safe tar content, checks
  restored SQLite integrity, and publishes data to a *new*
  `~/vaultwarden-recovered-domain4`, never overwriting the production data at
  `~/projects/infrastructure/vaultwarden/data`. The old account email/master are written
  only to the operator-private 0600 file
  `~/.local/state/arch-blueprint/domain4-recovery/recovered-vault-login.json`;
  this is temporary sensitive recovery material to remove after use.

### Bounded operator execution

After reviewing and updating the main checkout cleanly:

```bash
python3 tests/test-domain4-recovery.py
python3 scripts/domain4-recovery.py enroll
```

The first step uses only dummy data and no cloud secrets. The second
prompts for the passphrase twice, takes a fresh encrypted snapshot,
uploads to the dedicated Google Drive root folder, checks real cloud
readback, then prints `DOMAIN4_CLOUD_KIT=PASS` and the Google Drive folder.

Recovery from a fresh host requires a Google login, age and Python 3,
downloading *all* files from a subfolder with `COMPLETE.txt`, then:

```bash
python3 recovery-tool.py recover .
```

Do not move recovered data over a live directory or delete the previous
vault until the restored old-account client has been authenticated and
the intended items are actually readable.

### Fresh client acceptance

Start a separate Vaultwarden instance against the recovered directory, using
the reviewed native image/provider and a new client profile. Keep an isolated
test bound to loopback; verify that its API, identity and vault URLs all point
to that instance before authenticating. Current Bitwarden CLI requires HTTPS
even for loopback. Use the native TLS endpoint with certificate verification;
for an isolated fixture, a guest-local certificate can be trusted only by that
client through `NODE_EXTRA_CA_CERTS`. Production keeps its existing TLS owner.

Authenticate the old recovered account, unlock, sync, and prove an original
item decrypts and can be retrieved. A database count, health endpoint or login
alone does not prove item readability. Keep item contents, identifiers and
session keys out of logs and Git. Lock the client after proof and remove the
temporary plaintext `recovered-vault-login.json`; preserve the original encrypted
kit and actual recovered generation. Current acceptance evidence belongs in
[CURRENT_STATE.md](../CURRENT_STATE.md).

### Guarantees and remaining limits

1. The one-time kit protects a **point-in-time snapshot**, not an
   automatically refreshed backup. Existing Domain3 change-driven GitHub
   backup remains separate and follows the already accepted PC-mode
   policy (`default` stops the automatic owner). Re-run `enroll`
   deliberately after substantial vault changes or implement a separately
   approved ciphertext-only Google refresh. Do not claim this kit is a
   continuously updated mirror.
2. The local cloud roundtrip proves the current MYPC Google OAuth works
   through a temporarily unscoped remote. It does **not** prove that a
   different device can pass Google 2FA: operator retains the external
   Google backup codes and must attest they are current and accessible.
3. rclone's shared Google OAuth client is being retired during 2026.
   Existing MYPC 7/7 passed, but new OAuth login/long-term scheduled
   uploads may require an operator-created **personal OAuth client**.
   Never reset the current remote or bisync listings merely to make this
   kit. A fresh Google browser can download an already-uploaded kit
   without rclone.
4. The legacy SSH passphrase and TPM credential are not needed for this
   Gmail-first data recovery, and no SSH key is rotated here. Original
   LUKS TPM recovery and any independent off-device LUKS passphrase
   remain Domain1/whole-machine concerns, not blockers to decrypting a
   *downloaded* Vaultwarden archive on a fresh machine.
5. Key risk remains: the original age identity and vault master are
   already in an existing **private** credential repository. That is
   not transformed into a public-safe secret store by this kit.
6. If the operator loses the four remembered items, the Google account
   cannot be recovered, the passphrase cannot be recalled, the sealed
   bootstrap is corrupted or the original old-vault master has changed,
   recovery may fail. No TOTP codes or passphrases are requested in chat.

Domain 4 acceptance requires at minimum a native
`DOMAIN4_CLOUD_KIT=PASS` (encrypted Google upload/readback and passphrase
opening) and operator confirmation that Gmail login plus unused Google
backup codes and passphrase are retained independently. Independent fresh-client
closure additionally requires the actual restore/login/item proof above; source
code and documentation alone do not establish it. This remains separate from
fresh workstation parity and physical boot/security/hardware acceptance.
