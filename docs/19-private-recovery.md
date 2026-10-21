# Private Recovery Ownership

## Current contract — operator decision 21 October 2026

The operator guide and bootstrap-input repository now exists as
[`Asyraf2003/arch-credentials`](https://github.com/Asyraf2003/arch-credentials).
Its README is the only guide the operator should need, including GitHub access,
clone, local input entry and the eventual full reconstruction sequence.
Input preparation is implemented; whole-installer connection and fresh-target
proof remain pending. Do not call a complete input file a reconstructed system.

Current source roles:

- `arch-credentials`: guide, bootstrap credentials/tokens and the material needed
  to open the Vaultwarden backup and access the reconstructed vault/PC;
- `vault`: native Vaultwarden infrastructure and encrypted backup database/files;
- restored Vaultwarden: everyday credentials and the existing SSH/rclone Notes;
- `arch-blueprint`: intent, paths, permissions, implementation and proof metadata;
  no secret values.

Operator consciously requires all recovery material in those two private repos.
There is no required external recovery store, USB, off-repository key or extra
encryption layer. The native age backup format remains; its opening material is
provided by the credentials checkout. The existing vault bootstrap's USB path
needs the bounded adapter scheduled in the approved workflow; it has not been run
on the active server. The three historical Notes are in local Vaultwarden,
not an independently available Bitwarden cloud account.

Dependency order: private bootstrap inputs → vault data/service recovery → vault
access → SSH/rclone/keyring/project consumers according to their explicit mapping.
Keep root and user rclone inputs distinct. Native keyring data and recovery input
still need a concrete mapping into the two repos; availability is not assumed.
New target-specific TPM/UUID/boot/session identities are generated natively.

The operator enters/imports real values locally through the private repo. Logs,
chat and blueprint commits contain names/status/ownership only. First-slice tests
use dummy inputs. Full rebuild passes only if the operator can follow that one
README without other guides or ad hoc repair. A failed guide is fixed and proved
again, not retroactively marked GREEN after manual debugging.

## Historical classification — superseded where the current contract differs

The following records retain old artifact/proof context. They are not authority
to require a third recovery source or treat the Notes as independent cloud access.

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

Reconstruction wiring (22October2026): private inputs/recovery.json selects each
artifact explicitly from restored self-hosted Vaultwarden or an operator-imported
file in the credentials repo. Native SSH verifies the accepted key fingerprint,
TPM/agent and GitHub authentication. The GitHub SSH provider intentionally exits1
after successful authentication; use its success message/account as well as status
([upstream contract](https://docs.github.com/en/authentication/connecting-to-github-with-ssh/testing-your-ssh-connection)).
Root/user rclone retain separate consumers and native OAuth refresh. Historical
raw token hashes above are evidence, not a fixed recovery requirement.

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


## Added native encrypted keyring — 16 October 2026

The three historical Bitwarden artifacts above remain confirmed. A new private
recovery input is now required for TPM-backed GNOME Keyring automation (#72):

- `~/.local/state/arch-blueprint/keyring/recovery.age`: mode0600 armored age
  ciphertext encrypted to the already documented operator SSH public key; keep
  outside this disk, e.g. a new Bitwarden Secure Note `zenbook-keyring-recovery.age`.
- `~/.local/share/keyrings/`: native encrypted vault/provider state. Preserve
  privately when retaining app credentials; it is never canonical Git payload.
- `/etc/credstore.encrypted/zenbook-keyring.cred`: root0600 generated TPM credential.
  Recreate after a TPM/reinstall change using the restored recovery artifact and
  existing independently recoverable SSH private key/passphrase.

Local encrypted artifact and native recovery fixture are proven; **external copy
of these new inputs is not yet operator-confirmed**. Earlier baseline closure
does not prove this addition is backed up. Do not declare fresh reconstruction
of the new vault GREEN until private recovery prerequisites are available.
No actual SSH passphrase/private key is read or copied by enrollment.
Procedure and trust boundary: `desired/host/zenbook/keyring/README.md`.
