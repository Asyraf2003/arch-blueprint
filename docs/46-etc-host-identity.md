# /etc/hostname and /etc/hosts Audit

## Current desired identity — 8 November 2026

The operator explicitly selected `zenbook`; the visible owner prompt is
`asyraf@zenbook$`. Canonical owner Bash now uses that compact host-scoped prompt,
without brackets or current-directory decoration. The user-file pilot installed
and verified it; a fresh interactive Bash renders the accepted string.

The post-Windows recovery had actually set the native hostname to
`asyraf-zenbook`. Correct the native hostname/hosts from the real host terminal:

```bash
python3 scripts/set-zenbook-hostname.py
```

This first obtains native sudo access, preserves the private Xauthority file and
adds `zenbook` aliases for existing local-display cookies without printing them.
When stale hostname entries disagree, it probes each candidate against the real
X server using a private temporary authority file. It aliases only the one
accepted cookie; active-display ambiguity stops the rename. Three isolated tests
cover accepted/stale, zero-valid and multiple-valid candidates.
It then backs up `/etc/hosts` and `/etc/hostname`, replaces the old host aliases,
uses `hostnamectl set-hostname zenbook` and checks both runtime/static names.
Failure restores the previous host identity. Root backup is under
`/var/lib/arch-blueprint/hostname-before-*`; user-cookie backup under
`~/.local/state/arch-blueprint/hostname/before-*`. No X server or session is
restarted. Native operator execution returned `X11_HOST_ALIASES=3` and
`HOSTNAME=zenbook`, followed by independent `/etc/hostname` readback. Root backup:
`/var/lib/arch-blueprint/hostname-before-39b5nzkc`; private cookie backup:
`~/.local/state/arch-blueprint/hostname/before-d26_lnxr`. Prompt and native
identity correction are now proven on this installation.

The audit below is historical reference from the old `arch` host, not current
desired identity or current runtime proof.

Sources:
- core/etc-snapshots/00-baseline/hostname
- core/etc-snapshots/00-baseline/hosts

## hostname
- arch

## hosts entries (observed)
Baseline:
- 127.0.0.1 localhost
- ::1 localhost
- 127.0.0.1 arch.localdomain arch

Dev overrides / convenience:
- 127.0.0.1 school.local
- 127.0.0.1 commerce.local
- 47.129.218.152 app1.asyrafff.my.id
- 47.129.218.152 app2.asyrafff.my.id

## Notes
- Baseline entries are required for sane local name resolution.
- Additional entries act as local DNS overrides:
  - Useful for development shortcuts.
  - Can hide real DNS issues and can become stale if IP changes.

## Migration rule (new PC)
- Always keep baseline entries.
- Only carry Dev overrides if the new machine also needs the same dev shortcuts.
- Prefer real DNS (Cloudflare/Route53) unless you intentionally want an override.

## Verification
- hostnamectl
- getent hosts localhost
- getent hosts arch
- getent hosts app1.asyrafff.my.id

## Criticality
- Medium (can cause confusing networking behavior if wrong).
