# Operator Account and Sudo Reconstruction

Status: POLICY DECIDED — account/sudo desired state promoted.

## Current live evidence

Observed operator account:

```text
user: asyraf
uid: 1000
primary gid: 1000
home: /home/asyraf
shell: /bin/bash
```

Current supplementary groups:
- `wheel`;
- `input`;
- `i2c`;
- `numberpad`;
- `uinput`.

Only `wheel` is currently required by the active package/AUR reconstruction dependency. The other groups are host/hardware capability evidence and must not be promoted into account intent until their owning boundaries are classified.

## Password state

`passwd -S asyraf` reports:
- password present (`P`);
- last password change: 2026-08-19;
- no configured min/max/warn/inactive expiry limits in the reported fields.

Password contents/hashes are not Git state and must never be captured here.

For reconstruction, the account must have an operator-controlled authentication path, but the secret value belongs to a secure recovery/regeneration process rather than this repository.

## Sudo state

`visudo -c` proves current sudoers syntax is valid for:
- `/etc/sudoers`;
- `/etc/sudoers.d/10-asyraf-nopasswd`;
- `/etc/sudoers.d/20-guest-desktop`;
- `/etc/sudoers.d/arch-drive-sync`.

Current relevant policy:
- `%wheel ALL=(ALL:ALL) ALL`;
- `asyraf ALL=(ALL:ALL) NOPASSWD: ALL`;
- `asyraf ALL=(root) NOPASSWD: /usr/local/libexec/arch-drive-sync`.

Effective sudo confirms that `asyraf` can run all commands as all users and currently has unrestricted `NOPASSWD: ALL`.

The specific `arch-drive-sync` rule and guest-desktop policy are outside the active package-bootstrap causal path and are not altered/classified by this document.

## Reconstruction prerequisite

AUR reconstruction requires:
- a normal non-root operator account;
- membership/authorization sufficient to install built packages via sudo;
- `base-devel`/build tooling installed before AUR package builds.

The current account identity is sufficient for that dependency.

## Security-policy decision

Operator selected **A — preserve unrestricted passwordless sudo**.

Canonical general elevation policy:

```text
asyraf ALL=(ALL:ALL) NOPASSWD: ALL
```

This is an explicit convenience/security trade-off accepted for the current Zenbook reconstruction baseline.

The standard wheel rule may remain present as native/system policy, but the operator-specific NOPASSWD rule is the desired behavior that must be reconstructed.

## Promoted desired state

Host-scoped account intent:
- `desired/host/zenbook/account/operator.conf`

Host-scoped sudo policy:
- `desired/host/zenbook/sudoers/10-asyraf-nopasswd`

The account metadata records only non-secret identity needed for faithful same-machine reconstruction:
- name `asyraf`;
- UID/GID `1000:1000`;
- home `/home/asyraf`;
- shell `/bin/bash`;
- required account-level supplementary group `wheel`;
- password must exist, but password/hash material is external to Git.

Hardware-specific groups remain outside this account payload until their owning boundaries are classified.

## Non-decisions

This slice does not yet canonicalize:
- `input`, `i2c`, `numberpad`, or `uinput` group membership;
- guest account policy;
- Drive Sync service/policy;
- PAM/Howdy authentication;
- exact password secret value.

Those remain owned by their respective later boundaries.


## Reconstruction implementation contract

Use native account/group/sudo primitives directly. Do not create a parallel account-management framework.

Fresh-target sequence:

1. Preflight identity namespace:
   - `asyraf` username must be absent or already match the desired UID/GID/home/shell;
   - UID 1000 and GID 1000 must be unused or already owned by the desired `asyraf` identity;
   - conflicting existing ownership fails closed for operator review.
2. Ensure primary group `asyraf` with GID 1000.
3. Ensure user `asyraf` with:
   - UID 1000;
   - primary GID 1000;
   - home `/home/asyraf`;
   - shell `/bin/bash`.
4. Ensure supplementary membership in `wheel`.
5. Set an operator-controlled password interactively or through the later approved secret-recovery path. The password/hash is never read from this Git repository.
6. Materialize `desired/host/zenbook/sudoers/10-asyraf-nopasswd` to `/etc/sudoers.d/10-asyraf-nopasswd` as `root:root`, mode `0440`.
7. Validate the candidate and complete policy with `visudo`.

Representative native primitives are `groupadd`, `useradd`/`usermod`, `passwd`, `install`, and `visudo`. Exact invocation during fresh reconstruction must respect the preflight branch rather than blindly rerunning creation commands.

## Reconstruction proof

Account/sudo is GREEN on a reconstructed target only when:
- `getent passwd asyraf` proves UID/GID/home/shell;
- `id asyraf` proves `wheel` membership;
- `passwd -S asyraf` proves a usable operator password state without exposing secret material;
- `stat` proves the sudoers drop-in ownership/mode;
- `visudo -c` passes;
- `sudo -l -U asyraf` proves unrestricted `NOPASSWD: ALL`.

This boundary does not own hardware-specific supplementary groups or PAM/Howdy.
