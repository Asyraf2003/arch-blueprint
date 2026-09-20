# Operator Account and Sudo Reconstruction

Status: SECURITY POLICY DECISION GATE.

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

One current behavior still requires explicit operator intent before it becomes canonical:

### A. Preserve current unrestricted passwordless sudo

```text
asyraf ALL=(ALL:ALL) NOPASSWD: ALL
```

Consequence:
- faithful current convenience;
- noninteractive reconstruction/workflow steps can elevate without prompting;
- broader privilege exposure if the user session or account is compromised.

### B. Keep wheel sudo, require authentication for general elevation

Use the standard wheel policy for general sudo and retain only narrowly justified command-specific passwordless rules where a later boundary proves they are needed.

Consequence:
- stronger privilege boundary;
- interactive password prompts for ordinary sudo;
- automation must not assume unrestricted passwordless elevation.

Do not choose between A and B from current-state evidence alone. This is operator security intent.

## Non-decisions

This slice does not yet canonicalize:
- `input`, `i2c`, `numberpad`, or `uinput` group membership;
- guest account policy;
- Drive Sync service/policy;
- PAM/Howdy authentication;
- exact password secret value.

Those remain owned by their respective later boundaries.
