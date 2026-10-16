# Wallpaper and private status observation

Public contract stays `wp on/off`, no public status command. No-arg `wp` is help.
ON uses feh bg-max: whole mountain, no crop, unused area black. OFF uses the
existing black asset. Images live in `~/bin/.wp/`, controller in `~/bin/wp`.
Every startx still runs `wp on`; no saved enable/disable preference.

`pc-health` reads the last successful wp mode from a private **runtime** receipt:
`${XDG_RUNTIME_DIR}/arch-blueprint/wp/last.tsv`, owned by the operator, mode0600.
It contains a format version, ON/OFF, DISPLAY, boot UUID + X-server PID/start
time, and the native root pixmap identifier. The private lock serializes feh and
receipt creation. A failed setter never overwrites the prior receipt; an
unverifiable setter fails with a reason, not fake success. Atomic rename prevents
partially written records. No persistent setting, background worker or service.

The reader never invokes wp/feh or initializes state. It validates schema,
owner/mode/no symlink, current boot/X identity and matching `_XROOTPMAP_ID` plus
`ESETROOT_PMAP_ID` properties. Missing/stale/foreign state is UNAVAILABLE with a
reason. The scope is the wp mode associated with native pixmap properties, not
inspection of image pixels or arbitrary unsupported root-background setters.
No command strings from the receipt are sourced/evaluated.

Until the next explicit `wp on/off` or existing startx hook, a newly deployed
reader honestly has no prior mode to report. Deployment never guesses or changes
the current background. `xorg-xprop` was already installed; its native ownership
is now declared for reconstruction, with no package installed by this slice.

## Apply, verify and recovery

The existing explicit lifecycle still owns controller/media/hook/help:

```sh
bash desired/host/zenbook/wallpaper/reconcile.sh apply
bash desired/host/zenbook/wallpaper/reconcile.sh verify
```

An existing drifted autostart is refused for review rather than overwritten.
`pc-health` comes through the existing canonical CLI materialization path. No
whole-host apply is necessary to change just these two scripts on this host.
Runtime receipts are generated state, never Git/reconstruction inputs. Do not
restore an old receipt onto a new X session; choose wp on/off as needed or let the
normal next-startx hook seed it. Deleting just the owned runtime receipt forgets
the observation and does not alter the image. Script rollback uses the existing
hash/drift-reviewed deployment backup and refreshes the CLI receipt; preserve
operator choices, do not blindly overwrite an autostart containing newer work.

Proof: isolated fake-X/feh tests cover preserved flags/help/no public status,
ON/OFF/read-only queries, foreign pixmap/session/schema, setter failure, symlink
refusal and concurrent setters. Native operator confirms ON/OFF matched the
dashboard and the image remained correct. Actual next-startx observation stays
part of existing wallpaper lifecycle proof.
