# Vaultwarden through Tailscale

The operator clarified8November2026 that this local Zenbook server is accessed
through **Tailscale**. This supersedes the temporary localhost/Caddy HTTPS adapter.

```text
Bitwarden client / browser on an authorized Tailscale device
  → HTTPS https://<actual-node>.<tailnet>.ts.net
  → native Tailscale Serve443
  → http://127.0.0.1:8222
  → Docker Vaultwarden / restored ~/projects/infrastructure/vaultwarden/data
```

Arch/pacman owns `tailscale`; systemd owns `tailscaled.service`; Tailscale owns
node authentication, tailnet access and automatic HTTPS certificates; Docker
Compose owns the vault container and data volume. No public Funnel is configured.

## Setup and access

Run as the operator, without a leading sudo:

```bash
python3 scripts/setup-vaultwarden-tailscale.py
```

This installs the missing native package from existing Arch databases, enables
the daemon, and opens the normal Tailscale login when needed. Use the existing
Tailscale account. Follow any native HTTPS/Serve consent URL. The script derives
the actual server DNS name from `tailscale status --json`; it does not guess a
tailnet name or reuse an old machine identity. Existing Serve/Funnel routes that
do not exactly match this private proxy stop setup for review.

The script reports `SERVER_URL` after normal HTTPS `/alive` succeeds. Use that
URL in the browser or choose **Self-hosted** in a Bitwarden client and set it as
the server URL. The client device must be connected to the authorized tailnet.
Recovery of the old vault is the separate native restore step below. An empty
new account/server is not evidence of data recovery.

The derived domain is stored privately at
`~/.config/arch-blueprint/vaultwarden/tailscale.env`, mode0600, and supplied to
Compose as `VAULTWARDEN_DOMAIN`. Real tailnet names, node state, credentials and
vault contents stay outside Git. `tailscale serve --bg --https=443` persists in
the native daemon and is expected to resume after daemon restart/reboot, per
[Tailscale's CLI documentation](https://tailscale.com/docs/reference/tailscale-cli/serve).
Actual reboot proof remains separate.

## Restore the existing vault

For this workstation, the selected GitHub snapshot is7November2026, from the
private credentials repository's packaged Vault owner. Its encrypted SHA256 is
`6c22379e7031fa299bccc37f71f2c97f6ff6f9c40db99d469fadfc23ab3554ec`.
The native restore/client implementation comes from `Asyraf2003/vault` at
`173e218468b7bcb7ceacd3496e656b1f66cef6ca`; existing private inputs are used locally.

```bash
bash scripts/prepare-vaultwarden-restore.sh
python3 scripts/activate-restored-vaultwarden.py
```

Preparation clones the two private sources using native GitHub authentication,
verifies the selected ciphertext hash, and delegates age/archive/SQLite recovery
to the existing native owner. It restores to `~/projects/infrastructure/vaultwarden/data` before changing
the running server. Activation binds that restored directory and selects the
archive's observed server image digest through private runtime fields. The
previous `arch-vaultwarden_data` volume remains available for rollback. Runtime
selection survives Tailscale setup retries.

The native Bitwarden CLI then authenticates the old account, syncs and observes
old items without printing their values; its isolated cache is locked afterward.
Native proof8November: archive/SQLite PASS,1 old account,153 encrypted database
records, active HTTPS PASS, and151 items observed by the authenticated client.
`VAULT_RESTORE_CUTOVER=PASS`; original empty volume retained. Old account/master
inputs and age identity never enter this Blueprint repository or output.

Log out of any fresh empty browser/client session, then log into the original
restored account at SERVER_URL. Do not register another empty account to recover
old entries. `scripts/finish-mypc-vaultwarden.sh` includes these restore stages
in reconstruction. Existing SSH/boot recovery remains separately scoped.

## Ordinary operation

Registration remains closed for the restored server. Only when explicitly
creating an additional/new account:

```bash
bash desired/host/zenbook/vaultwarden/manage.sh signup
```

Create the account at the reported Tailscale URL with your own master password,
then close registration:

```bash
bash desired/host/zenbook/vaultwarden/manage.sh up
bash desired/host/zenbook/vaultwarden/manage.sh verify
```

Other actions are `status`, `stop` and `backup`. `backup` uses Vaultwarden's
SQLite online-backup command in its volume. Full recovery also needs attachments,
sends and keys; see [upstream backup instructions](https://github.com/dani-garcia/vaultwarden/wiki/Backing-up-your-vault).
Keep live vault data outside MYPC's two-way synchronization. Existing external
Bitwarden recovery access remains independently recoverable.

## Encrypted backup when data changes

The operator selected **changes only** on9November2026, replacing a daily timer:

```bash
bash scripts/setup-vaultwarden-backup.sh
```

Native `vaultwarden-backup.path` watches the database and its SQLite WAL.
Its child `vaultwarden-backup-check.timer` checks the existing worker every120s
after it becomes inactive. Native path watches are not recursive: a nested
attachment or Send edit can leave the watched parent directory unchanged.
The worker's recursive metadata fingerprint detects those edits and key changes;
an unchanged check creates no archive or commit. The timer is wanted by and
PartOf the path, so the existing PC-mode switch controls both without a new
daily-backup policy. Path events remain the normal trigger. Fallback detection
can take120s plus the existing120s batch and transfer time; it is not instant.
The worker batches changes for120seconds, then reuses the reviewed native
`~/projects/vault/scripts/backup.sh` to take a consistent online SQLite snapshot,
include attachments/keys, verify integrity and encrypt with age. Plaintext
staging is private under `/run` and is removed by the native script. Only
`backups/vaultwarden-*.tar.gz.age` is eligible for the native push to the private
`Asyraf2003/vault` repository. Private repository visibility is verified first.
The public encryption recipient is derived locally from the retained identity;
the private identity is never included in the new Git payload.

The worker records successful publication privately and skips an unchanged
vault. Changes during upload get another batch. Failed uploads preserve the
ciphertext and retry after120seconds, without generating another archive for
each network failure. Watcher startup also checks for changes missed while off.
There is no unconditional calendar backup. `tailscaled`/Docker run at boot; this backup path
is enabled at boot in the daily `ai` mode. Existing `pc ai off` disables the path
and stops its pending automatic job; `pc ai` enables it. A manual backup remains:

```bash
sudo systemctl start vaultwarden-backup.service
sudo journalctl -u vaultwarden-backup.service -n 30 --no-pager
```

Inspect the native owner without displaying vault contents:

```bash
systemctl is-active vaultwarden-backup.path vaultwarden-backup-check.timer
systemctl show vaultwarden-backup.service -p ActiveState -p Result
```

The existing backup owner includes sends and signing keys along with attachments;
its SQLite snapshot excludes the live WAL/SHM files. Exercise encryption,
committed WAL recovery, complete file restore and failed-encryption retention
using only disposable synthetic data:

```bash
python3 tests/native-vaultwarden-backup.py --vault-repo "$HOME/projects/vault"
```

Use the existing native `scripts/restore.py` from the vault repository for a
reviewed real restore, with the server stopped and an independent age identity.
Keep the existing data/last backup for rollback. This fixture never restores over
the running vault or reads its database, keys or age identity.

The encrypted native backup history may advance beyond the reviewed source pin;
restore preparation retains such data-only descendants and refuses tracked
source edits. It never resets a newer backup commit back to the original pin.

## Migration and recovery

The earlier localhost Caddy/Vaultwarden service was proven Healthy with trusted
HTTPS, but it did not supply the intended Tailscale access. Setup stops only the
known `arch-vaultwarden-caddy-1` from this same Compose project, then replaces
the listener with the loopback backend. Compose removes the obsolete container;
its CA/config volumes and the vault data volume are retained. Unrelated Docker
projects and Serve routes are not taken over.

Previous localhost configuration is privately retained at
`~/.local/state/arch-blueprint/vaultwarden-before-tailscale/` with compose,
Caddyfile and helper. For a reviewed rollback, stop the managed Serve443 route,
stop the current vault container, and run Compose from that snapshot. Preserve
all data volumes. Setup also retains its preexisting Serve config and runtime
environment in `~/.local/state/arch-blueprint/vaultwarden-tailscale/before-*`.
Retiring the earlier unused local CA trust is a separate bounded cleanup; the
Tailscale path uses its publicly trusted certificate and needs no local CA import.

## Proof

Seven isolated tests cover native DNS selection, missing login, exact Serve
ownership, foreign routes/ports, public-Funnel refusal and restored selection
preservation on retry. Compose asserts one
vault service, loopback-only8222, existing persistent data and closed registration.
Seven real-rclone and three Xauth recovery tests remain separately proven for
their unchanged boundaries. Native8November proof: tailscale1.104.5-1 installed
with package signature/hooks PASS, daemon enabled, operator login Success,
existing data volume preserved, obsolete Caddy removed, backend Healthy/PASS,
background private Serve443 and normal HTTPS /alive PASS. Setup returned
VAULTWARDEN_TAILSCALE=PASS and stored the real SERVER_URL privately.
Old-account login/readback is now independently proven by the native client
as described above. Browser/another-device usability and actual reboot remain
separate observations.

Change-backup proof9November: three isolated tests pass for outage retry using
the existing ciphertext, edits during publication, and unchanged/cache/SHM
suppression. Native path startup created an encrypted snapshot; its initial
shallow-history push failure retried the same archive after ancestry recovery.
GitHub main readback matched the published backup commit. A real WAL metadata
write then triggered a second automatic encrypted push after120seconds.
Decryption/archive/SQLite recovery proof returned1 user and153 encrypted records,
with attachments and the server key included, without displaying contents.
Native path stop/restart also stopped the worker and skipped an unchanged vault.
