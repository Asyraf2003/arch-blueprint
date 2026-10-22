# Wi-Fi Smart, saved-network recovery and captive-portal UI — UM3406GA

Operator explicitly requested automatic enablement and a slow walk/location test while other checklist work continues. There is no AI model, speed test or always-resident Python watcher. The existing `wifi` CLI retains its commands and gains `wifi portal [open|skip]`.

`policy.json` is canonical approved intent: `Wifi deket` and `Wifi jauh` are one interchangeable home group. Healthy Wi-Fi outside a group uses native NetworkManager selection, without smart scans. When its Internet fails, saved infrastructure profiles with `autoconnect=true`, including phone hotspots, can be considered as bounded backups. Profiles with autoconnect disabled are excluded. Group membership matches the explicitly approved SSIDs to unambiguous saved infrastructure/autoconnect profiles; it is not inferred from names, location or arbitrary visible networks. Passwords and native connection UUIDs are not Git payloads. After a fresh reconstruction, re-enter saved Wi-Fi credentials through the existing native workflow; the approved SSIDs let the group work without copying generated UUIDs.

## Lifecycle and cost

NetworkManager dispatcher connection/connectivity events launch a short user gate. Any active saved infrastructure Wi-Fi starts the existing native user timer; Wi-Fi OFF or manual disconnect stops the timer and does not force a connection. Healthy non-group Wi-Fi does not trigger extra roaming scans or handovers. Captive portal checks reuse the same timer for boot/wake coverage. The gate also runs at user-manager startup, so behavior does not require a new startx hook. Neither dispatcher nor a user worker replaces NetworkManager's connection ownership. The root-owned dispatcher only asks systemd to start a user-owned gate, never executes user-writable code as root.

Within the group, one short evaluation runs about every60seconds with timer accuracy10seconds. No worker remains resident between runs. A new/manual activation settles120seconds. Reuse fresh NetworkManager AP/LastScan/last-seen evidence; an extra scan is allowed only if the cache is older90seconds and the last explicit request was at least120seconds ago. Healthy standalone profiles do not get extra scans; only failed Internet connectivity can open bounded fallback evaluation. Less scanning trades off immediate discovery of new alternatives; it cannot guarantee instant or globally optimal selection.

The explicit heuristic caps usable2.4GHz signal benefit at75;5GHz with signal>=55 gains25points, while weaker5GHz is penalized. This is host policy, not an ASUS/Microsoft/IEEE scoring standard or measured Internet throughput. Candidate signal must be>=35, advantage>=15points while current IPv4 is FULL, confirmed on2 distinct fresh scans. Current Internet failure permits a usable alternative without the score advantage. After a switch or restored failed attempt, wait300seconds; failed candidates are excluded900seconds. Saved-network recovery also considers visible weak networks with signal >=20 and valid 6 GHz candidates; the original >=35 minimum and group ranking remain for healthy roaming. Profile capability/PHY rate is not treated as actual WAN speed. No routine download/ping benchmark is added; native NM connectivity checker validates the activated connection.

One readonly libnm inspection measured approximately0.114seconds elapsed/0.113CPU seconds and39MiB peak transient RSS on this host. This is not a scan/handover benchmark or measured battery saving. Worker memory is released at exit. Actual long-term battery/CPU and location tests remain observation, not a promise of zero cost.

## Apply, verify, enable and disable

```bash
python desired/host/zenbook/wifi-smart/reconcile.py apply
python desired/host/zenbook/wifi-smart/reconcile.py verify
python desired/host/zenbook/wifi-smart/reconcile.py enable
```

Apply is files-only and starts disabled: helper/policy to `~/bin/.wifi-smart/`,3 units to `~/.config/systemd/user/`, and the minimal root-owned dispatcher. It snapshots files before writing and refuses foreign files/drift. Disable before replacing an enabled deployment. No NetworkManager restart or profile modification. Explicit enable is operator-approved default automatic intent; the gate starts checks only in the approved group.

The operator accepted the physical location/Internet trial on16October2026. The host aggregate now delegates to `reconstruct`: a completely absent deployment with no prior receipt runs apply+enable for the approved default. An existing deployment is verified only, preserving current enable/disable state and any running worker. Partial files, drift or an old deployment receipt do not trigger blind reinstallation/enablement. For an intentional version update use explicit disable, apply, verify and enable after reviewing recovery. This requires no NetworkManager restart. Saved network credentials are still re-entered outside Git on a fresh host.

```bash
systemctl --user status blueprint-wifi-smart.timer
journalctl --user -u blueprint-wifi-smart.service -n 12 --no-pager
python desired/host/zenbook/wifi-smart/reconcile.py disable
python desired/host/zenbook/wifi-smart/reconcile.py rollback BACKUP
```

Disable persists a local inhibition flag before stopping the timer so dispatcher events cannot turn it back on. It does not disconnect Wi-Fi/hotspot. A running handover must finish before deployment changes/rollback. Rollback verifies deployed hashes, restores/removes only its files, and leaves native Wi-Fi credentials intact. No additional public CLI wrapper is needed for these maintenance operations.

## Handover ownership and recovery

Before mutation, take a short private lock, verify current profile/activation-path/device and stable saved-profile hashes (NO_SECRETS, ignoring NM-generated timestamps/seen BSSIDs), then persist old/target/phase in a0600 journal under `${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/wifi-smart/`. Boot changes discard obsolete run bookkeeping; it is not a transferable profile or reconciling preference database.

The existing hotspot lock coordinates optional AP pause and recreation on the new channel. Reuse its owner/profile/private credentials and its exact scoped Docker forwarding lifecycle; do not create another NAT owner or change `hotspot` CLI. Before pausing, reject targets that cannot support hotspot on the same channel (6GHz/no-IR/DFS or missing capabilities). Allowing handovers while hotspot is ON does not authorize regulatory overrides or unsupported AP creation.

Bound activation/connectivity waits and check current ownership. On candidate failure, attempt the original saved profile/BSSID, verifying Internet again only when it was originally healthy; an originally offline Wi-Fi is instead restored as a link without falsely asserting Internet recovery. Then restore the formerly active owned hotspot. Radio OFF, explicit disconnect, another active profile or changed recovery profile refuses blind restoration. Failed target gets cooldown/backoff. A failed recovery reports UNAVAILABLE/RECOVERY_FAILED and stops the timer instead of repeated destructive attempts.

Abrupt SIGKILL/provider loss can leave an unfinished journal or an intentionally paused AP. ExecStopPost checks it and stops automatic checks; it does not guess ownership after losing the in-process hotspot lock. Inspect the private phase and current native state, recover Wi-Fi with existing `wifi connect`, restore hotspot with existing `hotspot on` if needed, and discuss failure before resuming. Do not blindly delete the journal/reset the radio to produce fake success. This explicit recovery boundary is separate from normal bounded failure restoration.

## Proof and operator trial

Fixture proofs cover5GHz vs RSSI, weak5GHz fallback, fresh-scan confirmation, settling/cooldown/backoff, standalone no-work, journal-before-mutation, partial activation/internet restoration, manual takeover, hotspot preflight/resume and explicit failed recovery. File replay/rollback tests cover absence, unknown existing files, drift, symlinks and partial-write restoration. Installed-libnm read-only current/group/NO_SECRETS hash/connectivity APIs are checked separately. Real physical handover, Internet recovery and hotspot coexistence require operator observation; fixtures do not prove them.

Walk test: stay where5GHz is useful for a few minutes, then move where2.4GHz is more useful and wait roughly3–5minutes (allow the last handover's5minute cooldown). A useful5GHz connection should not leave merely for a slightly higher2.4GHz signal. The operator replied “berhasil” to the hotspot-OFF location/handover/Internet test; that runtime scope is accepted and helpme is appended. This does not close real failed-candidate recovery, hotspot-ON coexistence, next-boot or a promise of uninterrupted calls during cross-SSID reassociation.

## Captive-portal UI extension (experimental, not yet deployed)

The operator's accepted policy is to let the active Wi-Fi finish web login before
a smart handover, with no forced login timeout. The short-lived `portal` worker
is UI-only: it never activates, disconnects, or reprioritizes any network.
Its connectivity checks and deduplication use the active NetworkManager Wi-Fi
device plus activation identity, not Brave process memory or an independent HTTP
probe. The active `PORTAL` state prevents the group handover worker from
switching to a different peer. The worker creates no resident monitoring loop.

The existing root dispatcher starts both the group gate and the portal user
service. Openbox starts that portal service once after importing the GUI
environment, covering a connection established before `startx`. A user-level
transient systemd service launches Brave in a normal tab (not a separate profile);
`Type=exec` only validates that Brave started, not successful webpage rendering
or Wi-Fi authentication. A failed launch is retried once and Dunst points to
`wifi portal`. That CLI prints an ordinary HTTP URL plus an OSC 8 clickable
terminal hyperlink; `wifi portal open` attempts a manual browser launch.
The URL is an HTTP redirect trigger, not a guaranteed portal-specific URL.
Never close existing browser tabs automatically.

This extension adds `portal` and `blueprint-wifi-portal.service` to the
guarded Wi-Fi Smart file reconciler, modifies its dispatcher template,
and adds `wifi portal` to the canonical CLI plus a one-time Openbox startup
check. A previously installed Wi-Fi Smart deployment requires an explicit,
guarded version upgrade. Do not apply directly to a drifted installation or
replace live `~/bin/wifi` without preserving its approved local differences.

Status: Python fixture tests and source syntax require independent operator
proof on the experiment branch; no live deployment or captive-portal behavior
has been validated yet. Full saved-profile failover, manual portal cancellation,
and physical rollback/regression tests remain future slices.

### Guarded live rollout, first slice

Use `pilot/wifi-portal-rollout.py apply` from a **persistent experimental
worktree** so the printed rollback command remains available after the apply.
The pilot first checks the old six-file deployment receipt, compares all owned
files by hash, verifies the handover worker is idle, and refuses unexpected
local `~/bin/wifi` changes. It recognizes only the previously observed
temporary captive-portal function and `watch` code as removable experiments.

The rollout snapshots the old live wrapper and old six-file receipt; it then
temporarily disables WiFi Smart checks, applies the eight-file native bundle,
replaces the CLI wrapper with the new canonical script, verifies the bundle,
and re-enables WiFi Smart. On a failed apply it attempts rollback and reports
any recovery failure explicitly. The current WiFi connection and saved
profiles are never intentionally disconnected or rewritten. A successful
deployment prints the persistent snapshot path and a guarded rollback command.

This first rollout deliberately **does not modify Openbox autostart**.
Therefore, login handling for a WiFi connection that predates GUI startup
remains unproven until the later startup integration slice. The CLI and
dispatcher event path are available after successful rollout. Physical
captive-portal testing is still required before declaring this GREEN.

## Saved-network recovery and portal cancellation — v1 completion slice

On healthy `FULL` connections, only approved peer-group roaming can deliberately
switch Wi-Fi. On an active Wi-Fi without usable Internet, WiFi Smart first asks
NetworkManager to refresh the state. If the connection is a captive portal,
it **does not switch automatically until login succeeds or the operator issues
`wifi portal skip`**. The skip is scoped to the exact NM activation and stored
under the private user runtime directory. A later `FULL` state clears it.
The portal worker never directly activates another connection.

For a non-portal outage or a skipped login, the same WiFi Smart timer and
handover lock assess visible saved infrastructure profiles, requiring
`connection.autoconnect=true`, a valid device/AP combination and two distinct
fresh scans. Ambiguous duplicate saved SSIDs, unsaved hotspots, disabled
autoconnect, and AP-mode profiles are excluded. Phone hotspots that were
saved with autoconnect enabled are allowed without another consent prompt.
Candidate failure invokes bounded rollback/backoff; an alternate captive portal
can be accepted only if the previous link had no verified Internet, after
which its own browser login is opened.

If no eligible backup is found, Dunst reports lack of Internet once per outage.
Healthy non-group Wi-Fi has no optional scan/handover behavior. User-requested
disconnect/radio OFF and an active owned hotspot remain protected by existing
ownership checks. The timer's `ExecStartPre` also starts the short portal
service as a wake-time safety net, even if dispatcher signals were missed.
The Openbox hook checks once when its graphical session starts.

The native `reconcile.py` still owns the same eight installed files. To upgrade
an **existing successful eight-file portal deployment** without overwriting
unrecognized local changes, use `pilot/wifi-portal-upgrade.py preflight`, then
`pilot/wifi-portal-upgrade.py apply` from the persistent experimental worktree.
It saves the old receipt, CLI and Openbox autostart; validates eight owned file
hashes and idle workers, stages a versioned reconcile backup, and prints a
guarded rollback command. No NetworkManager restart or saved-profile modification
is performed by the upgrade itself. Upgrading an older six-file installation
uses the separate first-install pilot instead.

The source tests are fixtures, not proof of real saved-network handover, captive
website rendering, sleep/resume operation or hotspot-ON coexistence. Those
remain required physical proofs before declaring this version GREEN.
