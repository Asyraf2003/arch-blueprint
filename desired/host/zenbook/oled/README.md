# Pilot Pixel Shift eDP-1

**Awalnya OFF.** Radius ±1 piksel, interval **60 detik** sesuai keputusan
operator. [Analisis binary ASUS dan batas kesetaraan](../../../../docs/33-asus-oled-pixel-shift.md).
Pilot menggunakan translasi seluruh output Xorg; bukan executable/driver ASUS.

Butuh Python 3, Bash, systemd user, `xorg-xrandr`, `xorg-xset`, Xorg lokal dan
panel eDP-1 sebagai satu-satunya output aktif. Paket tersebut sudah ada dalam
baseline Blueprint. Jalankan dengan akun pemilik sesi, tanpa sudo.

Pemasangan dari root checkout Blueprint:

```bash
python3 pilot/oled-shift.py install
python3 pilot/oled-shift.py verify
```

Empat target: `~/bin/oled`,
`~/.local/libexec/arch-blueprint/oled-shift`, dan dua unit
`blueprint-oled-shift{,-probe}.service` di direktori systemd user.
Installer memeriksa ownership/hash/mode, mempertahankan file yang dimodifikasi,
memulihkan perubahan bila copy gagal, dan tidak memulai/enable service.
Ini pilot mandiri; tidak perlu menjalankan host reconciler atau mengganti
seluruh `~/bin`, helpme, konfigurasi Openbox, ataupun power-idle.

Dari terminal **di dalam Openbox**, uji native terikat waktu:

```bash
python3 pilot/oled-shift.py native
```

Runner memverifikasi empat berkas, mengimpor DISPLAY/XAUTHORITY ke user
manager, menjalankan unit probe, membaca balik sembilan posisi, lalu
memulihkan transform awal. Unit probe memiliki timeout dan `ExecStopPost`
recovery. Laporan tersimpan di
`${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/oled-shift/native-run.json`.
Jika gagal, jurnal unit probe ikut disimpan di laporan. Worker berkala tetap OFF.

Periksa tepi layar, kejernihan teks dan klik pointer. Status API PASS berarti
request dan pembacaan balik RandR cocok, termasuk framebuffer dan restore;
ini belum pengukuran gerak piksel fisik atau pencegahan burn-in. Jika driver
menolak translasi/framebuffer tetap, jangan memaksa ukuran/scale lain.

Setelah uji native lulus dan hasil visual diterima, pilihan untuk sesi ini:

```bash
oled on
oled status
oled off
```

`on` menolak aktivasi tanpa proof untuk byte source dan identitas/mode panel
yang cocok. `off` menghentikan kedua unit dan menjalankan recovery. Tidak ada
autostart atau enable lintas boot. Jika sesi X lama sudah hilang, receipt
lamanya dapat dibersihkan tanpa mengubah sesi baru. Bila transform diubah
aplikasi lain atau panel/mode berubah, recovery berhenti dan mempertahankan
lease; periksa penyebab sebelum menghapusnya.

Perubahan source helper atau panel/mode membutuhkan uji native baru. Protokol
native menyimpan `physical_pixels_verified=false` dan
`burn_in_benefit_measured=false`: jangan mengubah kedua klaim itu menjadi PASS
berdasarkan fixture, timer atau status service saja.

Suite lokal (display dan provider tiruan; tidak menyentuh layar):

```bash
python3 -B tests/test-oled-shift.py
python3 -B tests/test-asus-oled-evidence.py
```

Suite evidence memakai capture OEM pada clone `pc` terpisah, atau path melalui
`ASUS_OLED_CAPTURE`. Ia SKIP jika capture tidak tersedia; tidak menyalin OEM ke
fixture. Rekonstruksi baru dapat memasang pilot melalui installer di atas,
tetap OFF sampai uji native pada target tersebut selesai. Helper, unit dan
CLI harus dipasang sebagai satu bundle; `oled` adalah fitur owner-only pada
manifest guest.
