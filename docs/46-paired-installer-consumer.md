# Paired recovery input consumer

The existing private `./start` selects the pinned public installer and its
`paired_recovery_connected` capability. With committed `inputs/android-pair.json`,
the installer consumes that independently selected complete five-owner kit.
`check` and `plan` only use an already available local kit; installation modes
may call the same authenticated Phone job to recover missing local material.
A partial Phone job is refused even if its ciphertext arrived.

Native age must finish successfully before tar parsing or plaintext publication.
Context, owner receipts, revision-bound native owner code and every artifact
hash are checked before materialized input becomes usable. The plaintext view
is 0700/0600 outside Git. Code and legacy intent remain separate native Git
checkouts. Producer context revisions remain snapshot provenance; the selected
consumer runtime/private revisions are recorded separately.

ISO staging and installed-user handoff carry this exact immutable view, its
selected code and separately stored routine/emergency opening material. Cold
resume validates the original staged view rather than accepting changed input.
An interrupted opening handoff can retry without replacing the input snapshot.
Explicit user directory parents get the recorded ownership. TPM, foundation,
project selection and existing feature owners receive the private view path.
The project phase does not fast-forward code behind the immutable kit selection.

The packaged Vault ciphertext is copied into its owner's private state outside
Git, selected by `source.json` and passed to the same native Vault restore.
An existing restore retains its exact source path/hash after remote or private
input advances. Legacy Git-backup selection is preserved when no package source
is selected. Native service/item restoration is still a target acceptance task.

Local proof commands:

```sh
python3 -B tests/native-recovery-consumer.py
python3 -B -m unittest discover -s tests -p 'test_installer*.py'
```

The new native seam has twelve cases, using synthetic owner code/data with real
age/Git, private materialization, corruption/selection rejection, drift refusal,
relocation and interrupted/cold staging. Its inherited accepted owner cases are
not repeated. Vault archive adaptation adds three source cases and two private
native-owner bridge cases. The private start adapter adds five focused cases.
Hard-exit fixtures cover power loss during opening staging and a partial key
copy: complete trees publish through native exclusive rename, files publish only
after flush/fsync, and fixed-layout bundles never acquire partial scratch names.
The private Git revision is resolved during ISO input preflight from the validated
view, before disk writes; the data tree is never queried as a Git checkout.
Runtime handoff likewise publishes a complete committed clone atomically.

The native SFTP suite has seven cases. Its new cold-resume case retains packetA,
advances Phone current to packetB, and fetches/validates pinnedA without changing
Phone current. The expected hash is separately passed by the authorized client;
pull verifies retained data, while push owns promotion. The Phone disk-key reader
can use this selected retained packet independently of the latest kit pointer.
The private bootstrap has two additional native-TTY display guards (seven new
adapter cases total). The Phone receives a versioned public reader plus the
authenticated caller's independent kit selection. Its explicit `boot-key.py`
opens the native age packet and displays ONLY the target disk opening input on
the owner's /dev/tty. Captured/non-TTY invocation refuses before reading the kit;
changed reader code or kit selection refuses. No key is placed in public code,
HTTP, Git, stdout, or provider diagnostics. A synthetic real-PTY case covers
display, no-input opening, code-drift refusal and scratch cleanup.

Installer regression fixtures now provide native expected password status and
cover both password-enabled and locked Root, including mismatching actual state.

This is a maintainer contract. The sole operator guide remains the private
credentials README. `CONNECTED` is wiring proof, never a workstation certificate.
First-boot LUKS input and final TPM enrollment remain distinct from automatic
paired-kit opening. The sole guide must cover obtaining the already generated
disk input locally (private `./start boot-key`, or the Phone's offline reader)
and entering it on the native first-boot prompt. No new password is chosen.
This preserves the existing postboot PCR7 TPM enrollment; it does not claim
automatic first disk boot. Main PC disk/accounts and the primary Phone are not test
targets for installer mutation. Hosted Actions remain held per the quota policy.
