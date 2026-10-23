# Native owner staging fixture — D2

Maintainer evidence only. The private credentials README remains the sole
operator guide. This fixture adds no real export command, service stop, key
migration, runtime pin change, transfer or installer consumer.

## Contract and scope

Vault's native online SQLite backup can be internally healthy while its
attachment copy belongs to an earlier generation. A native owner barrier must
cover **all writers and the whole DB/non-DB capture interval**. SQLite integrity
and the outer D1 file hashes cannot establish that barrier.

`tests/native-recovery-staging.py` exercises the missing boundary using dummy
data and generated age identities. It reads only these code objects from the
explicit source checkouts, never their private inputs, backups or live data:

| Owner | Pinned source | Reused implementation |
| --- | --- | --- |
| Vault | `ee0085d4fc906989e11876f6f092c3c8ed2e1e07` | `scripts/backup.sh`, `scripts/restore.py` |
| Credentials/keyring | `4a644abed4e968f0a3f7faba4812fee82b82e461` | `keyring_inputs.py`, `start`'s `private_write` |
| Blueprint | Checked-out source, recorded as context revision | D1 `recovery_kit.py` |

The source checkouts need those Git objects. An uncommitted edit cannot silently
change a pinned owner. The runner reports source-code SHA256 values and refuses
missing objects. All generated plaintext, keys, staging, output and lock files
live in disposable temporary directories removed at case completion.

Run from the Blueprint checkout with native Python, age/age-keygen, SQLite CLI,
tar, Bash and flock available:

```sh
python3 -B tests/native-recovery-staging.py \
  --vault-source /home/asyraf/projects/vault \
  --credentials-source /home/asyraf/projects/arch-credentials
```

This is a maintainer fixture invocation, not an operator recovery instruction.
The CI job named `fixture-syntax` parses the runner and checks its CLI only.
Native integration proof requires the two private source checkouts and is
recorded separately in CURRENT_STATE; syntax CI is never reported as native PASS.

## Five cases

1. Force an actual SQLite/file write after Vault's non-DB tar copy and before
   its online `.backup`. Native backup/restore and SQLite integrity succeed,
   while the DB's expected attachment digest differs from the restored file.
   The fixture rejects that pair before staging it for D1.
2. A disposable writer handles SIGTERM by completing its final DB/file update.
   The fixture waits for exit0 **before** invoking the native backup. Restore
   proves the DB/attachment pair. The keyring owner preserves its native dummy
   bytes and original encrypted recovery file, creates a new native age wrapper
   for the same synthetic unlock value, and supplies its file/hash manifest.
   Those owner outputs roundtrip through D1 create/inspect/promote. Independent
   fixture extraction then invokes the same Vault restore owner again and
   verifies the pair. There is no second SQL restore implementation.
3. Keyring changes, additions and removals during encryption each trigger the
   existing BUSY guard before publication. Prior exported bytes and the previous
   copied staging set remain exact.
4. An interrupted keyring output write triggers the existing exporter rollback
   and preserves its previous complete set.
5. A failing age producer writes partial bytes then exits unsuccessfully. The
   native Vault owner removes its temporary output and preserves the earlier
   encrypted backup. Each backup invocation also checks stage/partial cleanup.

## Instrumentation and limits

Vault's two hardcoded `/run` paths (lock and temporary stage) are redirected in
a temporary copy of the pinned shell script. Each substitution must match
exactly once. The native capture, validation, EXIT cleanup and publication code
is otherwise unchanged. A temporary SQLite CLI shim schedules the race only
in case1; a failing age shim is used only in case5. Other provider calls use
the actual native binaries.

For keyring, TTY eligibility and the `systemd-creds` unlock response are fixture
substitutions. Native age wrapping, inventory checks, manifest, atomic private
writer and rollback remain the owner's code. Files carry the required native
header plus synthetic encrypted bytes; this does not prove real Secret Service
items, TPM unsealing, or password/native-file correspondence.

The process writer demonstrates a barrier requirement and a sufficient fixture
condition. It does **not** establish Vaultwarden's graceful shutdown behavior,
exclusive service/container ownership, stop/restart recovery, or exclusion of
other production writers. Docker API access was unavailable in the execution
sandbox. No live Vault or keyring is accessed or stopped by the fixture.

The dependent native service barrier has a separate contract and disposable
proof in [docs40](40-vault-native-snapshot-barrier.md); it does not widen this
earlier process fixture's claims. Keep the native backup/restore lifecycle and
keyring guards. D1 remains an envelope only; D2 fixture PASS does not certify
production staging, opening-key recovery, device receipts/transfer, consumer E,
sole-guide F or the blank-VM G reconstruction. Follow CURRENT_STATE for the next
integration boundary and exact-source accepted evidence.
