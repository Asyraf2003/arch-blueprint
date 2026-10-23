# Native Vault service barrier — D2

This is a maintainer contract. The private credentials README remains the sole
operator guide. Operational source/proof/publication and next work belong in
CURRENT_STATE.md. No new operator command or runtime pin is introduced here.

The private Vault owner adds opt-in `scripts/snapshot.py` around its existing
`scripts/backup.sh`. Its implementation, recovery contract and limitations are
in Vault `docs/SNAPSHOT.md`. Blueprint does not introduce a second database
capture/restore owner. Existing timer/bootstrap/installer paths remain unwired;
publishing the adapter is not authorization to stop the live Vault or export it.

## Barrier prerequisites

The caller explicitly enrolls the exact native service as the sole data writer.
Docker inventories cannot establish the absence of host/application writers or
concurrent root administration. Do not claim exclusivity from a Compose label
alone. The adapter requires the full container ID, repository digest-pinned
image reference, Compose project/service/working-directory labels and exact
writable `/data` bind source. It refuses overlapping writable container mounts,
auto-remove, unsupported restart policy and paused/restarting state.

An exclusive data-path flock covers capture and recovery, including callers
using a different state directory. Its ownership is inherited by native backup
descendants so an interrupted parent cannot enable recovery/restart during
ongoing capture. Reboot and competing administration are outside this contract.

## Native capture and complete output

A running owner receives explicit SIGTERM through Docker stop. The adapter
requires exited0 without OOM, unchanged identity/configuration and the original
start timestamp before capture. It rechecks the stopped lifecycle, competing
mounts, data inventory and source/public-recipient hashes after native backup.
Forced termination is a failed barrier even if Docker stop returns success.
[Docker stop behavior](https://docs.docker.com/reference/cli/docker/container/stop/)
explains why the process exit and identity are checked separately.

The data inventory includes main SQLite, nonempty WAL and native non-DB files;
links/special files are refused. SQLite readonly opening can create empty WAL
and transient shared-memory files on a closed WAL-mode DB, so only those
transient artifacts are excluded. The initial native run caught this boundary;
a local native discriminator and dedicated cases established the correction.
No nonempty recovery frames are excluded.

Native backup gains explicit output/runtime/lock overrides while retaining its
existing defaults. Each invocation captures into a private random generation
outside Git; it does not call the backup push owner. Only after ciphertext fsync
and same-instance resume proof does `vault/snapshot.json` certify that output.
A previously stopped owner stays stopped. A previously running one must pass
its supplied native health check after restart. Vaultwarden's
[native health check](https://github.com/dani-garcia/vaultwarden/blob/main/docker/healthcheck.sh)
owns its normal configured health endpoint behavior.

The receipt records generation/context, image identity, stopped timestamp,
archive/hash, source-code hashes and resume result. It is an owner staging
receipt; D1 still owns outer-envelope validation/promotion. It is not proof of
real accounts/items, package completeness, device transfer or workstation GREEN.

## Failure and independent proof

Failures attempt only the owned resume, discard incomplete output and retain
earlier complete generations. If restart, health, Docker availability or owner
identity cannot be established, retain the journal and refuse new capture.
Explicit native recovery reuses the original context and never promotes an
interrupted capture. Lost start replies do not trigger a second start. No
watchdog, auto-recovery service, latest-pointer owner or pruning is added.

The dedicated hosted CI runs seven cases against the repository's exact pinned
Vaultwarden image with generated age identities and dummy files/database:

- actual stop → native backup → health-checked restart → native restore with a
  matching dummy DB/attachment digest pair and Vaultwarden-created schema;
- age failure preserves prior complete output and resumes the same service;
- actual SIGKILL is rejected, then the same instance resumes;
- a lost real start reply preserves the service without certifying capture;
- a service stopped on entry remains stopped;
- a second container's overlapping writable mount is refused before stop;
- SIGKILL of the adapter while its SQLite child retains the barrier blocks
  premature recovery, then explicit recovery resumes after the child exits.

Unit/decision faults and owner regressions are separate from these native cases.
CI fixture containers/temp files are owned and cleaned up; live inputs, host
Vault, phones, real keys and the reconstruction VM do not participate. The new
receipt still needs integration with immutable keyring/native owner staging and
D1 expected context; real enrollment/capture and opening/transfer proof remain
separate gates before consumers, sole guide and the blank-VM reconstruction.
