# Local Vaultwarden

Operator decision, 8 November 2026: run Vaultwarden through Docker on this
Zenbook. Canonical Compose uses upstream `vaultwarden/server:1.37.5`, the release
observed at [upstream releases](https://github.com/dani-garcia/vaultwarden/releases/tag/1.37.5).
Docker/pacman remain their native lifecycle owners.

The listener is `127.0.0.1:8222`; open **https://localhost:8222** on this laptop.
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

The first HTTP deployment reached `/alive`, but the operator could not create
the vault account because the web UI required HTTPS. The canonical path now
uses Caddy2.11.9 with its internal CA, a read-only Caddyfile and separate
persistent CA/config volumes. Vaultwarden's HTTP port is available only inside
the Compose network. Caddy renews the localhost certificate; its private CA key
stays in its Docker volume. This follows
[Caddy's local HTTPS workflow](https://caddyserver.com/docs/running#local-https-with-docker).

`signup`, `up` and the no-restart `trust` action copy only the public root certificate to
`~/.local/share/arch-blueprint/vaultwarden/ca.crt`, make the public copy readable
by the operator, trust it through native p11-kit and regenerate Arch's extracted
CA bundle using `update-ca-trust`,
and import it into the Chromium NSS database. Current Chromium uses
`~/.local/share/pki/nssdb`, or the legacy `~/.pki/nssdb` if it already exists, per
[Chromium's certificate documentation](https://chromium.googlesource.com/chromium/src.git/+/refs/heads/main/docs/linux/cert_management.md).
Run the helper as the operator, without a leading sudo. Reopen the browser if
it cached the old certificate error. Verification uses normal HTTPS validation;
no browser security flags or `curl -k` are added.

To remove this specific CA after deliberately retiring the service, use
`sudo trust anchor --remove ~/.local/share/arch-blueprint/vaultwarden/ca.crt`
followed by `sudo update-ca-trust`, and `certutil -D` for the nickname
`Arch Blueprint Vaultwarden local CA` in the
selected NSS database. Stopping the server alone does not remove trust or data.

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
use `down -v` as routine recovery. Public/LAN access, SMTP, importing an old
vault, and automatic off-machine backup are not configured by this local setup.

Proof8November: HTTP200 was insufficient; operator account creation failed on
the HTTP frontend. Revised HTTPS deployment returned both containers Healthy,
VAULTWARDEN_LOCAL_CA=TRUSTED and normal VAULTWARDEN_HTTPS=PASS. Browser HTTPS
opened successfully. A clean no-restart trust verification also passed after
repairing the exported public certificate's root-owned0600 metadata. Public
certificate and Chromium NSS certificate share SHA256
`4F86FD80528CECABC6FBDFADF4205D21338CB7A13866413AD26CDA9DC626E958`;
`openssl verify` against the system trust also returned OK. The ordinary `up`
path was used to close registration. Account/login confirmation and real reboot
persistence remain separate observations; no password or old vault was imported.
