# Smart Wi-Fi V2 — UM3406GA

NetworkManager remains the connection authority. The existing `wifi` CLI,
oneshot workers, dispatcher, timer, handover journal and hotspot coordinator
remain in use. No speedtest, credential store, resident Python watcher, new
package, profile reprioritization or NetworkManager restart is added.

See `CURRENT_STATE.md` for the operational checkpoint and physical proof gaps.
Fixture success does not establish live Wi-Fi, browser or recovery behavior.

## Eligibility before performance

V2 considers visible saved profiles across SSIDs, including healthy connections
outside the original `Wifi deket` / `Wifi jauh` group. `groups` remains available
as legacy policy metadata. A V1 policy retains group-only healthy roaming.

Every V2 candidate and the current connection must pass the trust gate:

- saved infrastructure profile with `connection.autoconnect=true`;
- available on the onboard adapter and compatible with this exact AP according
  to libnm, including its SSID, BSSID restrictions, security and device settings;
- WPA2/RSN or WPA3 with a compatible saved PSK/SAE profile, or TLS/PEAP/TTLS
  enterprise Wi-Fi with CA trust and a configured server domain identity;
- no `trust.blocked_ssids` match.

Saved open/OWE profiles require explicit approval in `trust.open_bssids`, using
objects with `ssid` and `bssid` fields. The default list is empty. Such a pin is
operator approval, not cryptographic AP authentication; BSSIDs can be spoofed.
WEP, WPA1-only APs and profiles forced to WPA1 are excluded. Suite-B requires
EAP-TLS. No visible unsaved AP is ever enrolled.
Autoconnect-disabled/manual profiles remain under native/manual control.
Portal detection and browser login still work on a manually selected open AP.

Identical SSIDs with different security are assessed per AP. Distinct saved
security profiles can coexist; if multiple saved profiles fit one AP, that AP
is excluded rather than choosing an ambiguous approval. AP security and profile
identity are checked again before pausing the hotspot and before activation.
Within one profile, BSSID roaming remains NetworkManager's responsibility.

Known metered networks are excluded from healthy discretionary switching by
default, while saved metered fallback remains allowed during an outage. The
`cost` policy makes both choices explicit. Native saved-profile and device
metering are used; recently learned device hints are AP/profile-specific and
expire with history. An unlabelled hotspot cannot be identified in advance.
If NM identifies a candidate as metered after association or validation, restore
the previously healthy connection and retain that cost evidence. No profile's
native metered setting is changed.

## Performance evidence and ranking

Trust is mandatory eligibility, never a score bonus. Eligible candidates are
ranked by a performance value, with signal/band quality breaking ties:

1. Fresh observed Internet download/upload history when available. A weighted
   geometric value gives download weight 0.65 and upload weight 0.35, so upload
   limitations still matter. Measurements are smoothed equally with the prior
   observation, expire after seven days and are never copied between BSSIDs,
   security modes, UUIDs or changed saved profiles.
2. Without Internet history, an explicitly labelled **link estimate** uses the
   AP's advertised maximum bitrate, capped normalized signal and a conservative
   utilization factor. Missing bitrate falls back to a band heuristic. This is
   neither negotiated throughput nor a measurement of Internet capacity. A
   measured healthy connection is not displaced by an unmeasured PHY promise.
3. Recent native connection/Internet successes and failures, plus signal swing
   across distinct scans, reduce unreliable or volatile candidates' values.
   Signal saturates at good quality; additional RSSI alone cannot beat a large
   measured performance advantage. NM strength is 0–100 quality, not raw dBm.

Healthy switching requires at least 20% and three units of improvement in the
performance value, minimum signal 35, and two distinct fresh scans confirming
the same profile/BSSID/security. Confirmation expires after a long gap.
During an Internet outage, signal 20 is allowed and the advantage threshold is
waived; trust, confirmation, backoff, portal lock and ownership checks remain.
6 GHz candidates are eligible, subject to native/regulatory/hotspot constraints.

No automatic benchmark runs. After measuring a real Internet transfer on the
active trusted network, an operator may import its download/upload Mbps:

```sh
~/bin/.wifi-smart/helper record-throughput 80 20
~/bin/.wifi-smart/helper inspect
```

The import validates the active connection and native Internet status, rejects
invalid numbers, and stores only numeric evidence under a private AP/profile
hash. It trusts the operator's measurement provenance: do not enter link rates
or LAN transfer rates. Interface byte counters are not used as WAN evidence.
History is bounded to 128 entries in the existing private 0600 state journal;
only this evidence survives a boot. Transaction, scan and activation ownership
remain boot-bound. Inspect labels observed Internet data separately from link
estimates. With no measurements, V2 makes heuristic choices, not verified claims
about the fastest Internet service. Endpoint-aware automatic collection and
exploratory benchmarking are outside this increment.

## Events, cost and captive login

Dispatcher connection/connectivity events start the user gate and portal service.
The V2 gate starts a bounded evaluation immediately. The existing 60-second
timer provides wake/missed-event coverage, without a resident worker. Stable
healthy networks evaluate alternatives about every 300 seconds; a signal change
of 10, a link-rate fall of 25%, pending confirmation or an outage accelerates
evaluation. A new activation settles for 120 seconds.

A healthy connection carrying at least 16 packets/second defers discretionary
scanning and handover until idle. This protects working calls/transfers and
discards stale confirmations; outages and portal validation still take priority.
Packet counters measure activity only and never become Internet speed evidence.
Samples are bound to the activation/AP, expire after 180 seconds, and reset on
counter reset or reconnect. No new polling process is added.

Use fresh NM AP/LastScan/last-seen evidence first. Request a scan only when the
cache exceeds 90 seconds and the last explicit request was at least 120 seconds
ago. Timer wakeups still perform a short inspection; adaptive evaluation reduces
scans and candidate work, not all wakeups. No battery/performance gain is claimed
without physical measurement.

The UI worker asks NM to validate the active Wi-Fi device, independently of
aggregate Ethernet/VPN connectivity. Reconnects and connectivity transitions
force checks. Cached FULL validation expires after 300 seconds; portal/unknown
states recheck about every 60 seconds. Unknown results have bounded short retry
attempts. Native IPv4 and IPv6 results are evaluated independently: FULL on
either family validates Internet; PORTAL applies only when neither family is
FULL. This avoids unnecessary login/switching on IPv6-only working Internet.
If NM's checker is disabled or unavailable, automatic optimization stays
native-only and never treats the missing checker as an outage to roam through.

An active PORTAL state locks automatic handover until Internet succeeds or
`wifi portal skip` explicitly dismisses that exact activation. No login timeout
or performance score overrides this lock. A verified FULL state clears the skip
and ends the episode; later expiry or reconnection can begin a new episode.

One automatic browser launch request is journalled before execution per episode.
Duplicate events, transient unknown states, worker failure and a timed-out launch
cannot create repeated automatic tabs. No GUI session defers the attempt. A
failed launch notifies Dunst and requires explicit `wifi portal open` to retry;
this manual command also resumes a skipped login and marks it handled for the
automatic worker. `wifi portal` prints the ordinary HTTP trigger and clickable
terminal link. Brave uses a normal tab in a transient user service; existing
tabs remain open. A launch request is not proof of rendering or successful login.
No portal usernames/passwords, cookies or session tokens are read or stored,
and authentication is never bypassed. FULL/unknown validation cache records do
not masquerade as opened-browser markers if the source is rolled back to V1.

## Ownership and failure recovery

The existing private handover lock and journal-before-mutation protocol remain.
Current UUID, activation path, device, BSSID, security and NO_SECRETS saved-profile
hashes guard takeover. Native generated timestamps and seen BSSIDs do not change
profile identity. Radio OFF, explicit disconnect, foreign/manual activation,
changed recovery profiles and incomplete transactions refuse blind restoration.

Activation uses libnm's saved-profile request for the exact AP. The returned
ActiveConnection path is journalled before waiting for association and IP setup;
the request and completion share a 25-second budget. The worker checks that
activation, AP/security and profile identity again after Internet validation and
hotspot restoration. Reconnecting manually to the same UUID creates a different
activation and cannot authorize rollback over the operator's choice. Restoration
records its own activation before validation; unknown activation ownership or
changed profiles stops recovery rather than guessing.

After a switch or successful restoration, wait 300 seconds. Failed profiles
retain the original 900-second backoff, including V1 state across an upgrade or
rollback. Candidate Internet failure restores the original profile/BSSID and
owned hotspot with bounded waits; a previously healthy connection must recover
Internet. An originally offline link is restored as a link. A candidate portal
is accepted only when the original connection had no verified Internet, then
its own browser flow runs. Hotspot preflight, existing credentials/owner/lock,
channel restrictions and scoped Docker forwarding remain with `hotspot`.

Interrupted or failed recovery stops automatic checks and reports the private
journal phase. An interrupted V2 worker also has a local `ExecStopPost` rescue;
it runs under the user service manager even if the terminal or cloud connection
is unavailable. It permits one bounded Wi-Fi-only restoration when the original
hotspot was OFF, the NM D-Bus instance/profile/AP security and exact activation
ownership still match, and the transaction is at most 360 seconds old. A stale
scan is refreshed under the same ownership checks. Radio OFF, manual activation,
changed/missing profiles, a new hotspot, old journals and backend restart refuse
rescue. It never pauses or recreates a hotspot after worker death.

The worker budget is 240 seconds; local stop-post has 150 seconds for its bounded
checks/restoration. Successful rescue revalidates previously healthy Internet
and leaves automatic Wi-Fi inhibited for inspection; failed rescue is not retried.
Normal completed stop-post does not construct an extra NM client. Inspect native
state and the journal before explicitly resuming. Never delete a journal or reset
the radio merely to manufacture success. This is not a guarantee that an absent
AP or upstream Internet can be restored.

## Deployment and validation

The managed bundle remains the same eight files. The reconciler parses helper,
portal and policy sources before payload writes; owned-file hashes, drift,
symlinks, quiet workers, backups and guarded rollback remain in force.

```sh
python desired/host/zenbook/wifi-smart/reconcile.py apply
python desired/host/zenbook/wifi-smart/reconcile.py verify
python desired/host/zenbook/wifi-smart/reconcile.py enable
```

These are explicit deployment operations, not test commands. Apply requires a
disabled deployment and idle workers. Reconstruction installs/enables only a
fully absent deployment with no prior receipt; existing deployments verify only,
preserving enable/disable state. Disable persists inhibition before stopping the
timer, so dispatcher events cannot reactivate it. No NM profile or password is
changed. Rollback restores only owned files after verifying deployed hashes.

For an existing eight-file portal deployment, the guarded
`pilot/wifi-portal-upgrade.py preflight|apply` path preserves the previous bundle
receipt, CLI and Openbox bytes and prints its rollback command. Keep that
experimental worktree and its snapshot available. The older six-to-eight rollout
is a separate first-install path. Do not apply either during source validation;
review current drift, trust policy and recovery artifacts before live rollout.
Review native metering, cost policy and the block list before rollout, especially
for saved hotspots whose cost is not advertised until after association.

Run offline fixtures explicitly (hyphenated filenames are not unittest discovery
modules):

```sh
python3 tests/test-wifi-smart.py
python3 tests/test-wifi-smart-v2.py
python3 tests/test-wifi-smart-proof.py
python3 tests/test-wifi-smart-rescue.py
python3 tests/test-wifi-smart-trial.py
python3 tests/test-wifi-portal.py
python3 tests/test-wifi-smart-deploy.py
python3 tests/test-wifi-portal-rollout.py
python3 tests/test-wifi-portal-upgrade.py
```

Collect private native evidence from the host terminal without changing profiles,
starting services, requesting scans or deploying:

```sh
python3 pilot/wifi-smart-proof.py
```

After an authorized upgrade, `--refresh --observe-seconds 480` requests one native
Internet check and passively records real activations for up to eight minutes.
The observer never forces handover. Its private `proof.json` records source and
receipt identity, checker availability, scan freshness and actual transitions.
A successful owned handover requires matching native old/target activations and
an in-window worker journal; restoration also requires observing the target.
Stale success markers and manual reconnections cannot manufacture new proof.
Zero observed transitions is reported as zero. Captive-page rendering and actual
login still need operator observation; no form, password, cookie or page is read.

For a guarded native trial that does not deliberately switch Wi-Fi, run from the
repository root in the host terminal:

```sh
systemd-run --user --collect --unit=blueprint-wifi-v2-trial \
  --property=Type=exec --property=RuntimeMaxSec=600 \
  /usr/bin/python3 "$PWD/pilot/wifi-smart-trial.py" \
  --upgrade --seconds 180 --enable-if-keep
```

This one-off local service survives loss of the terminal/cloud connection. It
uses the guarded eight-file upgrade with automatic selection initially held,
preserves matching CLI/Openbox bytes, and executes the real V2 evaluation in a
private shadow journal. The shadow boundary blocks activation and hotspot pause;
it can perform bounded native connectivity/scan checks. Connection identity is
checked every three seconds; evaluation runs about every minute. Manual takeover
or changed inhibition is preserved. Normal optimization is enabled only after a
fresh healthy KEEP assessment, with no earlier switch proposal. Otherwise it
stays held. Omit `--enable-if-keep` to leave it held deliberately. Actual trial
errors attempt guarded file rollback; the trial never forces a Wi-Fi restoration.
Manual connection changes during upgrade, observation or enablement preserve
the operator's choice and leave automation held instead of restarting the
previous automatic engine. Its private JSON proof and rollback path are printed
in the user journal.

Busy traffic can legitimately leave the trial held without a fresh KEEP. After
an already verified upgrade, resume shadow observation without `--upgrade`:

```sh
systemd-run --user --collect \
  --unit=blueprint-wifi-v2-observe \
  --property=Type=exec --property=RuntimeMaxSec=600 \
  /usr/bin/python3 "$PWD/pilot/wifi-smart-trial.py" \
  --seconds 420 --enable-if-keep
```

This continues the existing hold and performs no file upgrade or forced
handover. If no fresh healthy KEEP is obtained, automatic optimization stays
held. A completed shadow trial is distinct from observing normal optimization
or a physical handover.

Real captive login/expiry, cross-SSID throughput, failed-candidate restoration,
hotspot-ON coexistence, sleep/resume and next-boot behavior need operator trials.
Secure saved approval does not prove WAN availability or prevent a compromised
trusted AP; NM validation endpoints may also be blocked or misleading.

## Upstream behaviors adapted

[AOSP network selection](https://source.android.com/docs/core/connect/wifi-network-selection)
informs throughput estimates, signal saturation, reliability and switching
hysteresis. [Windows NCSI](https://learn.microsoft.com/en-us/windows-server/networking/ncsi/ncsi-frequently-asked-questions)
informs event-triggered validation and captive-login prompting.
[NCSI connectivity](https://learn.microsoft.com/en-us/windows-server/networking/ncsi/ncsi-overview)
also informs the either-family Internet rule. AOSP's sufficient-traffic guard
informs deferring healthy handovers while busy.
[libnm AP validation and bitrate](https://networkmanager.dev/docs/libnm/latest/NMAccessPoint.html)
and [enterprise validation settings](https://networkmanager.dev/docs/libnm/latest/NMSetting8021x.html)
provide native security/measurement boundaries.
[libnm activation requests](https://networkmanager.dev/docs/libnm/latest/NMClient.html#nm-client-activate-connection-async)
provide the request's ActiveConnection identity; request acceptance is not
completed association. These are adapted design ideas;
this host policy does not claim to reproduce Windows or Android's algorithms.
