# Domain 5 — Git repository boundaries and recovery decision

Status: ACCEPTED, 12 November 2026. Issue #381 CLOSED. **Evaluation only: no repository/data migration.**

## Evidence already in the existing system

| Repository | Current GitHub visibility | What it owns | Future visibility |
| --- | --- | --- | --- |
| `Asyraf2003/arch-blueprint` | PRIVATE | Canonical Arch intent, deployment code, workflow, tests, recovery/runbook documentation | Operator intends PUBLIC, but has **not** published or authorized a change yet |
| `Asyraf2003/vault` | PRIVATE | Vaultwarden backup/restore code and native age-encrypted ciphertext snapshots | Keep PRIVATE |
| `Asyraf2003/arch-credentials` | PRIVATE | Owner recovery guide, account/provider/private recovery inputs and previously retained age private identity | Keep PRIVATE |

GitHub metadata was verified under the intended owner account on 12 Nov 2026.
Repository roles are supported by their current README files and prior Domain
3/4 native evidence. Visibility is a live-account fact, not proof a repository
is safe for public release.

Separately, Domain 4 deployed and downloaded an independently verified
passphrase-protected kit from **Google My Drive**
`ArchBlueprintRecovery/v1/20261112T004757Z-7df34631ba1d`.
It contains the native encrypted Vaultwarden snapshot, a distinct
passphrase-encrypted copy of the age identity + original vault login, and an
independent restoration tool. The actual cloud upload, ciphertext readback,
and opening tests passed; the operator confirmed their four recovery items
are independently saved. It is **not** an unencrypted fourth repository and
is not inside any MYPC bisync folder. It is a **point-in-time** snapshot, not
a continuous replica.

## Decision: retain three Git repositories

1. **All into Blueprint and publish it: REJECT.** Archive ciphertext might
   remain cryptographically opaque by itself, but including private recovery
   inputs (including the age private identity) in a public Git repository
   defeats the secrecy boundary and potentially exposes encrypted vault data.
   Git history may persist after deleting files from the latest tree.
2. **All into one private repository: REJECT.** It defeats the operator's
   explicit future-public Blueprint goal, enlarges the blast radius of
   account/repo access, entangles different lifecycles, and introduces a data
   migration without a demonstrated recovery benefit.
3. **Keep Blueprint / vault / arch-credentials separate: ACCEPT.**
   Each has an existing tested owner and limited responsibility. The
   Google-first recovery kit breaks emergency Vaultwarden recovery's
   mandatory dependence on access to the two private Git repos, without
   changing their current state or authentication.

Distinct private repositories under **the same GitHub account** do not make
the Vaultwarden decryption key independently secure against account takeover.
The original age private identity is present in the private credentials
history; account access to both private repositories could yield ciphertext
and its opener. The independent encrypted Google kit improves emergency
**availability**, not retroactive confidentiality of previously stored raw
keys. Do not publish either private repository. Rotating keys and rewriting
secret-bearing Git history would require a separate approved migration that
retains the ability to open previous archives.

## Publication and ongoing recovery gates

- **Blueprint is still PRIVATE.** Making it public requires explicit
  operator authorization after auditing current files **and complete Git
  history**, including generated receipts, accidental credential strings,
  personal location/device metadata and cross-repository references. The
  public objective is not permission to flip visibility automatically.
- The old private `arch-credentials/README.md` may describe the
  HP/PC paired reconstruction path and say total loss cannot use Gmail
  alone. Domain4's newer **Google recovery kit** specifically proves
  encrypted archive availability and decryptability after Google access
  plus the independent passphrase. That does **not** prove full clean-PC
  reconstruction or authenticated service restore. Avoid silently treating
  either historical narrative as the entire current truth; reconcile the
  private guide before using it for an actual emergency.
- Domain4 encrypted kit is a snapshot from the enrollment time. Subsequent
  Vault changes are not automatically copied to that kit; Domain3's GitHub
  backup remains governed by PC mode. Any continuous Google publication
  requires a separate carefully reviewed policy and retry/retention design.
- The existing root/user rclone, TPM, SSH, seven MYPC pairs, Vaultwarden
  live database and private repo histories are **untouched by Domain5**.
  A personal Google OAuth client remains a separate provider-credential
  continuity task.
- Whole-system CURRENT boot/kernel GREEN and fresh-device complete restore
  remain different proof levels. Marking Domain5 *evaluated* does not
  imply either test passed.

**Final verdict:** keep the three repositories separate. No repository
consolidation is necessary for the five-domain recovery programme to close.
