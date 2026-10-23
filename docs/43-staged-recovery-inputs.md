# Explicit staged input owners — D2

Maintainer contract; the private credentials README remains the sole operator
guide. No new production export instruction, runtime pin or target apply is
introduced. `staged_inputs.py` seals already prepared private files outside Git;
it does not discover or copy live sources. Native application/database owners
must complete consistent snapshots before their files are staged.

## Receipt and selection

For each selected `credentials`, `recovery` or `projects` directory, require a
current-user private root, regular files/directories, canonical paths and the
exact owner file set. Reject symlinks, Git outputs, existing manifests and file
changes during native validation. Publish `manifest.json` exclusively after
validation and fsync. It contains exactly schema1, owner, selected credentials
revision and relative-file SHA256 mapping. Its returned SHA256 becomes the
caller's independent selection for the existing assembly interface in docs41.
These hashes identify selected bytes; they do not authenticate an untrusted
revision or prove native item usability. A later file change invalidates the
receipt and cannot be packaged by assembly.

Assembly copies the selected owner tree privately, validates that copy with
the expected receipt hashes, and passes those same bytes to D1. The context's
required owners remain authoritative; an absent receipt/owner fails. Receipt
publication never promotes a candidate or changes a previous package.

## Native boundaries

- `credentials`: exactly `inputs/credentials.json` and
  `inputs/vault/identity.txt`. Reject duplicate JSON keys, then execute the
  existing private `start.check` from the separately selected credentials Git
  revision. Load only `start`, `installer_source.py`, `recovery_inputs.py` and
  `keyring_inputs.py` code objects into a disposable directory. Working-tree
  edits and real input files from that checkout are not read. The checker
  validates required fields and uses native `age-keygen -y` on the staged inner
  identity; its output is captured and withheld. This is trusted selected-code
  execution, not a sandbox for arbitrary incoming revisions. No provider login
  or validation of real account access is implied. The outer package-opening
  key/passphrase remains separate and must never be captured inside its own
  only recovery package.
- `recovery`: exactly `inputs/recovery.json` plus its selected file artifacts.
  Reuse native SSH/rclone mapping, SSH format inspection and My Drive binding
  validation. File sources stay under `inputs/recovery`. Selected Vault notes
  require both Vault and credentials owners; only their mapping/dependency is
  validated here. Native post-restore access owns note retrieval and usability.
  No network/provider client runs during this validation. Format inspection
  does not prove the intended SSH fingerprint, remote access or token validity.
- `projects`: exactly `inputs/projects.json` and each mapped private artifact
  under `files/<destination>`. Reuse `project_inputs.compile_inputs`, including
  explicit `selection_complete: true`, approved source repositories, unique
  project identities/destinations and destination containment. Missing/empty
  files, extras, duplicate JSON and control characters fail. Deliberately empty
  completed selection is valid; an unset choice never becomes empty implicitly.
  The existing source mapping describes restore intent; packaging already
  staged bytes adds no new raw file to either source repository. No live
  database consistency, remote revision availability or undeclared project
  state is inferred from source cloning or this file inventory.

## Proof and limitations

`tests/native-recovery-inputs.py` adds ten completeness/failure cases using
disposable keys/data. Its all-five-owner case assembles/encrypts/decrypts through
D1 and checks owner coverage and project bytes. Cases exercise missing native
inputs, pinned Git object selection, incomplete versus intentional empty
projects, missing/extra files, rclone format/Vault dependencies, receipt/hash
binding, exclusive publication, Git/links, in-flight changes and malformed JSON
or mappings. Public CI explicitly uses a tiny private-check provider stub;
native age/SSH/Git/tar still run. It does not publish private code or inputs.

The optional local `--credentials-source` runs those same new cases against
the pinned actual private checker recorded in CURRENT_STATE. That separate
proof covers its required-field/age format seam with dummy data, not real
credentials, accounts, data or devices. Existing native Vault/keyring proofs
remain bounded as recorded in docs40/41. No accepted Docker/phone/Drive suite
is repeated without a changed dependency or new integration requirement.

Production inventory/enrollment, complete mutable-state selection, recoverable
outer opening material, phone publication/receipts and native restore acceptance
remain prerequisites for consumer integration and the sole-guide blank-VM test.
