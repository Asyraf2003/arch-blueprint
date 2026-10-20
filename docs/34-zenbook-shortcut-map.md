# Shortcut Zenbook — 20 Oktober 2026

Status: TERPASANG, bukti teknis selesai; penerimaan tombol fisik dan layar eksternal
masih observasi operator. `CURRENT_STATE.md` tetap status operasional utama.

## Kontrol yang dipilih operator

Tekan kombinasi yang sama lagi untuk berganti ON/OFF. `pc` hanya menampilkan
status dalam bantuan publik; kontrol mode memakai Super ditahan dahulu lalu
Copilot ditekan/dilepas seperti shortcut modifier biasa.

| Tombol | Kelompok yang dipanggil |
|---|---|
| Super + Copilot | Mode AI harian ↔ mode kerja non-AI existing |
| Copilot + C | Kamera: blur + bingkai + kontak mata |
| Copilot + A | Audio AI: mic + speaker, OEM tidak ikut OFF |
| Copilot + T | Caption dari audio aplikasi |
| Copilot + W | Wallpaper gunung ↔ latar hitam |
| Copilot + B | Radio Bluetooth |
| Copilot + R | Baca hitam-putih |
| Copilot + G | Google Drive Sync, bukan backup Vaultwarden |
| Copilot + H | Tampilan + kontrol HP melalui USB |
| Copilot + J | Hotspot; ON membuka terminal nama/password existing |
| Copilot + M | Night Light manual4500K ↔ OFF; AUTO yang aktif dihentikan saat OFF |
| Copilot + S | MariaDB + PHP-FPM + nginx bersama |
| Copilot + K | Keyboard AUTO; F4 tetap manual |
| Copilot + F | Fokus / redup area luar jendela |
| Copilot + V | Disiapkan; pemberitahuan VPN belum dikonfigurasi |
| F7 / event logo display | Laptop → duplikat → perluas → eksternal → laptop |

W untuk Smart Wi-Fi, L wallpaper, N Night Light, D sync, P mode PC, E Cast dan
angka1 backup adalah usulan lama yang tidak dipakai. Huruf C/T/K/F dikonfirmasi
operator secara eksplisit. AltGr belum ditugaskan atau diremap.

Wi-Fi tetap lewat CLI, Smart Wi-Fi/TaskFirst mengikuti otomasi/mode existing.
OEM speaker tuning selalu ON; Tailscale, Docker/Vaultwarden, SSH, Touchégg,
notifikasi, Thunar dan clock tidak menjadi target sakelar baru. Backup timer
Vaultwarden tetap mengikuti mode PC, service backup manual tetap tersedia.
G hanya mengatur Drive Sync. V tidak diam-diam memutus Tailscale.

## Semantik dan antarmuka

`zenbook-shortcut` adalah helper sekali jalan, tanpa daemon/unit baru. Huruf dan
aksi tetap di canonical `openbox/rc.xml`. Status setiap provider dibaca sebelum
memilih arah; tidak menyimpan boolean ON yang dapat basi. Bila satu anggota
kelompok masih ON, penekanan berikutnya menyamakan semua OFF; semua OFF → ON.
Status rusak/timeout bukan OFF dan tidak memicu aktivasi tebakan. OFF kelompok
mencoba anggota lain meski satu gagal; gagal ON dilaporkan sebagai gagal/parsial,
bukan sukses palsu. Penekanan berikutnya membaca status nyata lagi. Semua
keberhasilan membutuhkan readback dan menghasilkan notifikasi singkat.

Query yang timeout membersihkan process group miliknya, termasuk child
bluetoothctl; tidak meninggalkan listener. Query<=12detik, aksi BT<=15detik.
Aksi owner lain memakai lifecycle/timeout existing agar recovery tidak dipotong.
Pemanggilan shortcut bersamaan tidak diantrekan. Setelah kontrol selesai,
penekanan baru membaca keadaan terbaru.

`maria on/off` menjadi nama publik; start/stop lama tetap alias kompatibilitas,
restart/status tetap tersedia. Ini tidak mengganti verba native systemctl atau
start/stop internal broker kamera. `pc _toggle` adalah jalur internal shortcut:
pemilihan mode dilakukan dalam lock PC existing, memakai fungsi harian/kerja
existing, tidak menjalankan default boot50/50. Marker pemulihan legacy terlebih
dahulu menyelesaikan OFF. Completion marker hanya keluar jika seluruh mode selesai.
`pc ai`/`pc ai off` tetap tersedia untuk kompatibilitas dan recovery, tetapi bukan
antarmuka yang ditampilkan pada helpme/status normal.

Operator secara eksplisit meminta helpme memakai penjelasan shortcut dan
menghapus duplikasi perintah on/off untuk fitur tersebut. Wi-Fi/BT dan konfigurasi
seperti hotspot/nama-password tetap tersedia. Ini menggantikan aturan lama
append-only/menunggu penerimaan untuk dokumentasi shortcut; tidak mempromosikan
kualitas speaker AI, framing, eye atau caption menjadi GREEN.

## Super + Copilot di Openbox

Map operator: Super133, Shift50, Copilot201; Copilot sendiri menghasilkan ketiganya.
Mask saat tombol201 ditekan sama dengan tambahan Super yang sudah ditahan. Itu
hanya membuktikan kesamaan mask awal, bukan bahwa lifecycle tak bisa dibedakan.
Permintaan tes fisik tambahan dibatalkan setelah koreksi operator; tidak ada
kewajiban menjalankan physical-copilot.py dan tidak ada gesture pengganti dipilih.

Implementasi akhir mempertahankan keychain native langsung W-S-0xc9, sehingga
Copilot+huruf cepat tidak menunggu helper. Super_L/Right menjalankan observer
sekali jalan<=3detik; hanya keymap Shift/Super/Copilot yang diperiksa, tanpa
menyimpan teks/tombol lain. Jika Copilot sudah dilepas dan Super masih ditahan,
observer mengirim satu event keycode201 tanpa Shift sebagai commit di keychain.
Di luar keychain commit tersebut no-op. Huruf yang sudah menghabiskan keychain
tidak dapat berubah menjadi aktivasi PC yang terlambat, bahkan bila handler lambat.
Token runtime/lock mencegah commit ulang dan membatasi jalur internal pc.
Tidak ada F24 virtual, pemetaan XKB global, listener tetap atau paket baru.

Native Openbox dipakai sesuai [dokumentasi keychain](https://openbox.org/help/Bindings).
Detail input di atas adalah bukti fixture dan peta laptop, bukan jaminan semua
keyboard/hardware. Penerimaan urutan tombol fisik operator tetap terbuka.

## F7 dan Cast

F7 dan XF86Display terikat pada `layar next`, mengikuti Fn Lock. `layar` adalah
query saja. Siklus empat mode disetujui operator lewat jawaban async. Native
[xrandr](https://man.archlinux.org/man/xrandr.1.en) tetap pemilik konfigurasi layar:
duplikat memilih resolusi bersama, mode lain memakai resolusi pilihan layar dan
perluas ke kanan. Tidak ada kebijakan DPI/skala baru; transform/rotasi/panning
khusus ditolak sebelum mutasi. Lebih dari satu layar eksternal juga tidak ditebak.
Target dibuktikan aktif sebelum sumber dimatikan, lalu readback; gagal memulihkan
layout sebelumnya atau panel laptop dan melaporkan recovery yang sebenarnya.
Tanpa layar eksternal hanya pemberitahuan, tanpa perubahan RandR.

`xorg-xrandr` sudah terpasang di host dan kini dicatat pada manifest native agar
F7 dapat direkonstruksi. Tidak ada paket host yang diinstal. Library libXtst untuk
gesture sudah dependency native `xdotool` yang tercatat; tidak membuat provider baru.

F7 ini layout panel/HDMI/DP. Cast/Miracast nirkabel masih provider existing yang
membuka pemilih penerima; bukan bukti pairing atau penerimaan TV. Receiver belum
tersedia. Tidak memasang shortcut E yang tidak dipilih atau mengulang tes Cast.

## Bukti dan batas

- Source387f1d3 dipublikasikan pada draftPR115, semua15CI PASS. Kegagalan awal
 runner karena xmodmap belum terpasang diperbaiki melalui dependency CI saja;
 full dispatch Openbox dengan provider palsu kemudian PASS. Bukti privat
 copilot-controls.9dmih7_p/ci-387f1d3.json. Tidak mengubah deployment runtime.
- 22 kontrak shortcut/provider PASS; termasuk partial group, error/status/readback,
 timeout process-group, token PC, OEM/Tailscale tetap, hotspot terminal.
- 36 kasus native Openbox/XTest PASS pada desktop privat dengan provider palsu:
 semua13kelompok dua arah, V reserved, PC kiri/kanan/hold-repeat, Copilot sendiri,
 handler lambat, Super+B existing, F7/logo display. Tidak ada input pada desktop
 operator, feature invocation asli, capture media atau mode PC asli untuk tes.
- 8 kasus mode terfokus juga PASS dengan fixture XKB headless seperti CI. Sebelum
 final native36, satu run pertama mulai terlalu awal sebelum passive grabs siap;
 fixture readiness diperbaiki, bukan pemetaan yang diasumsikan lulus.
- 16 kontrak display/recovery dan native panel-only query/next PASS. Enam Maria
 fake-service case PASS. Lima PC test terfokus dan enam kontrak exclusion PASS.
 Bukti mode kerja/caption/audio/HP sebelumnya dipakai kembali, bukan diuji ulang.
- Reader native baru cocok untuk12kelompok; Bluetooth tetap UNAVAILABLE/timeout
 pada controller existing. B melaporkan kegagalan itu, tidak menebak OFF atau
 memperbaiki BlueZ di luar scope. Tidak ada child query tertinggal teramati.

Bukti privat: copilot-controls.9dmih7_p, native final copilot-native-qtv7chwp,
headless copilot-native-s007h_ty. Backup F7 deploy.nvc1dfa4 dan shortcut
shortcuts-deploy.nwu0eoai. Saat deployment mode tersimpan OFF dipertahankan,
Openbox hanya reconfigure; tidak restart provider/startx/reboot.

Merge live mempertahankan W-a AppFlowy yang belum canonical. Guard kedua juga
menemukan satu baris note ChatGPT Desktop di helpme live dihapus sejak deploy
pertama. Penambahan kembali baris itu dalam rekonstruksi sementara menghasilkan
receipt pertama PERSIS; tidak ada drift lain. Edit live itu dipertahankan sebagai
overlay dokumentasi P2, tidak ditebak sebagai kebijakan canonical baru. Karena itu
CLI/live receipt cocok dengan hasil merge yang direview, bukan byte-match seluruh
canonical helpme. Jangan menimpa overlay tersebut secara diam-diam pada replay.
