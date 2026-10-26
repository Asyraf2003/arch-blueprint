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

Use fresh NM AP/LastScan/last-seen evidence first. Request a scan only when the
cache exceeds 90 seconds and the last explicit request was at least 120 seconds
ago. Timer wakeups still perform a short inspection; adaptive evaluation reduces
scans and candidate work, not all wakeups. No battery/performance gain is claimed
without physical measurement.

The UI worker asks NM to validate the active Wi-Fi device, independently of
aggregate Ethernet/VPN connectivity. Reconnects and connectivity transitions
force checks. Cached FULL validation expires after 300 seconds; portal/unknown
states recheck about every 60 seconds. Unknown results have bounded short retry
attempts. Checks retain the existing IPv4 connectivity contract and depend on
the host's NetworkManager connectivity-check configuration.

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
journal phase. Inspect current native state, recover using the existing `wifi`
and `hotspot` commands as appropriate, and review ownership before resuming.
Never delete a journal or reset the radio merely to manufacture success.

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
Healthy selection may choose an eligible saved phone hotspot; review the block
list if a saved metered connection should not be used automatically.

Run offline fixtures explicitly (hyphenated filenames are not unittest discovery
modules):

```sh
python3 tests/test-wifi-smart.py
python3 tests/test-wifi-smart-v2.py
python3 tests/test-wifi-portal.py
python3 tests/test-wifi-smart-deploy.py
python3 tests/test-wifi-portal-rollout.py
python3 tests/test-wifi-portal-upgrade.py
```

Real captive login/expiry, cross-SSID throughput, failed-candidate restoration,
hotspot-ON coexistence, sleep/resume and next-boot behavior need operator trials.
Secure saved approval does not prove WAN availability or prevent a compromised
trusted AP; NM validation endpoints may also be blocked or misleading.

## Upstream behaviors adapted

[AOSP network selection](https://source.android.com/docs/core/connect/wifi-network-selection)
informs throughput estimates, signal saturation, reliability and switching
hysteresis. [Windows NCSI](https://learn.microsoft.com/en-us/windows-server/networking/ncsi/ncsi-frequently-asked-questions)
informs event-triggered validation and captive-login prompting.
[libnm AP validation and bitrate](https://networkmanager.dev/docs/libnm/latest/NMAccessPoint.html)
and [enterprise validation settings](https://networkmanager.dev/docs/libnm/latest/NMSetting8021x.html)
provide native security/measurement boundaries.
[libnm activation requests](https://networkmanager.dev/docs/libnm/latest/NMClient.html#nm-client-activate-connection-async)
provide the request's ActiveConnection identity; request acceptance is not
completed association. These are adapted design ideas;
this host policy does not claim to reproduce Windows or Android's algorithms.
