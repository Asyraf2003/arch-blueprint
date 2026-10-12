# Portable localhost MariaDB + phpMyAdmin on Arch Linux

**Status:** prior Zenbook runtime proof passed (2026-10-12); second-host proof is PENDING. The portable implementation requires tests and live replay after promotion.

## Goal and ownership

Rebuild the operator's MariaDB/phpMyAdmin development environment on any *compatible personal Arch workstation*, regardless of CPU, GPU, laptop, desktop, vendor, input drivers or desktop environment.

- Source of truth: `desired/portable/dev-db/reconcile.py`, `phpmyadmin.nginx.conf`, `packages.txt`.
- Native `pacman` owns packages; systemd owns service lifecycle; application project migrations/seeds own database contents.
- A historic Zenbook entry point remains as a compatibility wrapper. No Zenbook hardware input is needed.
- Policy: local MariaDB root may use an empty password **only** on a personally controlled machine. Both Nginx port 80 and MariaDB port 3306 must listen exclusively on `127.0.0.1`. Never use this profile on shared/public/production servers.

## Reconstruct on another Arch PC

After installing Arch, getting sudo and network access, and cloning the blueprint:

```bash
bash scripts/setup-local-dev-db.sh apply
bash scripts/setup-local-dev-db.sh verify
```

The explicit `apply` first installs (or upgrades with) the minimal portable package manifest using `pacman -Syu --needed`. It can update other system packages according to normal Arch whole-system upgrade behavior. It then:

1. Initializes `/var/lib/mysql` *only when uninitialized and empty*; no database content is copied from the previous PC.
2. Enables PHP `mysqli` and `pdo_mysql` extensions in stock Arch `/etc/php/php.ini` without duplicating an already enabled extension.
3. Ensures MariaDB `bind-address=127.0.0.1`, configures Nginx FastCGI via `/run/php-fpm/php-fpm.sock` and localhost-only listen, and adopts only the explicitly recognized legacy layout.
4. Starts MariaDB, PHP-FPM and Nginx. Restarts a changed Nginx or PHP-FPM service when necessary.
5. Preserves existing credentials. If root already accepts blank-password TCP login, keep it. For a new default/root-invalid/socket-only account, allows passwordless root *only after validating the full `mysql.global_priv` auth record*. Never replace a populated password hash.
6. Enables phpMyAdmin `auth_type=cookie` with `AllowNoPassword=true` only after proving ports 80 and 3306 are locally bound.
7. Verifies PHP modules, service listeners, direct MariaDB TCP login, phpMyAdmin HTML and denial of direct access to PHP config.

Existing configs are backed up before changes. Unexpected Nginx multi-vhost/listener setups, ambiguous PHP configuration and non-default root credentials **fail closed**. The tool does *not* reconfigure a PC hosting an existing web application without explicit review.

The command does not enable services for automatic startup on reboot, preserving the existing operator's manual-service policy. `maria start` is a convenience helper on Zenbook; other PCs can start the three services via systemd or explicitly select enable-at-boot later.

## Proof and limits

- Static regressions: `python3 tests/test_local_dev_db_web.py`; CI: `.github/workflows/local-dev-db.yml`.
- Existing Zenbook manual/runtime proof is recorded in `docs/25-local-db-web-reconstruction-2026-10-12.md`.
- Second-PC portability remains **PENDING SECOND-HOST PROOF** until an independent new Arch machine passes the `apply`, `verify` and a browser login at `http://localhost/phpmyadmin/`.
- The name `portable` means hardware-independent *software intent*, not guaranteed compatibility with arbitrary third-party or modified Nginx/MariaDB configurations.

ArchWiki references: https://wiki.archlinux.org/title/PhpMyAdmin ; https://wiki.archlinux.org/title/PHP ; https://wiki.archlinux.org/title/MariaDB
