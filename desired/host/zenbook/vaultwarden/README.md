# Vaultwarden through Tailscale

The operator clarified8November2026 that this local Zenbook server is accessed
through **Tailscale**. This supersedes the temporary localhost/Caddy HTTPS adapter.

```text
Bitwarden client / browser on an authorized Tailscale device
  → HTTPS https://<actual-node>.<tailnet>.ts.net
  → native Tailscale Serve443
  → http://127.0.0.1:8222
  → Docker Vaultwarden / persistent arch-vaultwarden_data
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
Bitwarden-cloud accounts are separate; no existing cloud account or vault is
automatically copied to this server.

The derived domain is stored privately at
`~/.config/arch-blueprint/vaultwarden/tailscale.env`, mode0600, and supplied to
Compose as `VAULTWARDEN_DOMAIN`. Real tailnet names, node state, credentials and
vault contents stay outside Git. `tailscale serve --bg --https=443` persists in
the native daemon and is expected to resume after daemon restart/reboot, per
[Tailscale's CLI documentation](https://tailscale.com/docs/reference/tailscale-cli/serve).
Actual reboot proof remains separate.

## First account and ordinary operation

Registration is closed by default. If the first local account is not yet created:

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

Five isolated tests cover native DNS selection, missing login, exact Serve
ownership, foreign routes/ports and public-Funnel refusal. Compose asserts one
vault service, loopback-only8222, existing persistent data and closed registration.
Seven real-rclone and three Xauth recovery tests remain separately proven for
their unchanged boundaries. Native Tailscale login/Serve/HTTPS/client proof is
pending until the operator runs setup; the earlier localhost proof does not
close this new access boundary.
