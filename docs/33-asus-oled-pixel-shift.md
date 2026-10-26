# ASUS UM3406GA Pixel Shift: bukti dan pilot Openbox

Tanggal analisis: 26 Oktober 2026. Fokusnya pergeseran piksel saat digunakan.
Pengaturan idle/display-off tetap dimiliki `bat` dan mode harian/kerja `pc`.

## Sumber data asli

Capture dipertahankan di repository `Asyraf2003/pc`, direktori
`pc/zenbook-um3406ga/`:

- `windows-oled-care-evidence-2026-09-26.md`: pengamatan UI, proses, signature,
  batas interpretasi dan pointer ke data mentah.
- `raw/oled-care-2026-09-26/AsusOLEDShifter.exe`: helper native x86-64 versi
  **1.0.21.0**, dipanggil MyASUS 4.0.77.0 dengan `-EnableShifter`.
- `raw/oled-care-2026-09-26/config.ini`: `RunningState=true`, `ShiftInterval=200`.
- `SHIFTER-METADATA.txt`, `SHIFTER-SIGNATURE.txt`, `PROVENANCE.txt` dan
  `SHA256SUMS.txt`: provenance capture, signature ASUS yang diamati di Windows.
- `asusoledcare.inf` dan `OLED Care Screensaver.scr`: jalur **Pixel Refresh**,
  terpisah dari helper **Pixel Shift**.

Binary yang dianalisis memiliki SHA-256
`017ecf78ea961946df4c90c12a3f2a28ae8c714c1e0454f8175823e1e09efb60`,
sama dengan checksum capture. Binary OEM hanya dibaca dari clone terpisah;
tidak dijalankan lewat Wine, disalin ke Blueprint atau didistribusikan ulang.

Checksum `config.ini` dalam working tree berbeda karena normalisasi newline
Git: LF menghasilkan `f2b5144126685c294e9f80b42ed2ee83abcdd4a667a134d73cf16b9136ee8071`;
konversi kembali ke CRLF menghasilkan checksum capture
`4a7a8bd08c983dc7a8d41e82d43a214a5a0ef4cc1d081337fbb0366e56678e11`.
Nilai INI tetap sama. Berkas capture tidak diubah selama analisis.

## Temuan baru dari instruksi binary

Alamat berikut adalah **RVA**, bukan posisi byte berkas. Image base binary
adalah `0x140000000`. Deductions hanya berlaku untuk hash/version di atas.

| Batas yang dulu belum diketahui | Bukti instruksi | Kesimpulan terbatas |
|---|---|---|
| Satuan `ShiftInterval` | RVA `0xdaed` memuat key INI, `0xdafb` memanggil `GetPrivateProfileIntW`, `0xdb07` menyimpan hasil di member `+0x250` | Nilai konfigurasi diteruskan ke member interval |
| Timer desktop | `0xddb1`: member `+0x250 × 0x3e8`; `0xddc8`: import `SetTimer` | `200 × 1000 = 200000 ms`, yaitu **200 detik** pada jalur ini |
| Timer FSE | `0xd8a7`: member yang sama ×1000; `0xd8bf`: `WaitForMultipleObjects` | Jalur move FSE juga memakai interval dalam detik |
| Default internal | `0xbd09` mengisi member interval dengan `0xc8` | Default binary juga **200 detik** |
| Radius wallpaper/ikon | `0xbd43` dan `0xbd71` mengisi member radius `+0x2a0` dan `+0x2c8` dengan 1; generator di `0x11b90` dan `0x11cb0` | Radius awal kedua jalur **1 piksel** |
| Offset FSE | `0xd54c` menunjuk tabel RVA `0x56f60`; `0xd779` membaca pasangan int32; `0xd841` memanggil `SetWindowPos` | Tabel berisi sembilan pasangan offset di bawah |

Tabel posisi FSE yang diekstrak langsung:

```text
(0,0), (1,0), (1,1), (0,1), (-1,1),
(-1,0), (-1,-1), (0,-1), (1,-1)
```

Jalur wallpaper menyusun posisi spiral; jalur ikon menggunakan perubahan
antarposisi dan pembalikan arah. Jangan menganggap tabel FSE adalah seluruh
algoritma desktop Windows. Ada pemeriksaan gaming fullscreen, allowlist,
pemilihan monitor serta stop/restart timer saat suspend/resume.

Allowlist constructor memuat pasangan kelas/identitas `explorer.exe`,
`ApplicationFrameWindow`, Xbox/GamingApp dan ArmouryCrateSE. Jalur desktop
melakukan `ShiftWallPaper` dan `ShiftDesktopIcon`. Ini **tidak membuktikan**
setiap window aplikasi biasa ikut bergeser atau seluruh scanout panel digeser.

Script berikut memeriksa hash binary, key INI, import target instruksi,
perkalian interval dan tabel offset secara read-only:

```bash
python3 scripts/analyze-asus-oled-shifter.py \
  ../arch/pc/pc/zenbook-um3406ga/raw/oled-care-2026-09-26/AsusOLEDShifter.exe \
  --config ../arch/pc/pc/zenbook-um3406ga/raw/oled-care-2026-09-26/config.ini
```

Ini menutup GAP **analisis statis** interval/radius. Trace runtime Windows,
proteksi firmware/panel mandiri, efektivitas pengurangan burn-in, umur layar,
dan kompensasi panel tetap belum dibuktikan.

## Keputusan implementasi Openbox

Operator memilih pilot **seluruh output eDP-1**, awalnya **OFF sampai uji
native selesai**, kemudian meminta interval **60 detik**, radius tetap ±1 px.
Setelah native PASS, operator menetapkan fitur **permanen pada PC dan repo**
di semua mode AI/default. Keputusan terbaru ini menggantikan batas pilot OFF.
Ini adaptasi Linux yang cakupannya lebih luas daripada helper desktop ASUS.
60 detik adalah kebijakan operator, bukan angka OEM atau efektivitas terukur.

Adapter memakai translasi RandR bilangan bulat dengan `nearest`; tidak
menggeser geometri window Openbox, memaksa compositor, atau mengubah gamma,
CTM, wallpaper, kecerahan maupun pengaturan idle. Satu piksel di tepi dapat
terpotong; API/driver boleh menolak transform dengan framebuffer tetap.
Keduanya perlu dibuktikan pada layar asli. `nearest` mencegah pemilihan filter
bilinear otomatis, tetapi kejernihan fisik masih perlu pemeriksaan visual.

Pilot menolak output eksternal aktif, scaling, rotasi/refleksi, panning,
transform/filter pengguna dan identitas panel yang tidak sesuai. Perubahan
topologi menghentikan worker; recovery memulihkan hanya transform milik pilot
dan mempertahankan ukuran framebuffer terkini bila monitor lain ditambahkan.
Tidak ada pemaksaan mode/resolusi/refresh-rate atau dukungan Wayland.

Worker menunggu **60 detik** antar langkah, melewatkan layar yang DPMS-nya
Off dan tidak mengejar jadwal yang terlewat saat suspend. `ExecStopPost`
menjalankan recovery setelah stop, kegagalan, timeout atau worker dibunuh.
Lease ditulis sebelum request transform agar kedua sisi kegagalan parsial bisa
dikenali. Transform yang diubah pihak lain tidak ditimpa. Bila X/driver gagal
merespons atau identitas panel berubah, lease dipertahankan sebagai recovery
yang belum selesai; ini tidak boleh dilaporkan sebagai pemulihan berhasil.

## Pemasangan dan pengujian

Lihat [petunjuk pemasangan](../desired/host/zenbook/oled/README.md). Installer
memasang empat berkas user dan blok startup Openbox yang terpisah dari mode PC,
tanpa sudo dan tanpa mengubah receipt seluruh direktori `~/bin`. Jalur
rekonstruksi host memasang startup dan mengaktifkan worker bila X11 tersedia;
tanpa display, startup dijalankan saat startx berikutnya. Uji native otomatis
hanya diperlukan jika saved proof source/panel tidak cocok.

Hasil lokal pada 26 Oktober 2026: **117 tes PASS**, termasuk15 proof unchanged
yang digunakan ulang (binary5 dan bat10):

| Suite | Tes | Cakupan |
|---|---:|---|
| `tests/test-oled-shift.py` |44| Translasi/restore,44 kontrak termasuk startup permanen, cold start/changed proof, kedua mode PC, ulang startup/reconstruct, X logout/replacement, drift/rollback dan unloaded units |
| `tests/test-asus-oled-evidence.py` |5| Binary asli/import/instruksi, penolakan binary berubah, INI tidak dieksekusi, checksum CRLF, capture tetap |
| `tests/test-bat-boot-defaults.py` |10| Regresi kebijakan power/idle existing |
| `tests/test-guest.py` |37| Guest tetap terisolasi dan OLED owner-only |
| `tests/test-zenbook-cli.py` |21| Regresi CLI/helpme, mode executable dan input controls |

AST/JSON/Bash syntax dan whitespace PASS. Pemasangan lokal4/4 berkas
terverifikasi, tanpa enable/autostart. Pembatasan executor yang sebelumnya
menolak X11/user bus telah berubah menjadi akses penuh pada26Oktober.
`systemd-analyze --user verify` untuk kedua unit sekarang **PASS**.

**Uji host asli PASS**, dengan helper SHA-256
`5456572d0afb5a776464f4c976529e182faaf9a633bb8ccf000482f835a859cc`:

- Probe sembilan posisi membaca balik seluruh offset RandR, mempertahankan
  framebuffer1920×1200, lalu memulihkan matriks identitas dan menghapus lease.
  Bukti: `~/.local/state/arch-blueprint/oled-shift/native-run.json` dan
  `native-probe.json`, mulai26Oktober19:35:16 WITA.
- Jalur worker asli diuji dalam unit sementara dengan batas waktu75detik dan
  ExecStopPost recovery. Translasi pertama `(1,0)` terbaca pada**60,546detik**
  sejak runner memulai service (observasi polling, bukan interval presisi
  milidetik). Filter `nearest` dan framebuffer1920×1200 cocok; setelah stop,
  transform awal pulih dan lease tidak tersisa. Bukti `native-cadence.json`,
  mulai19:39:21 WITA, `pass=true` dan `restored=true`.
- Unit production dan probe kembali `inactive`. Tidak ada enable/autostart,
  aktivasi production menetap atau penerimaan visual otomatis pada fase pilot.

**Penerapan permanen berikutnya PASS:** helper terbaru diuji ulang otomatis
oleh startup; service production sekarang berjalan terus di luar mode PC.
`native-permanent.json` membuktikan startup/reconstruct berulang menjaga PID,
perubahan Openbox hanya blok OLED, pergeseran nyata±1px, dan SIGKILL worker
diikuti pemulihan netral serta restart otomatis dengan PID baru. Blok startup
yang persis terpasang juga dieksekusi ulang tanpa duplikasi. `pc.owned` tidak
menganggap worker OLED sebagai worker AI; kedua jalur mode diuji terisolasi
tanpa mengganti mode host/jaringan. Sistem ditinggalkan ACTIVE dan startup
persisten. Reboot/startx penuh tidak dipaksa; persistensi config/startup dan
jalan entrypoint sudah terbukti, observasi reboot/resume tetap terpisah.

Ini membuktikan API/driver menerima translasi dan worker mengikuti pilihan
60detik pada konfigurasi host ini. Pemeriksaan fisik/visual oleh operator,
kenyamanan tepi/pointer, lifecycle resume/reboot dan manfaat burn-in tetap
belum diterima; `physical_pixels_verified` tetap `false`.

Status uji host terbaru dipertahankan dalam `CURRENT_STATE.md`.
Log fixture yang mencetak `OLED_NATIVE_API=PASS` adalah
simulasi provider; hanya hasil `pilot/oled-shift.py native` di Openbox host
yang dapat menjadi proof native API. Keberhasilan API belum membuktikan
pergerakan piksel fisik, kenyamanan pointer/tepi, resume/reboot atau manfaat
anti-burn-in jangka panjang.

## Referensi primer

- [ASUS MyASUS Device Settings](https://www.asus.com/support/faq/1045651/):
  Pixel Shift, Pixel Refresh dan Target Mode memiliki mekanisme terpisah;
  fitur bergantung model. Tidak memberikan angka interval/offset UM3406GA.
- [ASUS notebook screen maintenance](https://www.asus.com/support/faq/1044809/):
  langkah perawatan umum, bukan spesifikasi algoritma shifter unit ini.
- [Manual xrandr Arch/X.Org](https://man.archlinux.org/man/xrandr.1.en):
  matriks translasi output, pemilihan filter, framebuffer dan batas Xwayland.
- [Microsoft SetTimer](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-settimer)
  dan [WaitForMultipleObjects](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-waitformultipleobjects):
  parameter timeout kedua API memakai milidetik; dasar interpretasi ×1000.
