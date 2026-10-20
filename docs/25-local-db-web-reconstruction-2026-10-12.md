# Zenbook localhost MariaDB + phpMyAdmin proof (2026-10-12)

Status: **live apply and runtime verification PASS on 2026-10-12**; post-adoption browser login recheck not yet reported.

## GOAL

Rebuild the operator-approved localhost development stack without repeating the 2026-10-12 debugging session. This is **not** a remotely accessible database or production configuration.

## FACT (2026-10-12 live session)

- Packages already in `desired/host/zenbook/packages/native.txt`: `mariadb`, `php`, `php-fpm`, `nginx`, `phpmyadmin`.
- MariaDB 13.0.2, phpMyAdmin 5.2.3; PHP-FPM listens at `/run/php-fpm/php-fpm.sock` owned by `http:http`, with Nginx workers also running as `http:http`.
- MariaDB `root@localhost` uses `mysql_native_password` and accepts a blank password over TCP `127.0.0.1` (explicit operator choice for local development).
- Default Nginx had no PHP route; phpMyAdmin is installed at `/usr/share/webapps/phpMyAdmin`.
- Corrected MariaDB bind: `127.0.0.1:3306`; corrected Nginx bind: `127.0.0.1:80`. A reload temporarily retained the old Nginx wildcard listener, while a **restart** applied the new bind.
- phpMyAdmin uses `auth_type=cookie` with `AllowNoPassword=true`; login works after that change.

## DECISION / ownership

- Native packages own binaries and package updates; systemd owns services.
- Originally Zenbook-scoped intent was subsequently promoted to `desired/portable/dev-db/` for compatible Arch machines; the old host command remains as a compatibility wrapper.
- `reconcile.py` owns the bounded configuration changes; phpMyAdmin's package-owned application tree is **not** copied to Git.
- MariaDB data at `/var/lib/mysql` remains generated/dev state, as decided in `docs/17-local-database-data.md`.
- This local-only profile intentionally permits unauthenticated root login to MariaDB from processes on the same workstation. Never bind either service to a public/LAN interface with this policy; do not reuse on shared/production hosts.

## Fresh setup (after native package installation)

```bash
cd /path/to/arch-blueprint
python3 -m unittest discover -s tests -p 'test_local_dev_db_web.py' -v
bash scripts/setup-local-dev-db.sh apply
bash scripts/setup-local-dev-db.sh verify
```

For current portable setup, use `docs/26-portable-local-dev-db.md`. The original Zenbook apply proof below is historical, not independent proof on another PC.

The apply operation:
1. Fails closed on unexpected Nginx vhosts/listeners, unrecognized phpMyAdmin routing, an existing non-empty MariaDB root password, or ambiguous PHP config.
2. Initializes MariaDB **only if** its datadir is uninitialized and empty; it does not overwrite an existing datadir.
3. Writes `/etc/my.cnf.d/99-local-only.cnf` with localhost-only binding.
4. Installs a managed Nginx snippet and one include in the known default localhost server, using the PHP-FPM Unix socket.
5. Tests Nginx syntax, starts PHP-FPM/MariaDB and restarts Nginx when binding/routes change.
6. Verifies ports 80 and 3306 are **exclusively** on `127.0.0.1`.
7. Preserves an already working passwordless root or provisions it only when root is in default empty/invalid/socket-only state. Never replaces a populated password hash.
8. Enables phpMyAdmin's `AllowNoPassword` only after both listeners have passed localhost-only proof.
9. Proves HTTP login HTML, passwordless root over TCP, and denial of direct web access to phpMyAdmin config.

Existing files altered by apply are backed up as `*.bak-blueprint-YYYYmmddHHMMSS`. The known temporary manual phpMyAdmin Nginx block from 2026-10-12 is adopted and replaced by the managed include. The reconciler is intentionally independent of `maria on/off/restart`: `maria` only owns service convenience, not configuration. Legacy start/stop aliases remain compatible.

## PROOF / closure boundary

`LOCAL_DEV_DB_WEB=PASS` must appear from **live** `verify`. Unit tests establish only transformation behavior, not installed-runtime success. The operator must additionally confirm the browser login at `http://localhost/phpmyadmin/` and database list; `schoolai` is app-generated data, not a required baseline schema.

If apply fails, do not rerun blindly. Inspect the error and backup paths; revert the relevant changed config using its backup and validate with `sudo nginx -t` before restarting any service. There is no automatic continuous reconciliation, and this profile must **not** be silently installed on a different host.

## GAP

The operator pulled the canonical implementation, ran 8/8 local unit tests successfully, and executed `sudo python3 desired/host/zenbook/dev-db/reconcile.py apply` from `~/projects/arch-blueprint-main`. Its output included `LOCAL_DEV_DB_WEB=PASS`, and `apply` invoked the full runtime `verify` internally. The managed Nginx snippet was installed and the old `nginx.conf` backed up to `/etc/nginx/nginx.conf.bak-blueprint-20261012172655`. **Live managed-runtime reconstruction is GREEN**. The operator previously proved browser login before this managed replacement; a browser login recheck after replacement has not yet been reported.
