# Native outer opening identity — D2

Maintainer contract. The private credentials README remains the sole operator
guide; runtime source pin and installer consumers are unchanged by this slice.

`recovery_opening.py` enrolls a dedicated **outer** age identity, independent of
the native Vault/keyring identities carried by the kit. Native `age-keygen`
generates it; native `age --passphrase` encrypts it using the operator's separate
recovery passphrase. Native age reads that passphrase from the local terminal.
The wrapper takes no passphrase argument or environment variable, and never
records one. It does not generate/rotate or inspect an existing Vault key.

Raw newly generated identity bytes pass through captured memory/stdin pipes
only. They are never written to a plaintext identity file, stdout or a log.
Native age owns the cryptography and encrypted-identity decoding. Ordinary
process-memory handling is not a guarantee of locked RAM or secure erasure.

## Enrollment and opening

An explicit new output directory outside Git is required. Reserve it
exclusively as0700; reject an existing path or symlink. Native age prompts for
the recovery passphrase/confirmation. Before publication, remove the raw bytes
from the wrapper's active scope and prove native opening with a fresh random
challenge encrypted to the derived public recipient. The challenge is opened
using the **encrypted** identity through native `age --decrypt -i`; no decrypted
identity export is involved. The operator must successfully unlock locally.

Publish only three0600 files, with manifest last and fsync:

- `identity.age`: native passphrase-encrypted opening identity;
- `recipient.txt`: public recipient, usable for creating future kits without
  entering the opening passphrase;
- `manifest.json`: schema1, fixed outer-opening purpose, public recipient and
  hashes of those two files.

Ordinary error/interrupt cleanup removes only the output inode reserved by this
enrollment. A concurrently replaced path is preserved. Existing enrollments
are never overwritten, adopted, rotated or deleted. A killed process can leave
an incomplete private directory/temporary ciphertext; absent/invalid manifest
never becomes a usable enrollment. No raw opening-key file can be left by that
kill. A new explicit output is required rather than blind overwrite/retry.

Consumers require the independently selected manifest SHA256. Check exact
layout, regular files, private owner/modes, purpose, hashes, recipient binding
and native scrypt envelope header. A hash from an incoming manifest is not its
own independent approval; this receipt is not a signature or authentication of
an arbitrary sender. `recipient` performs these checks without unlocking.
`verify` adds native challenge opening and repeats the file checks afterward,
so in-flight changes cannot be reported as verified.

The bundle is a prerequisite available **beside**, outside and before its
encrypted recovery kit on each recovery source. Its only copy must never be
inside the kit it opens. Keep the selected receipt/hash through the existing
trusted owner/transport boundary. The passphrase remains the fourth emergency
anchor; Google login/backup codes do not decrypt it. Loss of both devices still
requires an explicitly chosen surviving ciphertext/bundle copy; this adapter
does not select/upload an emergency location or claim that scenario works.

D1 can use `identity.age` directly as its existing `--identity` input; it owns
the final age-exit/tar/hash/context/promotion checks. This slice changes neither
the envelope format nor those accepted functions. Receiver native verification
is required before claiming opening on another platform. No plaintext identity
installation, service, timer, phone state, transfer or real export is activated.

## Proof

`tests/native-recovery-opening.py` runs nine disposable cases with native
age/Git and a native pseudo-terminal. Dummy passphrases are generated in memory
and sent only after terminal echo is disabled; transcripts are withheld and
checked for accidental private-key/passphrase output. Cases cover:

- encrypted identity directly through existing D1 promotion;
- copied-bundle native verification/public-recipient lookup;
- wrong passphrase preserving the existing capsule;
- independent selection and changed recipient/ciphertext rejection;
- existing/Git/symlink/privacy guards;
- unattended enrollment refusal before reserving output;
- native confirmation/unlock failures cleaning only new enrollment;
- replaced output preservation;
- changes during opening refusing verification.

Cleanup replacement and in-flight mutation cases use explicit fault injection;
cryptographic enrollment/opening/confirmation failures use native age. These
are dummy Linux proofs, separate from real passphrase custody or POCO opening.
Reuse accepted D1/USB/native-owner suites; this new seam justifies its dedicated
native CI, not repetitions of unrelated accepted tests. Full production kit,
hardware access and workstation recovery remain independently unproven.
