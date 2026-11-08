# Local Vaultwarden

Operator decision, 8 November 2026: run Vaultwarden through Docker on this
Zenbook. Canonical Compose uses upstream `vaultwarden/server:1.37.5`, the release
observed at [upstream releases](https://github.com/dani-garcia/vaultwarden/releases/tag/1.37.5).
Docker/pacman remain their native lifecycle owners.

The listener is `127.0.0.1:8222`; open **http://localhost:8222** on this laptop.
Existing Nginx/phpMyAdmin on port 80 are separate. Compose owns only project
`arch-vaultwarden` and its persistent data volume. It refuses `up` if another
Vaultwarden container is present under a different Compose project, so an old
vault can be reviewed before starting a competing instance.

On the host:

```bash
sudo systemctl enable --now docker.service
bash desired/host/zenbook/vaultwarden/manage.sh signup
```

Create the account and master password yourself in the local web UI. Then close
registration and use the ordinary persistent configuration:

```bash
bash desired/host/zenbook/vaultwarden/manage.sh up
```

`signup` temporarily overrides registration for this loopback listener. `up`
sets it to false. Invitations are disabled. No admin token, password, SMTP key,
vault export, or Google OAuth token is stored in canonical files. Existing
Bitwarden recovery ownership is unchanged; the local vault must not become the
only way to recover this same laptop.

Other operations:

```bash
bash desired/host/zenbook/vaultwarden/manage.sh validate
bash desired/host/zenbook/vaultwarden/manage.sh status
bash desired/host/zenbook/vaultwarden/manage.sh backup
bash desired/host/zenbook/vaultwarden/manage.sh stop
```

The helper uses Docker directly when accessible, otherwise native sudo. `backup`
invokes Vaultwarden's SQLite online backup command inside its volume. This is
not a full off-machine backup: attachments, sends, keys and configuration are
also required for full recovery, per
[upstream backup instructions](https://github.com/dani-garcia/vaultwarden/wiki/Backing-up-your-vault).
Do not put the live volume in MYPC's two-way sync. `stop` preserves data; never
use `down -v` as routine recovery. Public/LAN access, TLS, SMTP, importing an old
vault, and automatic off-machine backup are not configured by this local setup.

Proof: `docker compose config -q` and the normalized loopback/volume/registration
configuration PASS. The session sandbox denies the Docker socket and sudo, so
image pull, container health, first-account creation and restart persistence
remain unproven. Do not report the server active from Compose validation alone.
