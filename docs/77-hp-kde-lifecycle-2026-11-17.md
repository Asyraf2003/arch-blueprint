# Zenbook ↔ POCO F6 KDE Connect / scrcpy lifecycle (2026-11-17)

## Goal dan owner (diperbarui 2026-12-03)
- **Keputusan 2026-12-03 (membalik kebijakan 2026-11-17):** `Copilot + H` adalah satu-satunya saklar fitur HP.
  - **ON:** menyalakan daemon KDE Connect (`hp kde on`) untuk sinkronisasi 2 arah (clipboard, notifikasi, kontrol media MPRIS, remote kontrol/file) lalu mencoba mirroring layar Wi-Fi (`hp wireless on`). Jika mirroring layar belum tersedia (mis. `KDE_NOT_REACHABLE` karena beda subnet atau `KDE_ADB_DISCOVERY_MISSING` saat Wireless Debugging belum mengiklankan port), KDE Connect **tetap ON** agar fitur sinkronisasi langsung bisa dipakai sambil menampilkan status mirroring dengan jelas. Menekan `Copilot + H` lagi mematikan keduanya.
  - **OFF:** mematikan mirroring Wi-Fi (`hp wireless off`) dan daemon KDE Connect (`hp kde off`) sekaligus memasang mask XDG autostart (`~/.config/autostart/org.kde.kdeconnect.daemon.desktop`, `Hidden=true`) dan mask D-Bus activation (`~/.local/share/dbus-1/services/org.kde.kdeconnect.service`, `Exec=/usr/bin/false` + `ReloadConfig`). Pairing di `~/.config/kdeconnect` tetap tersimpan.
- Login Openbox (`desired/host/zenbook/openbox/autostart`) dan pergantian mode PC (`desired/host/zenbook/bin/pc`) **tidak** lagi menyalakan `hp kde on` secara otomatis.
- **Batasan D-Bus activation saat OFF:** selama mask D-Bus user terpasang, `dbus-broker` mengabaikan `/usr/share/dbus-1/services/org.kde.kdeconnect.service` dan menjalankan `/usr/bin/false`, sehingga panggilan `kdeconnect-cli` saat OFF tidak menghidupkan kembali `kdeconnectd`. Batasan: menjalankan `/usr/bin/kdeconnectd` langsung atau sistem sebelum `hp kde off` pertama kali memasang mask tetap dapat menyalakan daemon.
- CLI manual tetap tersedia: `hp recover` (pemulihan pasti habis HP mati total/reboot), `hp kde on|off|status`, `hp wireless ...`, `hp hub`, `hp sms`, `hp on|off` (USB).
- **Panduan pasti setelah HP mati total / reboot (tanpa trial-error):**
  1. **Jalur paling pasti (10 detik):** colok kabel USB (USB debugging ON, mode Transfer file) -> jalankan `hp recover` -> otomatis aktifkan `adb tcpip 5555`, set `adb_allowed_connection_time=0`, pulihkan izin KDE Connect (`READ_LOGS`, `SYSTEM_ALERT_WINDOW`, `READ_CLIPBOARD` package & uid, HyperOS `MIUIOP 10008`/`10021`, `deviceidle whitelist`), restart bersih `org.kde.kdeconnect_tp` agar listener clipboard aktif pasca-unlock, simpan endpoint `<IP>:5555` -> cabut kabel USB -> tekan `Copilot + H`.
  2. **Jalur tanpa kabel:** di HP buka *Settings -> Developer options -> Wireless debugging (ON)* -> tekan `Copilot + H` (Avahi menemukan port dinamis baru secara otomatis karena `adb_allowed_connection_time=0` mempertahankan pairing TLS).
  3. **Ketangguhan clipboard 2 arah lapis ganda & reconnect:** `hp-wireless` menyalakan clipboard autosync native `scrcpy` (tanpa `--no-clipboard-autosync`, berjalan sebagai `shell` `uid=2000` sehingga kebal terhadap blokir clipboard background Android 16 pasca-reboot dan terbukti tidak menimbulkan loop dengan KDE Connect), sembari menjalankan `heal_kde_android()` otomatis pada tiap koneksi ADB dan mengulang `kdeconnect-cli --refresh` setiap 3,5 detik agar tidak terbuang oleh cooldown burst UDP Android `LanLinkProvider`.
- **Bukti live 4 Desember 2026 (POCO F6 Android 16 / HyperOS OS3.0 ↔ Zenbook):**
  - `adb_allowed_connection_time` diubah dari `604800000` (7 hari) ke `0`; port dinamis TLS (`38447` -> `40957`) tersambung tanpa pairing ulang.
  - Uji live pasca-reboot penuh POCO F6: `hp recover` -> `HP_RECOVER=READY`, `Copilot + H` OFF -> ON tanpa kabel menghasilkan `HP ON: Tersambung penuh`, jendela `scrcpy` aktif tanpa loop clipboard (`LIVE_SCRCPY_PLUS_KDE_NO_LOOP=OK`), dan operator mengonfirmasi sinkronisasi copy-paste 2 arah (HP ↔ PC) berfungsi penuh.
- **KDE pairing** dan **ADB pairing** berbeda; KDE reachable tidak mengaktifkan Android Wireless Debugging secara otomatis.
- Jangan menggunakan endpoint ADB historical atau perangkat lain tanpa validasi KDE device ID yang sudah bound dan autentikasi ADB. Status `KDE_NOT_REACHABLE` pada jaringan berbeda (mis. host di `172.30.20.0/24` vs endpoint tersimpan `192.168.11.12`) adalah kondisi jaringan dan tidak diakali lewat kode.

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

## 23 November 2026: KDE dan ADB dapat melaporkan IP berbeda

- Log operator pada jaringan sebelumnya menunjukkan IP gateway di KDE dan
  transport ADB berstatus `device` di IP POCO yang berbeda. Filter IP tunggal
  membuang kandidat yang sudah ditemukan dan melaporkannya sebagai discovery
  kosong.
- Gunakan jalur `hp wireless bind-adb` yang sudah tersedia untuk mengikat serial
  dari transport wireless yang telah terotorisasi. Discovery sekarang membaca
  nama layanan dan endpoint sekaligus dari ADB dan Avahi. Setelah KDE membuktikan
  perangkat terikat dapat dijangkau, serial itu dapat mengikuti IP dan port baru
  selama seluruh jendela retry. ADB tetap menentukan autentikasi setiap koneksi.
  Iklan milik perangkat lain dilaporkan sebagai `KDE_ADB_IDENTITY_MISMATCH`,
  berbeda dari hasil discovery kosong.
- Tes mencakup gateway sebagai alamat KDE, iklan yang baru muncul setelah
  polling kedua, perangkat lain di alamat gateway, dan transport terotorisasi
  yang tetap tersedia ketika kedua penyedia discovery kosong. Semua 19 tes
  discovery dan 10 tes KDE lulus.
- Kondisi live saat pemeriksaan ini berbeda dari log sebelumnya. POCO merespons
  ping dan Avahi melihat layanan KDE-nya, sementara ADB dan Avahi tidak melihat
  iklan TLS ADB serta daftar transport ADB kosong. Perangkat Tailscale POCO juga
  offline dan port SSH Termux di LAN menolak koneksi. Bukti ini melokalisasi
  kegagalan saat ini ke ketersediaan endpoint ADB. Uji buka/tutup mirroring
  menunggu endpoint wireless yang tersedia.
