# Recovery package envelope — D1

This is the implementation contract for maintainers. The private credentials
README remains the sole operator guide. D1 introduces no operator recovery or
export command in that guide and does not change its runtime Blueprint pin.
The operational checkpoint and publication evidence live in CURRENT_STATE.md.

## Boundary

`scripts/installer/recovery_kit.py` wraps explicitly staged native owner outputs
with native tar + age. It neither captures live application state nor restores
it. It is not another installer, database backup owner, daemon or reconciler.
Python3.11+ and native `age` are required; tests also use `age-keygen`.

Staging is a separate immutable directory outside Git. Its only top-level
directories may be `credentials`, `recovery`, `keyring`, `vault`, and `projects`.
They contain regular files/directories, never symlinks, devices or pipes. The
candidate must be outside staging. Inventory and per-file before/after checks
refuse ordinary concurrent changes; they do not replace each native owner's
snapshot barrier. There is no automatic traversal of home or the three Drive
folders.

| Owner | Expected staged output; native lifecycle retained |
| --- | --- |
| credentials | Explicit bootstrap/private input exports; no new raw Git input |
| recovery | Selected SSH/rclone inputs and opening material for older data |
| keyring | Existing native encrypted files, wrapped unlock material and owner manifest |
| vault | Completed native encrypted Vault backup and its provenance; existing Vault restore validates its own contents |
| projects | Explicitly selected nonregenerable project state and recovery mapping |

These are namespaces, not readiness receipts. One file named `vault/...` does
not prove a usable Vault backup. Missing project choices are not interpreted as
an intentional empty selection. D1 tests use generated dummy data in all five.

## Envelope and expected context

The binary age ciphertext decrypts to an uncompressed tar containing exactly:

- `manifest.json`: schema1, random32-hex `kit_id`, UTC `created_at`, context and
  file records; at most1MiB, duplicate JSON keys refused.
- `payload/<owner>/<relative path>`: regular file bytes recorded by owner,
  byte length and SHA256. Paths must be canonical relative names without
  traversal. Unlisted/duplicate entries, links and other entry types are refused.

Context has exactly three fields:

- `revisions`: full40-hex Git commits for `blueprint`, `credentials`, and `vault`.
- `features`: explicit unique feature names.
- `required_owners`: explicit nonempty unique owner names, each with file records.

Create, inspect and promote require context JSON supplied by the caller.
Inspect/promote compare the embedded context to the separately expected one;
owner and feature ordering does not matter. A syntactically valid SHA is not
proof that the commit exists or that an application supports it. Consumer E
must derive the expected revisions/features/owner requirements from the selected
intent and native adapters, rather than adopting the incoming manifest blindly.

Create uses explicit public age recipients; two generated device identities
are exercised by the fixture. Package-opening identities are supplied by path
at inspect/promote time, never emitted in status output. This slice does not
generate persistent device keys, enrollment, passphrase escrow or an off-device
copy. It must not create a circular dependency in which the only outer opening
key is inside the package it opens.

## Validation and publication

`create` writes a private temporary tar, encrypts it, fsyncs the ciphertext and
publishes the candidate with an exclusive hard link. Existing candidates are
preserved. `KIT_CANDIDATE=CREATED` does not mean native contents are ready.

`inspect` copies the candidate privately, binds the ciphertext hash to those
copied bytes, and waits for the **final native age exit** before parsing tar.
It verifies exact archive layout, manifest context, file lengths and hashes.
`KIT_FORMAT=VALID` is only this format proof. No payload is extracted/applied.

`promote` locks an owned0700 store, refuses drift of the existing receipt/archive,
validates the candidate and verifies the final copied ciphertext against that
same proof hash. It exclusively installs `kit-<kit_id>.age`, then switches
`latest.json` by fsync + atomic rename. Its receipt has schema1, kit ID,
ciphertext filename and ciphertext SHA256. Archives/receipts are0600. Older
generations are retained; no pruning or timestamp-based automatic selection.

An error before the pointer switch preserves the prior pointer and archive.
A complete but unreferenced new archive after interruption is safe to retry.
An interruption at/after atomic rename can leave either complete generation
selected; consumers must read/validate the receipt, not infer failure from the
presence of a temporary file. Conflicting version bytes, changed candidates,
busy writers and current-store drift are refused without overwriting them.

No transfer is implicit. The accepted foreground SFTP provider may later copy
an encrypted candidate to a separate destination name; transfer completion is
not promotion. Production phone storage/receipts and consumers remain separate.

## Proof and next boundary

`python3 -B tests/native-recovery-kit.py` exercises14 native dummy cases:
two-identity/binary roundtrip, missing owner/revision, staged links/foreign tree,
existing/overlapping output, concurrent staging addition, wrong key and corrupt
final age chunk with a nonempty plaintext prefix, expected-context mismatch,
manifest defects, unsafe/unlisted tar members, interrupted switch/retry,
post-validation replacement, proof hash binding, version/lock/drift refusal,
and the CLI. The dedicated workflow installs native age; accepted USB/Linux
transport and Drive proofs are reused, not repeated by this slice.

Before real package publication, D must prove native owner staging and preserve
its guards. In particular, Vault's existing non-DB copy precedes its online
SQLite snapshot: SQLite integrity alone does not prove attachment/DB consistency.
Use an explicit native owner barrier/adapter and reuse its backup/restore path;
do not add a second SQL restore implementation here. Keyring's existing
consistency guard must remain. Actual exports, consumer E, sole-guide F and
fresh VM G are not proven by D1 format tests.
