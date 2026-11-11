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

## Domain 4 — independent loss-of-laptop continuity (11 November 2026)

This is an extension of the **closed September three-note baseline** above, not a
reversal of it. Domain 4 asks a different question: can the operator reopen
the recovery chain on another device if the Zenbook, its TPM, authenticated
sessions and local Vaultwarden installation all disappear at once?

No password, TOTP seed, recovery code, private identity, passphrase, OAuth
token, rclone config body, or live vault contents belong in the Blueprint,
issues, CI logs, shell history, or the conversation.

### Recovery dependency graph

```text
Independent operator identity + provider 2FA/recovery
  |
  +-- GitHub account --------------------------+
  |     |                                      |
  |     +-- private vault: encrypted backup    |
  |     +-- private arch-credentials: age key --+--> age decrypt --> Vault restore
  |
  +-- external Bitwarden account / Secure Notes
  |     +-- historical root rclone, user rclone, SSH private key
  |
  +-- Google account --> MYPC Drive access / new rclone OAuth token
  +-- LUKS recovery passphrase outside TPM / Zenbook
```

**Availability:** matching local and GitHub age private-key blobs is proof
that the existing key can be retrieved *after GitHub login*. It is **not**
proof of independent recovery if the GitHub account is inaccessible. An
offline/off-GitHub encrypted recovery copy of the age identity and, if
required by the loss model, an accessible encrypted vault archive remove
that single-provider dependency. Its opening passphrase must be independent
of the lost PC and the very vault being recovered.

**Confidentiality:** the current age private identity is stored in a
private Git repository. Private visibility is an access control, not
encryption of a plaintext private key from an account/repository compromise.
Someone with sufficient access to both private repositories may possess
both ciphertext and its decryption identity. Do not make those repos
public, copy the identity to the public Blueprint, or declare the
arrangement independently secure. Moving/rotating that live key or
rewriting Git history is a separate, explicitly approved migration with
retained old-archive recovery; it is not part of this read-only assessment.

An email address is an account identifier, not an age passphrase. The
existing backup is **recipient-key encrypted**, not password-encrypted.
A memorized passphrase can protect a separate recovery copy of the age
identity without re-encrypting the live Vaultwarden backup. A Gmail password
by itself does not unlock GitHub 2FA, Bitwarden 2FA, LUKS or age ciphertext.

### Current evidence and remaining independent checks

| Recovery owner | Local / previously accepted proof | Off-device proof required |
| --- | --- | --- |
| GitHub HTTPS / three repositories | `gh api user` returned the intended account; `vault` and `arch-credentials` checkouts have expected origins; repository visibility was previously checked private | Sign-in and GitHub 2FA recovery method/passkey or unused recovery codes independently accessible without Zenbook or recovered Vaultwarden |
| External Bitwarden Secure Notes | Three original private-artifact notes and independently accessible Bitwarden account were operator-confirmed on 20 Sep 2026 | Confirm **currently** that master password, 2FA recovery, and notes are available from a separate device or offline method; no note contents in proof |
| Vaultwarden ciphertext / age identity | Domain 3 native synthetic age/SQLite WAL restore PASS; local `inputs/vault/identity.txt` is owner-only mode 0600 and identical Git blob in private `arch-credentials` | Verify GitHub independent access and an independent recovery copy of the age opener; avoid plaintext key export to this repository |
| User MYPC rclone | `MYPC` remote and token exist; native Drive 7/7 transfer and history tests accepted in Domain 2 | Google account/2FA independently accessible; personal Google OAuth client required for long-term continuity before retirement of rclone's shared client |
| Historical root rclone | Exact root config was previously backed up into a separate Secure Note; recent local `sudo test -f` returned absent | This **legacy whole-home archive** is not used by the current seven-folder MYPC service; don't recreate it to "repair" working MYPC. Restore only for a real historical archive need |
| SSH | `id_ed25519` exists, owner-only 0600; public file absent; original recovery note documented | Old passphrase is unknown and the current TPM credential isn't portable. GitHub HTTPS works: mark SSH convenience **unrecovered**, not an account-access blocker; no implicit rotation |
| Proton VPN / Tailscale | WireGuard profile exists, prior Proton connection and Tailscale Serve proof accepted | Provider account sign-in/re-enrollment independent of device; don't copy the existing WireGuard private key into public Git |
| LUKS | Domain 1 verified actual TPM automatic SSD unlock and retained GREEN recovery proof | Operator-controlled recovery passphrase available independently of SSD, TPM and laptop; never ask for or publish its value |

The operator's previous GitHub/Bitwarden sign-ins on the Zenbook do **not**
establish off-device account recovery. A provider's ability to resend a
message to Gmail does not eliminate MFA or recovery-code requirements.
Keep the status `UNVERIFIED_EXTERNAL` until the operator verifies the
off-device path.

### Minimal external acceptance and follow-up

1. From a separate trusted device (without signing out of or modifying the
   Zenbook), verify GitHub access and a recovery method that does not depend
   on Vaultwarden or the Zenbook; verify external Bitwarden access and its
   two-step recovery method. Note only `PASS/FAIL/NOT_SET`, never codes.
2. Confirm Google account and its independent MFA/recovery path. Create a
   personal Google Cloud OAuth client for rclone's existing `MYPC` remote
   when the provider-side input is ready, keeping the exact root folder ID,
   seven pair listings, history and PC-mode policy. **Do not** run
   `rclone bisync --resync`, `mypc-sync init`, reset token, or delete
   working credentials as a preparation step.
3. Confirm the LUKS recovery passphrase and an independent age identity
   opener (and the required encrypted archive availability) are held outside
   the Zenbook and are not circularly protected by the same GitHub/Vault
   account they must recover. Do not read them into logs or chat.
4. Preserve the encrypted SSH key and unknown passphrase until operator
   chooses a separate re-enrollment path. The absent public key can later
   be derived from a **usable** private key/agent; it is not proof of a
   broken current GitHub HTTPS route.

Authoritative provider references:
- GitHub: https://docs.github.com/en/authentication/securing-your-account-with-two-factor-authentication-2fa/recovering-your-account-if-you-lose-your-2fa-credentials
- Bitwarden: https://bitwarden.com/help/two-step-recovery-code/
- rclone Drive personal OAuth client: https://rclone.org/drive/#making-your-own-client-id

**Domain 4 closure rule:** no secret values committed or rotated; every
critical independent recovery path marked `VERIFIED` or explicitly
operator-confirmed external with its actual independent opener; current
unverified paths remain visible blockers. Repository documentation alone
never counts as a successful off-device recovery.
