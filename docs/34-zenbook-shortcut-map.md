# Peta usulan shortcut Copilot — 20 Oktober 2026

Status: DESAIN, belum dipasang. Status operasional tetap di `CURRENT_STATE.md`.

## Keputusan operator yang sudah pasti

- Satu shortcut bergantian ON/OFF setiap pemanggilan, bukan tombol ON dan OFF terpisah.
- Petakan seluruh kontrol yang relevan, bukan hanya enam efek AI.
- Satukan anggota satu ekosistem di bawah fitur utamanya. Kamera mencakup blur,
  bingkai dan kontak mata; jangan membuat shortcut bingkai/mata terpisah.
- C/W/B/V/H yang disebut operator adalah contoh, bukan persetujuan huruf final.
- Laporkan bentrokan huruf dan usulkan alternatif; operator menentukan pembagian.
- Kerjakan bertahap setelah kelompok dan huruf dipilih. Belum ada otorisasi untuk
  menebak anggota kelompok yang masih ambigu atau mengubah seluruh shortcut sekaligus.

## Inventaris dan pemetaan untuk ditinjau

Semua huruf di bawah berarti **Copilot + huruf**. Kolom usulan belum mengikat.
Inventaris berasal dari canonical/live `~/bin`, `helpme`, `pc-health`, serta
owner mode kerja yang sudah dibuktikan. Ini tidak mengubah status penerimaan fitur.

| Kelompok | Anggota / kontrol yang tersedia | Usulan | Batas atau keputusan yang masih perlu |
|---|---|---|---|
| Kamera AI | `ai kamera`, `ai bingkai`, `ai mata` | C | Kelompok tiga efek sudah diminta; ON/OFF bersama masih perlu implementasi. Framing/mata belum diterima kualitasnya. |
| Audio AI | `ai mic` + `ai speaker` | A | Usulan satu kelompok. Operator menentukan apakah dua arah audio ingin ikut berganti bersama. OEM tidak ikut OFF. |
| Teks audio | `ai teks` | T | Usulan tetap mandiri karena membuka/menutup caption; belum diterima pada video nyata. |
| Jaringan pintar | Smart Wi-Fi + TaskFirst | W | Keduanya sudah ada, belum punya satu kontrol publik mandiri. Putuskan apakah radio `wifi on/off` ikut atau tetap terpisah. |
| Bluetooth | `bt on/off` | B | Kontrol radio saja; pairing/perangkat tetap kontrol native. Gap pembaca controller yang sudah tercatat belum ditutup. |
| HP USB | `hp on/off`: gambar + input Android melalui scrcpy | H | Sudah satu ekosistem. Transfer file membutuhkan file/folder, bukan fitur menetap ON/OFF. |
| VPN / jaringan privat | Tailscale existing | V | Contoh dari operator. Tidak ada script/alias `vpn` dalam canonical/live bin dan shell yang dibaca; belum ada adapter toggle. Bukan klaim exit-node/full-tunnel. |
| Mode PC | `pc ai` ↔ `pc ai off` | P | Mengikuti paket harian/kerja existing, termasuk idle; jangan menciptakan profil baru. |
| Keyboard AUTO | `kbd on/off` | K | F4 manual tetap berfungsi. |
| Fokus | `fokus on/off` | F | Redup area di luar jendela aktif. |
| Night Light | `malam on/off`, mode `auto` juga ada | N | N dari Night Light; contoh ON manual4500K berbeda dari mengaktifkan jadwal AUTO. Semantik ON belum dipilih. |
| Wallpaper | `wp on/off` | L | L dari latar; menghindari W jaringan. |
| Baca | `baca on/off` | R | R dari reading; menghindari B Bluetooth. |
| Drive Sync | `ds on/off` | D | Toggle jadwal/job sync existing, bukan backup Vaultwarden. |
| Hotspot | `hotspot on/off` | J | J dari jaringan dibagikan; menghindari H HP. ON existing meminta nama/password di terminal. |
| Server web lokal | `maria start/stop`: MariaDB + PHP-FPM + nginx | S | S dari server; satu paket existing, bukan Docker/Vaultwarden. |
| Cast | `cast on/off`: pilihan penerima Miracast + output miliknya | E | E dari external display; menghindari C kamera. ON membuka pemilih; receiver belum tersedia untuk penerimaan. |
| Backup otomatis | `vaultwarden-backup.timer`; service manual terpisah | 1, opsional | B sudah bertabrakan. Belum ada CLI toggle mandiri; OFF jadwal harus tetap mengizinkan backup manual. |
| Speaker OEM / Dolby port | `audio on/off` | Tetap ON | Keputusan sebelumnya selalu ON di kedua mode; jangan ikut dimatikan oleh Audio AI atau Bluetooth. Tidak mengklaim engine Dolby Windows lengkap. |

Huruf A untuk Audio AI di atas adalah **usulan baru**, bukan fakta bahwa mic dan
speaker harus selalu bersama. Bila operator menginginkan dua kontrol mandiri,
calon M=Mic dan S=Speaker akan berbenturan dengan malam/MariaDB/server/sync.
Begitu juga batas jaringan: radio OFF memutus koneksi Wi-Fi; Smart Wi-Fi/TaskFirst
OFF sendiri masih dapat mempertahankan koneksi biasa. Jangan memilih diam-diam.

## Bentrokan nama dan alternatif

| Huruf awal | Nama yang bertabrakan | Usulan pembagian |
|---|---|---|
| C | Camera, Cast | C kamera, E Cast |
| W | Wi-Fi, wallpaper | W jaringan, L latar |
| B | Bluetooth, baca, backup, bingkai | B Bluetooth, R baca, 1 backup bila diinginkan; bingkai masuk C |
| H | HP, hotspot | H HP, J hotspot |
| M | Mic, malam, MariaDB, mata | Audio AI A (atau mic M bila dipisah), N Night Light, S server; mata masuk C |
| S | Speaker, sync, server | Audio AI A (atau speaker S bila dipisah), D Drive Sync; pilih huruf lain untuk server jika S dipakai speaker |
| K / T | Keyboard/kirim, teks/terima | K keyboard dan T teks; kirim/terima tetap satu aksi dengan pilihan file/folder, bukan toggle otomatis |

## Perintah yang sifatnya berbeda

- `ocr layar` dapat diberi calon O sebagai satu aksi memilih area dan menyalin teks,
  bukan ON/OFF. OCR file memerlukan file.
- `kirim FILE` / `terima FOLDER` termasuk alur transfer HP, tetapi tidak otomatis
  dijalankan saat H ON. Usulan bila diperlukan: pemilih aksi/file dalam alur HP;
  bentuknya belum dipilih, jangan membangun menu baru tanpa keputusan tersebut.
- Screenshot sudah mempunyai Print/Alt+Print/Shift+Print. Mute/volume/brightness,
  NumberPad, emoji, Fn+Esc dan gesture memiliki kontrol accepted; pertahankan.
- `bat`/`epp`/`vram` memilih nilai atau profil, bukan sakelar biner. P hanya memakai
  idle/profil kerja yang sudah dimiliki `pc`; tidak mengubah charging/EPP/VRAM.
- `update`, `clean`, `sai`, Git, pemeriksaan status dan backup manual bukan toggle.
  Tidak ada alasan menjalankannya otomatis hanya karena shortcut ON.
- Docker/Vaultwarden, SSH, Touchégg, Wi-Fi native, notifikasi, Thunar dan sinkronisasi
  jam mempunyai kebijakan existing. Jangan mengarang sakelar baru dari kata
  “semua”; kebijakan always-ON/normal tetap berlaku kecuali operator memilih berbeda.

## Bukti teknis yang dipakai kembali

Openbox3.6.1-14 dan map live sudah diuji pada display Xvfb privat: prefix
`W-S-0xc9`, leaf `c W-S-c`, menerima Copilot ditahan+C maupun Copilot dilepas lalu C.
Proof: `~/.local/state/arch-blueprint/copilot-shortcut-proof.d_dzc7ec`.
Uji explicit AltGr-OFF lama hanya bukti kandidat; desain itu sudah ditolak operator.
Alt_R108 berbagi Mod1 dengan Alt_L; bare AltGr-prefix belum berhasil dan belum ada
pembagian AltGr final. Jangan menganggap AltGr modifier independen yang sudah siap.

Belum ada rc.xml/XKB/helper/provider yang diubah. Pertahankan binding live-only
W-a AppFlowy dan seluruh binding GREEN; tidak menimpa rc.xml penuh. Uji berikutnya
hanya untuk implementasi kelompok yang dipilih, menggunakan dummy pada display
privat sebelum uji fisik operator. Jangan mengulang uji media/work-mode yang diterima.
