# Selected native owner package assembly — D2

Maintainer contract. The private credentials README remains the sole operator
guide. This slice introduces no operator export instruction or runtime pin.
`recovery_staging.py` validates selected owner outputs and hands a private
copy to the existing D1 envelope producer. It does not capture, restore,
promote, transfer or activate any service. The credentials checker reads the
explicitly staged inner Vault age identity; the outer package opener is separate.

## Inputs and selection

Supply a private staging root outside Git with exactly the selected owner
directories. Its owner must be the current effective user and its mode must
exclude group/other access. Files and directories are the only supported types;
links, pipes/devices and path escapes fail. The output candidate must also be
outside Git, outside staging and absent. Native Git determines whether a path
belongs to a real worktree or Git directory, including gitfile/worktree cases.
Sandbox placeholder `.git` directories alone do not establish a repository.

Supply the separately selected D1 context (three full revisions, feature list
and required owners) and an independent `expected-owners` JSON mapping:

```json
{"vault": "<selected snapshot.json SHA256>", "keyring": "<selected manifest.json SHA256>"}
```

These hashes identify the owner generations selected by the caller; the adapter
never adopts expectations from incoming payload automatically. They are not
signatures or evidence of item usability. Their trusted selection belongs to
the caller/owner integration; using a received receipt as its own independent
approval is invalid. This interface contains no auto-discovery or latest choice.

All five declared owners are supported: `vault`, `keyring`, `credentials`,
`recovery` and `projects`. Missing owners, extra owners and missing/extra
expectations fail. Do not reduce real owner requirements to make a fixture pass.
The remaining three input contracts and their native-check limits are in
[staged input owners](43-staged-recovery-inputs.md). All-owner format validation
alone does not establish production completeness or a working workstation.

## Native guards and immutable copy

The adapter takes inventory and file hashes, copies the explicit tree into a
private temporary directory, then checks original inventory/hashes for changes
during the copy. It validates the copied artifacts and packages that same copy.
Later changes to the original cannot replace the validated bytes. This is not
another live snapshot barrier; producers must finish native capture first.
Temporary plaintext is removed after success/failure; D1 exclusively publishes
only the encrypted candidate. D1 owns later inspect/promote and preserves prior
complete generations under its existing contract.

Vault must contain exactly the native `snapshot.json` and its named encrypted
archive. Validate the receipt schema, generation, container/data/repo/recipient
context, image identity, stopped timestamp, allowed resume result, archive name
and ciphertext hash. Read only the three native code objects from the explicitly
provided Vault checkout at the D1 context's Vault revision; receipt code hashes
and Compose image reference must match those objects. Working-tree edits cannot
change that revision. The adapter does not execute that code or decrypt Vault.
Native `restore.py` remains responsible for archive/SQLite and item recovery.

Keyring must contain its native manifest, encrypted files and wrapped recovery
value, optionally the original encrypted recovery copy. Validate the exact
native manifest schema, canonical paths, hashes, recovery header and the exact
file set. `keyring.staged(folder)` reuses the existing consumer's validation;
`keyring.inputs(private)` delegates to it with its previous path. The exporter
and its BUSY/rollback guard are unchanged. The adapter does not prove the native
encrypted bytes correspond to real items or to the wrapped unlock value; those
claims require the native provider and later acceptance.

Vault's manifest hashes cover its native code, while the keyring manifest has
no producer-code hash/revision field. Do not infer exporter provenance beyond
the separately selected credentials revision and accepted owner proof. D1 binds
the selected revisions plus copied file hashes; it does not invent missing
native provenance or authenticate arbitrary owner receipts.

## Proof scope

`tests/native-recovery-assembly.py` has12 native age/tar assembly/failure cases:
two-device roundtrip; selected receipt/hash and revision binding; malformed
Vault context/resume/layout; keyring hash/file/layout defects; duplicate JSON
and path escape; missing owner expectations; Git/privacy/type/output guards;
concurrent copy change; stable validated copy after later source changes;
failure preserving the previous promoted package then retry; and bounded CLI
output. Its Vault receipts and code repository are deliberately synthetic.
Dedicated CI exercises this public fixture and syntax only for the next runner.

`tests/native-owner-assembly-integration.py` is one separate local seam proof
with two explicit private **code-only** checkouts. It reads pinned Git objects
for Vault PR5's source and the accepted keyring exporter/atomic sink, creates
dummy data/keys, runs the actual snapshot emitter + native backup, invokes the
actual keyring exporter, and passes their actual outputs to assembly/D1. The
outer bytes then go through the same Vault native restore; dummy DB/attachment
and wrapped unlock bytes are checked. Provider substitutions are explicit:
already-stopped dummy Docker inventory and synthetic keyring unlock/TTY.
No Docker mutation, real service, TPM, Secret Service items or phone participates.

The current runner pins the external keyring stage adapter: its output is
created directly in the disposable assembly tree, while a separately supplied
generated identity stays at source. No `inputs/` tree is created in its private
source root. The stage adapter returns the manifest hash used as the independent
owner selection. The keyring adapter's local/native contract also proves Git,
symlink and existing-output refusal, BUSY preservation and interrupted-output
cleanup. It exposes no production export CLI yet; legacy inputs remain intact.

The local seam does not rerun the accepted seven-case Docker barrier suite or
the previous five-case process/BUSY fixture. Reuse their exact-source proof.
Native public CI PASS and private-code local PASS are separate records in
CURRENT_STATE. No private reader credential/code/input is added to public CI.

Further integration must preserve native owner receipts/guards and explicitly
select every real required input, with output outside Git. Production enrollment,
opening-key recovery and phone receipts/transfer remain prerequisites for the
installer consumer, sole guide and the blank-VM reconstruction.
