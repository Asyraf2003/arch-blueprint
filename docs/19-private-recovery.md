# Private Recovery Ownership

Status: GREEN/CLOSED — Bitwarden Secure Notes are the accepted initial private recovery mechanism.

## Principle

Git stores reconstruction intent, target paths, permissions, fingerprints, and recovery procedure.

Git must never store secret values, private keys, OAuth tokens, encrypted-remote passwords, Wi-Fi PSKs, biometric models, or live authentication sessions.

For the initial Personal Arch v2 baseline, the operator selected the simplest private recovery model:

```text
Git
→ public reconstruction contract

Bitwarden
→ exact private recovery artifacts

providers
→ re-authentication where exact file preservation is unnecessary

local regeneration
→ password reset / biometric re-enrollment / seeded dev state
```

## Selected External Recovery Owner

Bitwarden is the approved external private recovery owner.

Recommended vault item:
- `Personal Arch v2 Recovery`

Selected representation for the current free Bitwarden account:
- store each private artifact manually as its own Bitwarden Secure Note;
- use the original filename as the Secure Note name;
- store the file contents in that note;
- no attachment workflow is required for the current baseline.

Stored private artifacts:
1. root Drive Sync rclone config:
   - source: `/root/.config/rclone/rclone.conf`;
   - restore target: same path;
   - target owner/mode: `root:root 0600`;
2. user rclone config:
   - source: `~/.config/rclone/rclone.conf`;
   - restore target: same path;
   - target owner/mode: `asyraf:asyraf 0600`;
3. SSH private key:
   - source: `~/.ssh/id_ed25519`;
   - restore target: same path;
   - target owner/mode: `asyraf:asyraf 0600`.

The two rclone files are intentionally preserved separately:
- both are 1060 bytes;
- both expose `ArchClone:` and `ArchBackupCrypt:`;
- their provider-redacted representations match exactly;
- their raw hashes differ, meaning secret material differs;
- therefore neither should be silently substituted for the other during faithful recovery.

Observed identities:
- root rclone sha256:
  `3223a5aa57c8cac7bfbbac40a3ec17ca50d194c3d5dc955fc5fed5938865435d`;
- home rclone sha256:
  `5f219edd380969c047281494936a0b9aba7fb8163c5938abd8c16603bc1cb0cd`;
- SSH public-key fingerprint corresponding to the private recovery key:
  `SHA256:bkvGAdIa2Kg2iZi0PPbWie23352St4NE9Qbz09RX8M8`.

Do not store the private-key contents or raw rclone configs in this repository.

## Recovery Classification

| Private/input state | Recovery strategy |
| --- | --- |
| operator account password | regenerate/set interactively |
| Howdy biometric model | re-enroll locally |
| root rclone config | exact restore from Bitwarden |
| user rclone config | exact restore from Bitwarden |
| SSH private key | exact restore from Bitwarden |
| SSH public key | derive/reuse; fingerprint is documented |
| SSH known_hosts | regenerate |
| Wi-Fi/NetworkManager secrets | recreate/re-enter |
| Codex authentication/session | re-authenticate with provider |
| Claude authentication/session | authenticate when installed |
| GPG private keys | none observed |
| AWS credentials | none observed |
| Docker auth config | none observed |
| npm auth config | none observed |
| local MariaDB/PostgreSQL data | regenerate from migrations/seeds |

## Bitwarden Root-of-Trust Rule

The Bitwarden account itself must be recoverable independently of the laptop, SSH key, and rclone encrypted backup.

At minimum:
- the operator must know/control the Bitwarden account authentication path;
- any required second-factor recovery method must remain available independently of this workstation.

Do not create a circular dependency where Bitwarden access requires a secret that exists only inside Bitwarden or only on the lost workstation.

## Materialization Status

Operator-confirmed on 2026-09-20:
- the three required private artifacts are stored in Bitwarden Secure Notes;
- each note is named according to its source filename;
- Bitwarden account access is independently available from multiple safe locations/devices.

For the current minimal baseline, this operator confirmation is accepted as sufficient materialization evidence. No additional byte-for-byte restore ceremony is required before continuing reconstruction-readiness work.

The repository never receives the secret contents.

## Restore Procedure

On a fresh machine:
1. regain access to Bitwarden independently;
2. copy the contents of each named Secure Note back into its documented target file;
3. apply the documented ownership/modes;
4. use the restored SSH key for Git/server access;
5. use the restored root rclone config for Drive Sync;
6. use the restored user rclone config for interactive user rclone workflow;
7. re-enter/re-authenticate/regenerate the remaining states according to the table above.

## Closure Rule

The private recovery policy and current minimal materialization are CLOSED.

Bitwarden Secure Notes are the accepted initial recovery mechanism for the three exact private artifacts.

Final clean reconstruction proof may begin.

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
  `~/vaultwarden-recovered-domain4`, never overwriting live
  `~/vaultwarden-data`. The old account email/master are written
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
backup codes and passphrase are retained independently. Independent
fresh-device restore is the strongest subsequent proof; source code and
documentation alone do not establish deployment.
