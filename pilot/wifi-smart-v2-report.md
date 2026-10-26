# Smart Wi-Fi V2 validation — 2026-10-26

V2 is installed and **enabled on the actual Arch host**. The user gate is
persistently enabled for login, the adaptive timer is active and the hold is
absent. Earlier safety trials left it held; the operator subsequently requested
immediate normal activation. This report records observed evidence;
`CURRENT_STATE.md` owns the current operational checkpoint.

The installed eight-file bundle is the tested V2 source from `4371e39`.
`a6509f5` adds the tested manual-takeover correction to the host trial without
changing that installed bundle. Development PR #193 and issue #61 track the work.

## Files changed

The following files describe the original Wi-Fi increment. Subsequent main
integration also preserves the existing guest/desktop contracts and brings the
other explicitly requested source-branch features. Other worktrees and the
current live services were not modified during main integration.

| Area | Files |
| --- | --- |
| Engine | `desired/host/zenbook/wifi-smart/helper`, `policy.json`, `portal` |
| Existing lifecycle | `desired/host/zenbook/wifi-smart/blueprint-wifi-smart.service`, `blueprint-wifi-smart-gate.service`, `blueprint-wifi-smart.timer` |
| Deployment | `desired/host/zenbook/wifi-smart/reconcile.py`, `pilot/wifi-portal-upgrade.py` |
| Native evidence and trial | `pilot/wifi-smart-proof.py`, `pilot/wifi-smart-trial.py` |
| Tests | `tests/test-wifi-smart.py`, `test-wifi-smart-v2.py`, `test-wifi-smart-proof.py`, `test-wifi-smart-rescue.py`, `test-wifi-smart-trial.py`, `test-wifi-portal.py`, `test-wifi-smart-deploy.py`, `test-wifi-portal-upgrade.py` |
| CI and documentation | `.github/workflows/wifi-smart.yml`, `desired/host/zenbook/wifi-smart/README.md`, `CURRENT_STATE.md`, this report |

The unchanged portal service and root dispatcher remain part of the existing
eight-file deployment. The public Wi-Fi CLI and matching Openbox startup bytes
were preserved during the native upgrade.

## Features and evidence

| Behavior | Automated evidence | Native evidence |
| --- | --- | --- |
| Trust before performance, all eligible saved SSIDs, BSSID/security matching | V2 eligibility, ambiguity and security fixtures | Trusted active AP and2 eligible saved-profile alternatives found in a fresh native scan cache; no transition observed |
| Download/upload history before signal, distinct PHY estimates, reliability and stability | Ranking, expiry, provenance and hysteresis fixtures | No WAN speed measurement or speed improvement claimed |
| Adaptive evaluation and protection of healthy transfers | Packet-counter resets/expiry, scan cadence, confirmation/cooldown fixtures | Safety trials returned SETTLING then BUSY_HEALTHY; normal gate/timer subsequently activated and V2 worker completed SETTLING |
| Per-device IPv4/IPv6 Internet validation and checker availability | Dual-stack and checker-disabled fixtures | Native connectivity remained FULL throughout both trials |
| Captive detection, one browser attempt per episode, login/reconnect/expiry validation | Portal state-machine and launch fixtures; no credential collection | Fresh V2 captive-page/login evidence pending |
| Manual takeover, portal lock, cooldown and rollback | Recovery and portal fixtures; old trial fails two new takeover regressions, corrected trial passes | Exact active connection unchanged during both trials |
| Independent local recovery after abrupt worker death | Real SIGTERM of a process plus a second process using simulated NM; ownership/security/lease refusal cases | Completed stop-post entrypoint passed without constructing NM; physical rescue untested |
| Existing deployment, backup and source integrity | Receipt/drift/startup/rollback fixtures | Guarded host upgrade PASS; all8 assets match source bytes, modes and receipt |

NetworkManager remains the connection authority. No continual speedtests or new
permanent daemon were introduced. The existing timer and dispatcher retain their
roles; the trial is a bounded transient user service.

## Test results

| Suite | Passed |
| --- | ---: |
| `test-wifi-smart.py` | 29 |
| `test-wifi-smart-v2.py` | 74 |
| `test-wifi-smart-proof.py` | 6 |
| `test-wifi-smart-rescue.py` | 15 |
| `test-wifi-smart-trial.py` | 13 |
| `test-wifi-portal.py` | 27 |
| `test-wifi-smart-deploy.py` | 11 |
| `test-wifi-portal-rollout.py` | 4 |
| `test-wifi-portal-upgrade.py` | 10 |
| `test-hotspot.py` | 15 |
| **Total** | **204** |

The changed trial suite was rerun after the correction. The other191 results
apply to unchanged source and were reused. Python/JSON/Bash syntax and whitespace
checks passed. Local logs: `/tmp/smart-wifi-v2-proof.ksz92v9f` and
`/tmp/wifi-trial-guards-aobb9__n`. The latter records both expected failures on the
previous trial and all13 passing tests on its correction.

GitHub Actions minutes are exhausted; earlier cloud jobs were blocked before
steps started. No cloud-CI success is claimed. Publication uses local commands;
further commits carry `[skip ci]`.

## Native trial results

| Trial | Duration | Internet FULL samples | Active identity | Requested activation | Automatic V2 |
| --- | ---: | ---: | --- | ---: | --- |
| Guarded upgrade | 180s | 61/61 | Unchanged | 0 | HELD |
| Shadow continuation | 420s | 141/141 | Unchanged | 0 | HELD |

These are600 seconds of sampled observation across two trials. They do not prove
that no sub-sample outage occurred. Original/final UUID, BSSID, activation path,
security/profile identity and NM instance matched. No deliberate Wi-Fi
disconnection, candidate activation or failure injection was performed.

Both trials completed PASS for their safety contract. Both recorded
`fresh_healthy_keep=false` and `enabled=false`: busy protection prevented
alternative evaluation at that stage. A separate five-second readonly counter observation
measured50.2 radio packets/s, exceeding the16pps activity threshold. Packet and
byte counters describe radio activity, not Internet throughput.

Private native artifacts remain on the host; network identifiers and credentials
are excluded from this report:

- `/tmp/wifi-safe-trial-t485r882/proof.json`
- `/tmp/wifi-safe-trial-8_140b6x/proof.json`
- `/tmp/wifi-safe-trial-8_140b6x/traffic-observation.json`

The guarded rollback snapshot is
`~/.local/state/arch-blueprint/wifi-portal-upgrade/backup-jy4lu6x9`, with bundle
backup `~/.local/state/arch-blueprint/wifi-smart/deploy/backup.rpbnp8oi`.

## Normal activation and persistence

After the trials, the operator requested immediate activation without waiting
for quiet traffic and executed the canonical `reconcile.py enable` on the host.
Evidence `/tmp/wifi-native-proof-xs0q79_5/proof.json` records native access PASS,
source identity verified before/after collection,8/8 source/receipt matches,
active timer, Internet FULL and a fresh cache with2 eligible saved-profile
alternatives. No owned transition was observed.

Direct filesystem verification confirms no inhibition flag and the canonical
gate symlink in `~/.config/systemd/user/default.target.wants/`. Host CLI reports
gate `enabled` and timer `active`. At17:57:15+08:00 the actual journal records
`WIFI_SMART_TIMER=ACTIVE_WIFI`, starts the real V2 worker and completes SETTLING.
This is normal activation evidence on Arch, rather than a fixture or VM run.

The gate starts at user login and reacts to native dispatcher events.
NetworkManager retains boot-time connection authority. The gate is oneshot,
so its inactive state after successful completion is expected; the timer remains
active while Wi-Fi is connected. Actual reboot behavior still needs observation.
Current negotiated PHY585Mbps does not establish Internet throughput improvement.

## Remaining gaps and rollout risks

- Normal activation is proven. An actual quiet-traffic evaluation/KEEP and
  subsequent selection behavior still need observation; no threshold was lowered
  to obtain a passing result.
- Cross-SSID handover, actual failed-candidate rescue, new captive login/expiry,
  hotspot-ON coexistence, suspend/resume and boot acceptance are unproven on this
  V2 build. They have fixture coverage and require separate observed evidence.
- WAN history uses explicit trusted observation imports. No actual before/after
  download/upload improvement or battery/CPU improvement was measured.
- Background traffic above16pps can delay discretionary optimization for a long
  time. This was observed; no threshold was reduced merely to pass the trial.
- Real switching can interrupt traffic. Recovery is bounded and refuses manual,
  radio, AP/profile/security or NM-owner changes; it cannot guarantee restoration
  when the original AP or Internet is unavailable. Abrupt-worker rescue with the
  hotspot ON remains excluded.
- Saved approval does not prove WAN availability. Review profile trust, open/OWE
  pins, enterprise verification and metered policy before broader use. NM
  connectivity endpoints can be blocked or misleading.

The sandbox cannot access the host NM/systemd bus. Operator-launched native jobs
supplied the actual evidence. The host verified root dispatcher ownership; the
sandbox maps that owner to uid65534. Its ownership-check error is not evidence of
host file drift.

## Integration into the main blueprint

The operator explicitly requested all features from the source branch to be
integrated into main, with one changed file per commit. The integration starts
at main `67a90b5` and uses feature source `7373627`; it preserves main's guest,
shared Openbox startup, PC/Copilot controls and extended wallpaper CLI.

The host reconciler includes Fokus/audio components and Wi-Fi `reconstruct`.
On fresh Wi-Fi reconstruction, all eight assets are materialized and the login
gate enabled; later applies preserve explicit holds. Native package and CLI
staging supplies the hotspot coordinator and its dependencies. Owner feature
commands are classified private for guest sessions. The existing Nakal/cycle
wallpaper behavior remains intact, and the wallpaper materializer now supplies
all three artworks with compatibility for earlier five-asset rollback receipts.

Main integration validation: **483 local tests PASS across30 suites**. This
includes the original Wi-Fi/hotspot cases,8 fresh blueprint integration tests,
37 guest contracts, other feature suites and4 wallpaper materialization/rollback
cases. Full logs are under `/tmp/zenbook-features-main-proof-r2y06chh`; the four
wallpaper tests ran separately after their materializer adjustment. Python,
JSON, Bash and whitespace checks passed. Native Linux guest namespace tests
were not rerun in this restricted sandbox; no extra physical device acceptance
is inferred from these source-integration tests. No cloud Actions minutes are
used; publication commits include `[skip ci]`.
