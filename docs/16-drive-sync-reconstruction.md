# Drive Sync Reconstruction

Status: GREEN/CLOSED for reconstruction-shell ownership.

## Scope

This boundary owns the configuration shell required to reconstruct the existing encrypted Google Drive backup workflow on the Zenbook.

Canonical host-scoped payloads:

- `desired/host/zenbook/systemd/user/drive-sync.service`
  → `~/.config/systemd/user/drive-sync.service`
  → owner `asyraf:asyraf`, mode `0644`;
- `desired/host/zenbook/systemd/user/drive-sync.timer`
  → `~/.config/systemd/user/drive-sync.timer`
  → owner `asyraf:asyraf`, mode `0644`;
- `desired/host/zenbook/libexec/arch-drive-sync`
  → `/usr/local/libexec/arch-drive-sync`
  → owner `root:root`, mode `0755`;
- `desired/host/zenbook/sudoers/arch-drive-sync`
  → `/etc/sudoers.d/arch-drive-sync`
  → owner `root:root`, mode `0440`.

The canonical `ds` wrapper remains at `desired/host/zenbook/bin/ds` and controls the two user units.

## Reviewed Live Identities

Live bytes and modes were captured before promotion:

- `drive-sync.service`
  - sha256 `f09bba4ffbd747b85ec75af23626e1a310afb9f67cb0b0d8a04e743fb6c956cc`
  - mode `0644`;
- `drive-sync.timer`
  - sha256 `7247b6f30cf68d9392a400856c6a402eed38a037359817828e5b74e1064151b9`
  - mode `0644`;
- `/usr/local/libexec/arch-drive-sync`
  - sha256 `d5c42c3cb8fd9a999bdab66d3b95e5b6572f88bff980e8da0dc9b5bd75df0d50`
  - mode `0755`;
- `/etc/sudoers.d/arch-drive-sync`
  - sha256 `960311635b5dac4c7ed54c0578d27418ae183bdaca18708aef2288189cdf4526`
  - mode `0440`.

Static validation:
- `bash -n /usr/local/libexec/arch-drive-sync`: PASS;
- `visudo -cf /etc/sudoers.d/arch-drive-sync`: PASS;
- systemd user unit verification completed without reported errors.

Because canonical promotion used the exact reviewed live bytes, no live rewrite is required merely to establish ownership. Reconstruction uses the native materialization procedure below.

## Runtime Model

```text
ds
→ drive-sync.timer
→ drive-sync.service
→ sudo -n /usr/local/libexec/arch-drive-sync
→ flock /run/lock/arch-drive-sync.lock
→ rclone copy /home/asyraf ArchBackupCrypt:home
→ private /root/.config/rclone/rclone.conf
```

Observed runtime evidence:
- the service's root `sudo` process had a live rclone child;
- rclone held the expected exclusive lock;
- this proves execution reached the intended child path;
- it does not by itself prove transfer throughput or completion.

The current bulk copy may take a long time. Completion of that transfer is explicitly non-blocking for blueprint/reconstruction-readiness work.

## Private Boundary

`/root/.config/rclone/rclone.conf` is private recovery state.

It must not be committed to this repository.

The blueprint only records that reconstruction requires a valid private rclone configuration capable of resolving the `ArchBackupCrypt` remote before sync can run.

Remote backup contents are data, not canonical configuration.

## Reconstruction Procedure

On a fresh accepted workstation:

1. Restore accepted packages, including `rclone`, `sudo`, and systemd-native user-session support.
2. Materialize the two canonical user unit files into `~/.config/systemd/user/` with owner `asyraf:asyraf`, mode `0644`.
3. Materialize `arch-drive-sync` into `/usr/local/libexec/` as `root:root`, mode `0755`.
4. Materialize the dedicated sudoers drop-in into `/etc/sudoers.d/arch-drive-sync` as `root:root`, mode `0440`.
5. Validate:
   - shell syntax;
   - sudoers syntax;
   - user unit syntax.
6. Restore the private rclone configuration from its separately classified private recovery source.
7. Run `systemctl --user daemon-reload`.
8. Preserve current enablement policy: the timer is available but is not enabled by default.
9. Start/stop/trigger through the accepted `ds` workflow when wanted.

Do not silently enable the timer during reconstruction.

## Proof Contract

The reconstructed Drive Sync shell is GREEN when:

- hashes of all four materialized payloads match canonical bytes;
- owner/mode match the documented target metadata;
- `bash -n` passes for the root script;
- `visudo -cf` passes for the sudoers drop-in;
- `systemd-analyze --user verify` passes for the two unit files;
- `systemctl --user show` resolves both units from the intended user-unit paths;
- `systemctl --user is-enabled drive-sync.timer` remains disabled unless the operator explicitly changes policy;
- private rclone state is restored outside Git before an actual sync is expected to succeed.

Bulk-data convergence is not part of this configuration proof.

## Closure

Drive Sync reconstruction-shell ownership is GREEN/CLOSED.

Reopen only for:
- contradictory live evidence;
- an explicit sync-policy change;
- a provider/remote redesign;
- or later experiment/specialization work.
