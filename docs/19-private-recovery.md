# Private Recovery Ownership

Status: POLICY CLOSED — Bitwarden selected as the external private recovery owner; attachment materialization/proof remains required before final reconstruction proof.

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

Preferred representation:
- if the Bitwarden account supports encrypted file attachments, store the files below as attachments;
- if attachments are unavailable, store a base64 encoding of each file in separate Secure Note fields/items so exact bytes can be reconstructed without relying on copy/paste newline behavior.

Store these exact private artifacts:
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
  `SHA256:+kFqoYwvpfwQrkzn1zkdz0XJFVmuXAYd7G+QR3rH1uw`.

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

## Materialization Proof

Policy selection alone does not prove the private artifacts are safely recoverable.

Before final clean reconstruction proof, verify:
1. each of the three required private artifacts exists in Bitwarden, either as an encrypted attachment or exact base64 representation;
2. recover each artifact into a temporary private directory;
3. verify SHA-256 for both rclone configs against the identities above;
4. derive the public key from the recovered SSH private key and verify its fingerprint matches the documented fingerprint;
5. delete the temporary recovered copies after proof.

The repository never receives those downloaded artifacts.

## Restore Procedure

On a fresh machine:
1. regain access to Bitwarden independently;
2. download the exact private attachments to a temporary private directory;
3. install them to their documented targets with the documented ownership/modes;
4. verify hashes/fingerprint without printing secret contents;
5. use the restored SSH key for Git/server access;
6. use the restored root rclone config for Drive Sync;
7. use the restored user rclone config for interactive user rclone workflow;
8. re-enter/re-authenticate/regenerate the remaining states according to the table above.

## Closure Rule

The private recovery **policy** is CLOSED.

The private recovery **materialization proof** remains OPEN until the Bitwarden attachments are uploaded and independently verified.

Once that proof passes, final clean reconstruction proof may begin.
