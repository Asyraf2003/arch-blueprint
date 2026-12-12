# Buku perintah PC

Jalankan `helpme` untuk shortcut keyboard dan arah ke bantuan, `helpme shortcuts`
untuk shortcut saja, atau `helpme commands` untuk daftar bantuan saja. Penjelasan
fitur ada dalam `NAMA help` atau `NAMA --help`; membaca bantuan tidak menyalakan
fiturnya. Super dan Copilot mengikuti tulisan/logo di keyboard laptop.

## Perawatan

| Bantuan | Pemakaian dan hasil |
| --- | --- |
| `update pc --help` | `update pc` menangkap konfigurasi live yang aman, menerbitkannya per file ke main, memperbarui paket melalui yay, memverifikasi owner native, lalu menangkap versi baru. PC aktif adalah sumber intent: termasuk eksperimen, docs, tests, perubahan staged/unstaged dan file baru yang aman untuk Git. Saat checkout bukan main, worktree publikasi terpisah menyimpan histori kedua sisi, otomatis menggabungkan histori main yang divergen tanpa force-push, kemudian menjadikan state PC sebagai versi terbaru. Workspace live dan symlink tetap utuh. Secret, credential, cache dan runtime dikecualikan. Setelah yay, symlink tuning yang sudah terverifikasi sebelum upgrade dipulihkan jika tertimpa, dengan backup bytes lama di state; file paket di /usr tetap milik pacman, gunakan wrapper/drop-in/adapter native daripada mengubah paket langsung. `--check` memeriksa repo/link; `--git-only` menangkap tanpa upgrade; `--features-only` menyegarkan fitur aktif dan keyboard. |
| `info pc --help` | `info pc` menampilkan ringkasan bergaya `helpme` (baterai/kesehatan/durasi, RAM, disk, CPU, jaringan, paket, layanan, Git) diikuti data teknis mentah lengkap (`lscpu`, `free`, `lsblk`, `df`, `lspci`, `lsusb`, `nmcli/ip`, `wpctl`, `sensors`, `systemd`), serta menyinkronkan `~/documents/infopc.md` dan `~/.os-logs/today.log`. `--features` menambah status fitur; `--full` menambah seluruh daftar paket; `--json` mengekspor JSON; `--open` membuka `~/documents/infopc.md`. |
| `clean pc --help` | `clean pc` menampilkan rencana pembersihan lalu pilihan panah naik/turun interaktif (`OK, bersihkan sekarang` / `Cancel`); `--preview` hanya melihat; `--yes` menerapkan tanpa pertanyaan. Ringkasan akhir menunjukkan hasil sebelum/sesudah dan item yang dipertahankan. |
| `pc help` | `pc` membaca mode. `pc ai` memilih AI; `pc ai off` memilih Default. Super + Copilot berganti mode. MYPC sync dan backup Vaultwarden otomatis tetap independen pada kedua mode. `pc wifi/sync/vault {status\|on\|off}` mengendalikan Wi-Fi, jadwal MYPC, dan watcher backup Vaultwarden (bukan container). Pergantian mode PC tidak lagi mengubah status backup Vaultwarden maupun KDE Connect. |
| `pc-health help` | `pc-health` membaca kesehatan; `--features` menampilkan status fitur. Fitur belum tersedia tetap dilaporkan sebagai gap. |

Untuk membaca percobaan shortcut, kegagalan AI, detail mirroring HP dan hasil
verifikasi fitur setelah update pada boot ini:

```bash
journalctl --user -b -t blueprint-shortcut -t blueprint-ai -t blueprint-hp-wireless -t blueprint-update
journalctl --user -b -u blueprint-copilot.service -u blueprint-easyeffects.service
```

`update pc --features-only` menyegarkan EasyEffects yang aktif dan memeriksa
model Camera AI serta pemetaan Copilot. EasyEffects yang masih memakai
executable lama setelah upgrade dimuat ulang dengan preset yang tersimpan.
Uji model memakai gambar sintetis dan tidak membuka kamera. Kegagalan
verifikasi menghasilkan status `PARTIAL` dan detail di jurnal.

`clean pc` adalah pembersihan manual saat dibutuhkan. Cakupannya cache aplikasi,
HTTP/kompilasi web, shader, unduhan Python `uv` melalui owner native, serta hasil
build `src/pkg` di lokasi paket yang dikenali. Paket yang tak lagi diperlukan
dipangkas berdasarkan identitas/versi asli paket, termasuk di build cache lokal.

Cookie, token, Local Storage, Session Storage, IndexedDB, keyring dan profil
browser tetap disimpan. Login yang kedaluwarsa atau dicabut situs tetap perlu
login ulang. Model, runtime aplikasi, dokumen, recipe/source paket dan arsip
versi terbaru (`paccache -rk2`) juga dipertahankan. Cache baru dapat tumbuh
saat aplikasi masih dipakai; aplikasi/build berikutnya dapat mengunduh ulang data.
Rincian kebijakan dan recovery: [perawatan dan home](75-maintenance-and-home.md).

## Audio, mic, dan kamera

| Bantuan | Pemakaian dan hasil |
| --- | --- |
| `media help` | `media status` melihat perangkat aktif (`SPEAKER`/`JACK`/`BLUETOOTH_A2DP`/`BLUETOOTH_HFP`/`RAW_EXTERNAL`), konteks, routing per-stream, RAM worker DSP, dan status Kamera AI. `media watch` memantau live tiap 1 detik. `media auto` mereset semua override manual ke mode cerdas; `media test-dsp` memverifikasi aset IR/plugin/graph PipeWire. |
| `audio help` | `audio auto` mengaktifkan mode cerdas (Jack/BT A2DP → Spatial KEMAR, Speaker → OEM tuning, HDMI/USB/Call → RAW; tabrakan Spotify+Call dipisah per-stream). `audio on`/`audio flat`/`audio raw`, `audio spatial on/off/auto`, `audio speaker on/off/auto`, `audio refresh`, `audio gui` (fallback EasyEffects manual). Tambahkan `--lock` untuk mengunci override. |
| `mic help` | `mic status`, `mic 50`, `mic mute`, `mic unmute` mengontrol input terpilih (F9 bisu, F10 bunyi, deterministik). `mic ai on/off/auto/status` dan `mic ai preset natural\|strong\|raw` mengontrol Mic AI (PipeWire HPF 80Hz + RNNoise, otomatis saat call, RAW untuk OBS/rekaman). |
| `vol help` | `vol 50` mengatur volume output terpilih; `vol mute/unmute` mengatur bisu; tanpa argumen membaca status. Mengubah volume tidak melepas mute. F1 bisu/bunyi, F2 turun, F3 naik. |
| `ai help` | `ai mic on/off/auto/preset ...` hanya ANC mic sendiri; `ai speaker on/off/auto` hanya suara lawan (manual); `ai audio on/off/auto` keduanya; `ai auto` reset semua override. Kamera AI (bawaan **RAW**): `ai kamera on/off` (blur BG, `Copilot + C`), `ai bingkai on/off`, `ai mata on/off`. Dikte/teks: `ai dikte`, `ai teks`. |

Engine utama dikelola daemon Rust `blueprint-media.service` dengan worker PipeWire `filter-chain` on-demand (otomatis turun ke `0.0 MiB` DSP RAM saat idle; `blueprint-easyeffects.service` tidak dijalankan di background). Bluetooth mengikuti codec/profil native (A2DP musik vs HFP telepon) tanpa memaksa aptX proprietary. Rincian arsitektur dan status penerimaan manual yang masih terbuka (termasuk A2DP/HFP, call simultan, kualitas Mic AI/ANC, segmentasi tangan Kamera AI, A/B Speaker/Spatial, dan sync penuh `pc ai`/`pc ai off`): [docs/79-rust-smart-media-architecture.md](79-rust-smart-media-architecture.md) dan [CURRENT_STATE](../CURRENT_STATE.md).

## Jaringan

| Bantuan | Pemakaian dan hasil |
| --- | --- |
| `wifi help` | `wifi list`, lalu `wifi connect "Nama WiFi"` untuk dimintai password secara privat. Beberapa AP dengan SSID sama adalah normal: NetworkManager dapat memilih AP dan roaming otomatis melalui satu profil. Jika ada beberapa saved profile/kredensial berbeda untuk SSID yang sama, gunakan `wifi connect --uuid UUID` untuk memilih profil secara tegas. `wifi connect "Nama WiFi" --bssid MAC` atau `wifi connect --uuid UUID --bssid MAC` hanya diperlukan untuk memilih radio tertentu; `wifi connect MAC` juga didukung. Jangan pin BSSID permanen untuk jaringan multi-AP yang memang perlu roaming. Password sebagai argumen lama tetap kompatibel tetapi tidak dianjurkan. `saved` melihat profil; `disconnect` melepas koneksi; `on/off` mengatur radio. `portal open/skip` menangani halaman login jaringan. `forget "Profil"` sengaja melupakan profil/login Wi-Fi; `pass "Profil"` menampilkan password tersimpan. |
| `bt help` | Headset baru: `bt on`, `bt scan 15`, lalu `bt pair MAC`, `bt trust MAC`, `bt connect MAC`. Ganti MAC dengan alamat dari daftar. Headset lama: `bt paired`, `bt connect MAC`. `disconnect` melepas; `remove` melupakan pairing. AZ15 mengikuti alur headset Bluetooth biasa. |
| `hotspot help` | `hotspot setup` menyimpan nama/password/band tanpa menyala. `hotspot on` menyalakan; Enter mempertahankan nilai lama. `hotspot status` membaca; `hotspot off` mematikan. Tanpa argumen di terminal membuka setup. Copilot + J memakai pengaturan tersimpan. Internet klien bergantung uplink PC. |
| `vpn help` | `vpn on/off/status/toggle` menggunakan profil WireGuard `proton-wg` yang sudah disediakan di NetworkManager. Tidak membuat profil atau kunci baru. |
| `ds help` | `ds on/off` mengontrol jadwal MYPC; `ds now` menjalankan sync normal; `ds status` membaca timer/pekerjaan. Copilot + G mengubah jadwal. Pertahankan identitas folder dan history; jangan resync/reset sembarang. |

**Google Drive:** `ds help` menjelaskan MYPC; `ds on/off/status` mengendalikan jadwal sync. **Vaultwarden:** `pc vault status/on/off` mengendalikan watcher backup terenkripsi otomatis, bukan container Vaultwarden; watcher ini tidak ikut dimatikan saat pergantian mode PC dan hanya mati bila `pc vault off` dijalankan secara eksplisit. **HP:** `Copilot + H` adalah satu-satunya saklar fitur HP (`ON` = menyalakan KDE Connect untuk sinkronisasi clipboard 2 arah, notifikasi, media, dan kontrol perangkat lalu mencoba mirroring layar Wi-Fi—KDE Connect tetap ON bila mirroring belum tersambung dan melaporkan alasannya seperti `KDE_NOT_REACHABLE` atau `KDE_ADB_DISCOVERY_MISSING`; `OFF` = keduanya berhenti dan tidak auto-start). `hp kde off` memblokir autostart XDG dan aktivasi D-Bus KDE Connect (`Exec=/usr/bin/false` milik pengguna) serta menghentikan daemon; login Openbox dan pergantian mode PC tidak lagi menyalakan KDE Connect otomatis. Perintah tidak menghapus pairing atau data Vaultwarden.

**Kontrol native tambahan:** `pc wifi off` menolak memutus Wi-Fi jika job MYPC atau backup Vaultwarden sedang aktif; `pc sync off` menghentikan trigger baru tetapi membiarkan job yang sedang berjalan selesai; `pc vault off` menonaktifkan backup otomatis tanpa mematikan server/container dan menolak memutus job backup yang sedang aktif (serta membersihkan status `failed` bila perlu). Untuk mengembalikan, gunakan `pc wifi on`, `pc sync on`, dan `pc vault on`. `pc ai off` tetap mempertahankan konektivitas normal, MYPC sync, dan watcher backup Vaultwarden.

Rincian: [MYPC](16-drive-sync-reconstruction.md), [jaringan](61-network-baseline.md),
[VPN](63-vpn-baseline.md). Password/QR/kunci tidak perlu ditempel ke laporan.

## Layar dan daya

| Bantuan | Pemakaian dan hasil |
| --- | --- |
| `bat help` | `bat` membaca baterai dan idle; `bat 1/2/3` memilih quiet/balanced/performance. `bat 80` mengubah batas pengisian ke 80%. `bat .3` mematikan layar setelah 3 menit idle; `bat ..30` suspend setelah 30 menit idle. `bat power1/2/3` juga mengatur EPP. |
| `epp help` | Pilihan preferensi CPU hemat/seimbang/performa. Baca nilai pilihan dalam help; ini berbeda dari persen baterai. |
| `vram help` | Pilih preset memori grafis bersama yang tersedia pada script; baca batas/hasil native sebelum mengubah. Tidak menambah RAM fisik. |
| `light help` | `light 50` mengatur kecerahan 50%; `light` atau `light status` membaca. Angka mengikuti rentang driver. F5/F6 mengatur turun/naik. |
| `layar help` | `layar` membaca layout. `layar next` berganti laptop → duplikat → perluas → eksternal. Keluaran eksternal perlu terhubung. |
| `oled help` | Perlindungan pixel shift panel laptop. `oled status` membaca; gunakan `oled on/off` untuk pilihan sesi sesuai bantuan. |
| `baca help` | `baca on` membuat panel laptop hitam-putih; `baca off` memulihkan warna sebelumnya. |
| `fokus help` | `fokus on/off` meredupkan area di luar jendela aktif; bukan pemblokir aplikasi. |
| `kbd help` | `kbd on/off` mengontrol otomatisasi lampu keyboard; `off` mempertahankan tingkat terakhir. Gunakan pilihan level manual sesuai help. |
| `malam help` | `malam on/off` mengontrol warna hangat; `malam auto` mengikuti jadwal yang disimpan. |
| `wp help` | `wp on/off` mengatur wallpaper; pilihan tampilan/mode lain tercantum dalam help. |

Baterai 89% yang sedang diisi berbeda dengan kesehatan kapasitas 89,3% dari desain.
Batas pengisian aktual ditampilkan dalam data teknis. Kernel terpasang menjadi
kernel aktif setelah reboot yang Anda pilih; `update pc` tidak memaksa reboot.

## HP, layar nirkabel dan file

| Bantuan | Pemakaian dan hasil |
| --- | --- |
| `hp help` | **Satu pintu ekosistem HP:** `Copilot + H` adalah satu-satunya saklar fitur HP (ON = KDE Connect [clipboard 2 arah, notifikasi, media, kontrol] + layar Wi-Fi dengan clipboard autosync native `scrcpy` yang tahan reboot; KDE tetap ON bila layar belum tersambung dan notifikasi jujur membedakan tersambung penuh / sync saja / `KDE_NOT_REACHABLE`; OFF = keduanya berhenti dan tidak auto-start, pairing tetap). **Pemulihan pasti habis HP mati total/reboot:** colok kabel USB sebentar lalu jalankan `hp recover` (otomatis aktifkan `tcpip 5555`, set `adb_allowed_connection_time=0`, pulihkan izin clipboard 2 arah + background HyperOS `10008`/`10021` + `READ_CLIPBOARD`, restart bersih KDE Connect di HP, simpan IP Wi-Fi HP), lalu cabut kabel dan tekan `Copilot + H`. Tanpa kabel: nyalakan Wireless Debugging di HP lalu tekan `Copilot + H`. Perintah lain: `hp on/off` (USB), `hp wireless ...`, `hp kde ...`, `hp hub`, `hp sms`. |
| `hp-wireless help` | Bantuan provider mirroring internal yang juga dapat diakses melalui `hp wireless ...`; endpoint ADB tervalidasi dan ID KDE terikat. `Copilot + H` menyalakan KDE Connect + mirroring Wi-Fi (KDE tetap ON bila mirroring belum tersambung) dan mematikan keduanya saat OFF. Untuk `KDE_NOT_REACHABLE`, periksa jaringan yang sama, aplikasi KDE Connect aktif di HP, serta `hp kde status`; jangan melepas pairing atau menggunakan endpoint lama tanpa verifikasi identitas. |
| `cast help` | `cast on/off` membuka/menghentikan pilihan layar nirkabel. Kemampuan receiver dan jaringan tetap menentukan koneksi. |
| `kirim help` | `kirim ~/downloads/contoh.pdf` menyajikan satu file lewat QR/HTTP lokal ke browser HP. Gunakan Wi-Fi pribadi yang sama; Ctrl+C membatalkan. |
| `terima help` | `terima ~/downloads` menerima file HP ke subfolder baru dalam folder yang sudah ada. Buka QR laptop pada HP lalu pilih berkas. |
| `ocr help` | `ocr layar` memilih area; `ocr path/gambar.png` membaca gambar, hasil ke clipboard. Provider screenshot yang belum tersedia tetap dilaporkan sebagai gap; help tidak memasangnya diam-diam. |

Riwayat evidence, batasan jaringan Android, dan pengujian KDE Connect/`Copilot + H`:
[KDE Connect lifecycle 2026-11-17](77-hp-kde-lifecycle-2026-11-17.md).

## Developer dan aplikasi

| Bantuan | Pemakaian dan hasil |
| --- | --- |
| `audit git --help` | Ketik `audit git` langsung dari root atau subfolder repo Git. Laporan menampilkan statistik file yang dilacak dan riwayat commit. |
| `maria help` | `maria start/stop/restart` mengontrol MariaDB/PHP-FPM/Nginx dengan sudo. `stackstatus` membaca seluruh stack; `status/phpstatus/nginxstatus` membaca komponen. Tidak menghapus database. `Copilot + S` adalah saklar dev stack terpadu: ON menyalakan `maria start` + PostgreSQL; OFF menghentikan seluruh service dev, unit user dev, container project dev lewat `docker stop` (bukan `down`, termasuk container `restart=unless-stopped` seperti `mustaqbal-school-local-mysql-1`), `maria stop`, dan `auth off` (tetap mempertahankan guard koneksi client PostgreSQL). Docker daemon dan `arch-vaultwarden-vaultwarden-1` tetap hidup. |
| `sai help` | Workflow Git pada konteks script: `sai pull`, `sai push [pesan]`. Baca target/aturan pada help sebelum publikasi. |
| `secure-launch help` | Membuka aplikasi yang didaftarkan melalui launcher autentikasi native (Howdy wajah lalu fallback password di Alacritty fullscreen). |
| `zenbook-lock help` | Kunci layar otomatis saat layar mati idle (DPMS) dan sleep/resume (`daemon`), kunci manual (`now`), atau cek status (`status`) dengan scan wajah Howdy dan fallback password bermasking `*` di Alacritty fullscreen. |
| `ai-launcher help` | Pemilih aplikasi AI di Alacritty fullscreen dengan panah/Enter; Esc membatalkan. Tidak mengubah login. |
| `nvim-help` | Menampilkan panduan keyboard dan workflow Neovim. |

Referensi lifecycle: [developer](14-development-environment.md),
[database/web](25-local-db-web-reconstruction-2026-10-12.md),
[OSD dan tombol](28-zenbook-osd.md). Handler internal `zenbook-*` dan watcher
bukan shortcut baru; bantuan internalnya tetap tersedia melalui `--help`.
