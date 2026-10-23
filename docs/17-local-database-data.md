# Local Database Data Classification

Status: CLOSED — local database contents are regenerable development state.

## Evidence

Observed local database infrastructure:
- MariaDB data root: `/var/lib/mysql`;
- PostgreSQL data root: `/var/lib/postgres/data`;
- PostgreSQL data format version: `18`;
- installed client tooling includes MariaDB 13.0.2 and PostgreSQL 18.6 tools.

The presence and size of these roots proves initialized/used local databases, but presence alone does not establish preservation intent.

## Operator Decision

The operator clarified on 2026-09-20:

- all databases on this workstation are development/test data created from seeds;
- no authoritative production data exists only in these local database roots;
- authoritative real data lives in deployed environments;
- when real data is needed locally, it can be downloaded/reacquired manually from the deployed source.

Therefore:

```text
local MariaDB/PostgreSQL contents
→ generated/regenerable development state
→ NOT reconstruction-critical backup payload
```

## Reconstruction Contract

For the faithful workstation baseline:

1. Restore MariaDB/PostgreSQL package capability from the accepted package manifests.
2. Restore application repositories from their authoritative project sources.
3. Recreate local schemas/data through each application's normal migrations/seed workflow.
4. If production-like data is needed, reacquire it manually from the authoritative deployed environment under that application's own access/security policy.
5. Do not copy raw `/var/lib/mysql` or `/var/lib/postgres` trees into Git.
6. Do not add database dump automation solely for Personal Arch reconstruction unless a future project establishes real non-regenerable local data.

Database engine/client versions observed during discovery are evidence of current state, not an instruction to freeze those exact point releases independently of package lifecycle.

## Consequence

No local database backup/export mechanism is required to close Personal Arch v2 reconstruction readiness.

Production backup/retention belongs to the owning deployed application/infrastructure, not this workstation blueprint.

Reopen this boundary only if non-regenerable local database data is intentionally introduced later.

## Local web administration runtime (2026-10-12)

This data-retention classification remains CLOSED. A separate runtime setup gap was identified when phpMyAdmin was installed but Nginx lacked a PHP/FastCGI route.

The operator explicitly chose MariaDB `root@localhost` with no password for **localhost-only development**. Live evidence proved passwordless TCP login, MariaDB bound to `127.0.0.1:3306`, Nginx bound to `127.0.0.1:80`, PHP-FPM Unix socket `/run/php-fpm/php-fpm.sock`, and phpMyAdmin cookie login with `AllowNoPassword=true`.

Canonical hardware-independent runtime reconstruction now lives in `desired/portable/dev-db/` and is specified in `docs/25-local-db-web-reconstruction-2026-10-12.md`. It is independent of database content backups and does not change the canonical `maria` service-control helper. The repository implementation has non-root transformation tests, but live execution of the new reconciler is still PENDING proof.

Cross-PC runtime reconstruction uses `scripts/setup-local-dev-db.sh` and `docs/26-portable-local-dev-db.md`. This does **not** change the closed classification of local database contents as regenerable seed/migration state.
