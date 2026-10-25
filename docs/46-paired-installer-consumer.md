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

The new native seam has six cases, using synthetic owner code/data with real
age/Git, private materialization, corruption/selection rejection, drift refusal,
relocation and interrupted/cold staging. Its inherited accepted owner cases are
not repeated. Vault archive adaptation adds three source cases and two private
native-owner bridge cases. The private start adapter adds five focused cases.
Installer regression fixtures now provide native expected password status and
cover both password-enabled and locked Root, including mismatching actual state.

This is a maintainer contract. The sole operator guide remains the private
credentials README. `CONNECTED` is wiring proof, never a workstation certificate.
First-boot LUKS input and final TPM enrollment remain distinct from automatic
paired-kit opening. Any change to that native boot boundary needs explicit
implementation/proof before the new generated disk input can be called a fully
automatic boot path. Main PC disk/accounts and the primary Phone are not test
targets for installer mutation. Hosted Actions remain held per the quota policy.
