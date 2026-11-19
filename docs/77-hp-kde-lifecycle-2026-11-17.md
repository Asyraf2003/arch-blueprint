# Zenbook ↔ POCO F6 KDE Connect / scrcpy lifecycle (2026-11-17)

## Goal dan owner
- CLI `hp kde on|off|status`: background KDE Connect untuk perangkat paired (clipboard, notifikasi, transfer). Tidak membuka mirroring.
- `hp hub`: KDE Connect app/settings. `hp wireless ...`: kontrol mirroring via Wi-Fi. Copilot + H hanya toggle mirroring.
- Login Openbox memulihkan KDE background ON; perubahan PC mode menerapkan kebijakan background ON tanpa override manual permanen.
- **KDE pairing** dan **ADB pairing** berbeda; KDE reachable tidak mengaktifkan Android Wireless Debugging secara otomatis.
- Jangan menggunakan endpoint ADB historical atau perangkat lain tanpa validasi KDE device ID yang sudah bound dan autentikasi ADB.

## Evidence asli dari host (tidak dipalsukan)
- Arch `kdeconnect 26.08.3-2`, `scrcpy 5.0.1-1`, `android-tools 37.0.0.p1-1`, `avahi 1:0.9rc5-2`.
- KDE Connect paired ke POCO F6, namun `kdeconnect-cli -a` sempat melaporkan 0 perangkat. `--refresh` juga sempat 0.
- Setelah intervensi, pada 21:13:49 proses `/usr/bin/kdeconnectd` PID 100503 aktif dan inode proses cocok dengan inode executable terpasang. TCP/UDP port 1716 listening, Avahi dan Bluetooth active, sistem firewalld/nftables/ufw inactive pada pemeriksaan sebelumnya.
- Journal 21:15:03 `Error sending UDP packet: QAbstractSocket::NetworkError` berdekatan dengan perpindahan Wi-Fi. Pada 21:15:04 KDE log `new capabilities for "POCO F6"`, sehingga setidaknya satu sesi komunikasi terjadi; **belum** membuktikan sesi stabil, ADB paired, atau mirroring.
- NetworkManager berganti koneksi/lease dalam satu menit: `172.18.20.69` (21:14) → `192.168.11.237` (21:15), pernah juga `172.30.20.37` di Wi-Fi lain. Endpoint ADB tersimpan `192.168.11.38` adalah historical, bukan bukti IP HP saat ini. Tanpa SSID/IP Android aktual, isolasi AP dan routing lintas VLAN tetap GAP.
- Pada eksekusi awal `hp kde off`, guard `(proc/PID/exe).resolve() == /usr/bin/kdeconnectd` menolak proses. Ini dapat terjadi ketika file binary pacman diganti namun proses lama masih hidup dengan suffix kernel ` (deleted)`; **hipotesis** terhadap kejadian tersebut karena PID lama sudah hilang sebelum audit. Error guard yang terlalu rigid nyata sebagai bug, penyebab pastinya belum dibuktikan.
- Ada log dbus-broker `Ignoring duplicate name ...` akibat override D-Bus milik user ketika OFF. Pada inspeksi berikutnya override pengguna tidak ada dan KDE daemon berjalan; jangan infer bahwa OFF berhasil.

## Source verification
- Tag KDE `v26.08.3`, `cli/kdeconnect-cli.cpp`: output reachability berformat `- Name: DEVICEID on IP via LAN (paired and reachable)`. Regex `kde_devices` saat ini sesuai format versi terpasang. Jangan mengganti parser hanya karena output upstream `master` mungkin berbeda.
  https://github.com/KDE/kdeconnect-kde/blob/v26.08.3/cli/kdeconnect-cli.cpp
- Arch package: system XDG autostart `/etc/xdg/autostart/org.kde.kdeconnect.daemon.desktop`, D-Bus activation `/usr/share/dbus-1/services/org.kde.kdeconnect.service`, executable native `/usr/bin/kdeconnectd`.
  https://archlinux.org/packages/extra/x86_64/kdeconnect/files/
- scrcpy official: Wi-Fi via Android 11+ Wireless Debugging memerlukan pairing/authorization dan port koneksi yang mungkin berubah. Tidak ada janji PC bisa memaksa Wireless Debugging aktif setelah HP restart.
  https://github.com/Genymobile/scrcpy/blob/master/doc/connection.md

## Implementasi kandidat PR #399
1. `hp-kde` mengizinkan kernel-proven native executable `/usr/bin/kdeconnectd` atau `/usr/bin/kdeconnectd (deleted)` dan menolak path executable asing. Preflight identitas sebelum menulis mask XDG/D-Bus OFF. Terminate dengan PIDFD.
2. `openbox/autostart` menjalankan `hp kde on` asynchronous pada login tanpa membuka jendela mirroring.
3. `hp-wireless` mempertahankan validasi ID KDE + ADB, melakukan satu refresh KDE serta polling bounded bila HP belum reachable setelah perubahan jaringan; tidak fallback ke IP stale.
4. Tes mock mencakup native deleted process, preflight, boot startup, retry discovery dan penolakan endpoint tak tepercaya.


## Runtime proof 2026-11-17 (new)
- Operator fast-forward branch from `6b9c41b` to `4bc6a9e` without touching unrelated audio modifications.
- Native test suites: `tests/test-hp-kde-controls.py` **10 PASS** and `tests/test-hp-wireless-discovery.py` **7 PASS**.
- Actual CLI `hp kde off` → `KDE_BACKGROUND=OFF`; `hp kde status` → OFF / pairing preserved.
- Actual CLI `hp kde on` → `KDE_BACKGROUND=ON`; `hp kde status` → ON / pairing preserved.
- Immediately after ON, `LC_ALL=C.UTF-8 kdeconnect-cli -a` → `0 devices found`. Therefore service lifecycle is **verified**, but Android↔PC reachability is **still not verified**. No justification to reset pairing, bypass device identity, or claim scrcpy works.
- Next evidence needed from POCO F6 itself: current Wi-Fi SSID and local IPv4; KDE Connect Android paired/visible state. PC and phone should be on a network permitting peer-to-peer TCP/UDP communication; same SSID alone may not guarantee LAN reachability if AP isolation is enabled.

## Runtime proof 2026-11-18: ADB mDNS gap independently isolated
- KDE Connect lists bound POCO F6 as `192.168.11.45`, `paired and reachable`; Zenbook stays `192.168.11.237/24`.
- ADB server `37.0.0p1` `mdns_enabled=true`, `mdns_backend=LIBADBMDNS`, yet `adb mdns services` prints an empty service list after reboot; `adb devices -l` empty.
- On the same host/interface, `avahi-browse -rp _adb-tls-connect._tcp` **successfully resolves** `Android-4.local;192.168.11.45;35771`, including one IPv4 and one IPv6 listing. The `35771` port is the current connection port, **not** a pairing port.
- Proven root of the recovery failure: `hp-wireless` previously used only `adb mdns services` after the saved ADB port changed. That discovery provider can return zero results even though Avahi (already running and installed) sees the current port.
- Implementation: add one bounded `avahi-browse -r -p -t -4 _adb-tls-connect._tcp` lookup per Copilot+H discovery attempt; accept only IPv4 port advertised for KDE-verified IP, then require existing ADB TLS pairing and persist only after an authenticated connection. Do not unpair, scan ports, or assume Avahi output is trust.
- Mock regressions cover real Avahi output, empty ADB mDNS fallback, IP mismatch rejection, ADB unpaired rejection, missing Avahi, and timeout.
- **Pending physical proof:** user must update branch and verify `Copilot + H` works after restart while Android Wireless Debugging remains ON. Android may disable Wireless Debugging after reboot and no PC script can bypass that platform authorization.

## Runtime verification: Avahi fallback after reboot (2026-11-18)
- Operator fetched branch update `4bc6a9e..1e01f21` on Zenbook, without altering unrelated live audio changes.
- `python3 -B tests/test-hp-wireless-discovery.py`: **11 tests PASS**.
- With KDE paired/reachable and ADB's built-in mDNS empty, direct `hp wireless on` returned **`HP_WIRELESS=ON`**, without `setup` or new pairing.
- This is a **real-host success proof** of Avahi-driven ADB endpoint recovery, not merely mocked unit coverage.
- Still **pending**: cold boot of both Zenbook and POCO, verify Android Wireless Debugging remains enabled, then direct Copilot + H launch without manual setup. Android may require device-side consent after reboot; do not bypass or misrepresent that.
- Still **pending**: PR promotion to `main` after acceptance and normal CI review.

## Acceptance yang masih wajib
- Ambil branch PR di Zenbook; tes `test-hp-kde-controls.py` dan `test-hp-wireless-discovery.py` harus PASS.
- `hp kde off; hp kde status; hp kde on; hp kde status`: verifikasi daemon benar-benar OFF → ON, D-Bus mask pulih, pairing tetap tersimpan. Jangan unpair.
- Dengan POCO di jaringan yang saling terjangkau dan Wireless Debugging aktif, `kdeconnect-cli -a` harus melihat device paired+reachable. `adb mdns services` dan ADB auth perlu dibuktikan aktual.
- Copilot + H harus membuka → menutup → membuka lagi di sesi desktop, `hp hub` membuka pengaturan. Uji ulang setelah relogin/reboot untuk klaim autostart.
- Jika PC dan HP berada di VLAN berbeda/AP isolation atau Android debugging OFF, PC tidak dapat secara aman mengarang koneksi. Laporkan kondisi jaringan/ADB yang sebenarnya sebagai external prerequisite.

## CI di branch (sebagian belum GREEN)
- Worktree & MYPC regressions sempat PASS. Tes simulasi bukan proof hardware.
- Ephemeral guest failure sebelumnya: shell test mengasumsikan PATH tanpa inherited `/home/asyraf/.local/bin` (tidak diubah scope HP).
- Bounded Wi-Fi SmartConnect test fixture missing canonical `scripts/setup-mypc-sync.sh` dalam temporary root (tidak diubah scope HP).

## 19 November 2026: failure after Wireless Debugging already ON
- Operator confirms Android Wireless Debugging is ON, and KDE Connect still communicates with POCO. Do not repeat device-side ON instruction as if it were unverified.
- Fundamental boundary: KDE identity/reachability != adbd TLS availability. Android's `adbd` chooses a dynamic TLS port and announces `_adb-tls-connect._tcp` via mDNS, independent of KDE. The original adapter treated a single Avahi snapshot and the first failed TLS attempt as terminal. That is a known source-code false-negative even when a transient ADB service becomes reachable soon afterward.
- Candidate fix on this branch: retry both mDNS providers within the existing bounded discovery window, retry the previously authenticated port on the *current KDE-identity-verified IP*, and retry a discovered but temporarily unready TLS endpoint after cooldown. Only ADB authorization permits connection; no guessing ports, KDE pairing reuse, cross-device fallback, ADB-server restart or Android-side trust mutation.
- Failure classification now distinguishes a missing mDNS advertisement (`KDE_ADB_DISCOVERY_MISSING`) from TLS connection/authentication failure (`KDE_ADB_UNAVAILABLE`), rather than incorrectly saying Android debugging must be OFF.
- Regression fixtures include delayed Avahi announcements, delayed adbd readiness, reuse of trusted historical port, and strict rejection of foreign IPs. **Still requires actual Zenbook/POCO runtime proof.** If both discovery providers remain empty with debugging ON, no PC-side retry can infer Android's randomly selected TCP port; diagnose Android adbd advertisement/network multicast or use a different explicitly authorized transport.

## Runtime root cause confirmed 19 November 2026 — invalid Avahi CLI option
- Real Zenbook output: KDE shows bound POCO reachable at `192.168.11.100`, route `192.168.11.100 dev wlp98s0 src 192.168.11.101`; ADB server reports LIBADBMDNS active, but `adb mdns services` and `adb devices` are empty. `systemctl is-active avahi-daemon` returns `active`.
- The actual diagnostic `avahi-browse -r -p -4 _adb-tls-connect._tcp` failed with **`invalid option -- '4'`** and exit 1. Canonical `hp-wireless` also invoked `avahi-browse -r -p -t -4 _adb-tls-connect._tcp`, then silently transformed nonzero return status into `[]`. The user-facing `KDE_ADB_DISCOVERY_MISSING` could therefore incorrectly report missing Android advertisements without a functioning independent Avahi provider.
- Arch upstream `avahi-browse(1)` and Avahi's `avahi-utils/avahi-browse.c` document `-r`, `-p`, `-t` but no `-4`: https://man.archlinux.org/man/avahi-browse.1.en ; https://github.com/avahi/avahi/blob/master/avahi-utils/avahi-browse.c . Parsed records explicitly label `IPv4` or `IPv6`; filter records after obtaining them, not with a nonexistent CLI flag.
- Fix: run `avahi-browse -r -p -t _adb-tls-connect._tcp`; parse only resolved `IPv4` records and only the currently KDE-ID-bound Android IP; preserve ADB TLS authentication. Avahi errors and timeouts now propagate as `AVAHI_PROVIDER_ERROR/TIMEOUT/MISSING` and become `KDE_ADB_PROVIDER_FAILED` rather than fabricated empty discovery. Empty successful output remains a genuinely empty provider result.
- Regression tests pin the supported CLI arguments, reject nonzero Avahi exit, distinguish absent service from broken provider, and ensure failure never results in adoption of other phones.
- **Still pending:** rerun tests and real `hp wireless on` on Zenbook with the corrected provider. This source defect is proven; Android-side mDNS availability and actual scrcpy mirroring are not yet proven. Do not reset pairing or change Android settings without new evidence.

## 19 November 2026 — acceptance failure after corrected Avahi provider
- Operator fast-forwarded to `115fcf2`; **17/17 mock regression tests PASS**, and `cmp -s ~/bin/hp-wireless desired/host/zenbook/bin/hp-wireless` passed in the chained command.
- `avahi-browse -r -p -t _adb-tls-connect._tcp` exited normally with no resolved service records; `hp wireless on` returned `KDE_ADB_DISCOVERY_MISSING`. This disproves the earlier assumption that the invalid `-4` option alone caused all remaining failures.
- Canonical stored ADB endpoint in Blueprint was `192.168.11.38:35879` while actual currently KDE-bound POCO IP is `192.168.11.100` (Zenbook `192.168.11.101`). ADB mDNS and valid Avahi both empty in the same failure scenario; Android Wireless Debugging toggle already confirmed ON by operator. Previously verified hardware success (Nov 18) does not imply current dynamic TLS service is still advertised.
- Upstream architecture: AOSP dynamically chooses adbd TLS port and announces `_adb-tls-connect._tcp` via mDNS; scrcpy itself uses ADB as transport. Without mDNS and without a port supplied by an authorized device-side source, KDE-known IP does not determine Android's current random port. More PC retry cannot fix missing information.
- **Decision:** do not patch more discovery loops, alter pairing or scan ports. Next decisive test: use the connection IP:port shown on the *main* Android Wireless Debugging screen, verify `adb connect IP:port` plus `adb -s IP:port get-state` while KDE remains reachable. On success, existing `hp wireless adopt IP:port` and `hp wireless on` can produce immediate screen proof; if discovery is still empty, investigate mDNS publication/multicast or require a deliberately authorized alternate mechanism. On failed direct connection, isolate Android adbd listener/TLS trust first. **Physical result pending**.

## 19 November 2026 — direct TCP test rejects live-configured port
- After failed mDNS/Avahi discovery with KDE-reachable POCO F6 `192.168.11.100`, the phone's Wireless debugging settings showed connection endpoints `192.168.11.100:37877` then `192.168.11.100:40257` in two user attempts. The initial shell prompts expected a numeric port only and incorrectly rejected full `IP:port` input; no `adb connect` was executed in those attempts.
- The subsequent explicit `adb connect 192.168.11.100:40257` returned `failed to connect ... Connection refused`; `adb -s ... get-state` reported `device not found`. No `hp wireless adopt` or `hp wireless on` success occurred. Direct TCP refusal cannot be caused by the Python mDNS parser, KDE binding, scrcpy display, or ADB TLS authorization. It means the endpoint was rejected at transport stage; exact cause (stale dynamic port, adbd listener inactive, policy REJECT) still unproven.
- Upstream AOSP `docs/dev/adb_wifi.md`: Wireless debugging TLS uses a random port with mDNS advertisement, independent of classical ADB TCP/IP (typically 5555). Official scrcpy `doc/connection.md`: USB-assisted `scrcpy --tcpip` can bootstrap classical TCP/IP mode, avoiding the random TLS-port discovery dependency while that mode remains active. This is an alternative path, not a promise of auto-recovery after phone reboot; it requires USB/bootstrap authorization and runtime proof.
- Architecture decision boundary: don't patch discovery retries further. Test the *alternate supported upstream transport* to determine whether reliable screen mirroring can work independently of the POCO Wireless debugging TLS service, before migrating the Copilot+H wrapper. If it succeeds, preserve KDE identity binding and ADB authorization; distinguish first-time USB bootstrap from future shortcut activation.

## Postmortem assistant debugging failure — 2026-11-19 (operator feedback; durable handoff)

**Outcome:** goal "Copilot + H reliably opens POCO F6 screen on PC over Wi-Fi" was **NOT ACHIEVED** despite repeated assistant patches, 16 then 17 passing mocked tests, multiple real Zenbook runtime failures, and added documentation. Do not misrepresent this sequence as a resolved feature.

**Assistant failure modes directly evidenced in this session:**
- Started at local error (ADB/mDNS) and assumed the KDE → ADB → scrcpy architecture should be retained, without first comparing practical global wireless-mirroring approaches against the operator's actual one-key UX goal.
- Treated plausible hypotheses (insufficient retry, stale endpoint ordering, Avahi fallback) as root causes and mutated scripts before enough causal evidence. Each patch moved code/test counts, not user acceptance.
- Wrote a mocked test that expected the nonexistent Avahi CLI flag `-4`; upstream CLI contract had not been checked. Subsequent mock PASS did not establish hardware behavior.
- Repeated user-known facts (Wireless Debugging already ON), proposed increasingly costly/manual workflows, incorrectly rejected the Android UI's `IP:port` entry as though only a port were valid, and redirected the wireless goal to USB instead of evaluating alternative wireless tools first.
- Accepted operator SOP verbally while continuing the same error → guess → patch → mock-PASS → runtime-FAIL pattern. This was an **assistant execution/process failure**, not unclear user requirements.
- The final TCP probe `adb connect 192.168.11.100:40257` returned `Connection refused`. It is only transport evidence at that moment, not proof that all wireless mirroring approaches are impossible or that a USB cable is required.

**Operator's debugging workflow (binding for future work on this boundary):**
1. Define **GOAL and acceptance behavior**, not a nearby error.
2. Compare the **global available approaches/tools (A/B/C)** and their limitations BEFORE assuming the current implementation is the correct approach.
3. Identify which approach the Blueprint actually uses; inspect **all relevant source/config/dependencies/runtime evidence/upstream contracts** sufficiently to make the architectural decision. Reuse valid earlier evidence.
4. Separate FACT / HYPOTHESIS / GAP; establish a **causal root cause** before mutation. If a gap changes the decision, gather the smallest decisive evidence in a batch; do not offload arbitrary repetitive probes onto the operator.
5. Choose the right architecture/fix; implement once on sufficient evidence, retain working components, test externally meaningful cases, then obtain **real-host goal proof**. If tests fail, fix from new evidence without reopening completed discovery.
6. **Do not measure success by commits, number of test cases, or mock PASS**; do not expand scope, propose cables, reset pairing, or add retry loops merely to appear productive. Ask operator for action only at genuine physical/device boundaries.

**Decision:** Future agents MUST read this postmortem plus the canonical `PROJECT_DOCTRINE.md` before reworking Copilot + H. Reassess wireless mirroring architecture from user goal first, rather than perpetuating the failed patch chain. This record is not a claim of auto-memory or a verified fix.

## 2026-11-19 — POCO F6 Wi-Fi mirroring recovered with bound ADB identity (actual Zenbook proof)

**Current result:** `hp wireless on` returned `HP_WIRELESS=ON` on the real Zenbook after a locally applied identity-fallback patch, *without using USB*. The worker's `READY` state checks that the owned scrcpy window became visible. **Copilot + H keypress ON → OFF → ON after this patch was not independently shown in the supplied output**; full shortcut/reboot acceptance remains a separate check.

### New causal evidence and corrected design assumption
- A separate debugging investigation (Claude, operator-provided evidence) found an event in which the KDE-reported IP was `192.168.11.1`, the default gateway, while an ADB-authorized POCO F6 had an active transport on `192.168.11.100`. The precise reason for the KDE-reported gateway IP (potential network relay) remains **unproven**. This observation is distinct from earlier logs in which KDE reported `192.168.11.100`; do not conflate the two timestamps.
- The old `select_trusted_wireless()` design treated `KDE IP == ADB endpoint IP` as its device identity invariant and filtered out advertised endpoints with other IPs. When those addresses diverged, an actually authorized phone could be discarded and `KDE_ADB_DISCOVERY_MISSING` could be emitted incorrectly. Earlier mock tests assumed equal addresses, missing this case.
- Revised local policy: **KDE verifies paired/reachable device presence; a separately operator-bound stable ADB serial selects the actual transport; ADB `get-state == device` authorizes it**. Do not trust an arbitrary IP, mDNS name or unrelated device. The identity binding does not bypass TLS pairing and must never adopt a foreign ADB device.
- The fallback was explicitly armed via `hp-wireless bind-adb`, recording `adb_serial` in the user-owned config. The legacy KDE-IP-matching route remains otherwise unchanged. The patch was applied **locally to `desired/host/zenbook/bin/hp-wireless`** using a source-anchor-checked script, not through a GitHub source commit.

### Operator's actual output (not sandbox-only)
```text
PATCH_APPLIED
Ran 17 tests in 0.003s
OK
Ran 10 tests in 0.004s
OK
adb-596a2e8-UToCZb._adb-tls-connect._tcp device product:peridot_global model:24069PC21G device:peridot transport_id:8
ADB_SERIAL_BIND=VERIFIED
ANDROID_DISCOVERY=KDE_PRESENCE+ADB_SERIAL
HP_WIRELESS=ON
HP_WIRELESS=ON
```

**Proof classification:** `IMPLEMENTED=LOCAL`; `MOCK_REGRESSIONS=17+10 PASS` (existing suites); `ADB_SERIAL_BIND=VERIFIED`; `REAL_HOST_HP_WIRELESS_ON=PASS`; `COPILOT_H_TOGGLE_AFTER_PATCH=NOT_YET_PROVEN_FROM_LOG`; `COLD_BOOT_RECONNECT=NOT_TESTED`; `CANONICAL_SOURCE_COMMIT=NOT_YET`.

### Next integration checkpoint (do not lose the working state)
1. Preserve/commit the **actual locally working `hp-wireless` source** into the active feature branch with a focused regression for `KDE-reported IP != authorized ADB IP`, then publish through the normal non-destructive Git workflow. The GitHub feature branch presently contains this documentation, **not the locally patched source**; do not overwrite local source with a stale remote copy.
2. Verify actual **Copilot + H opens, closes, reopens** the window; only claim that shortcut acceptance when observed. Do not require a USB bootstrap for this proven wireless path.
3. No further speculative retry/mDNS changes unless fresh evidence calls for them. Previous USB proposal and identity-by-IP invariant are superseded for this case.

This recovery is a separate result from the historical assistant-process failure postmortem above, which remains retained as an accurate record of the unsuccessful earlier patch cycle.
