# Pixel Shift eDP-1 permanen

**Otomatis setiap startx, independen dari mode PC AI/default.**
Radius ±1 piksel, interval **60 detik** sesuai keputusan
operator. [Analisis binary ASUS dan batas kesetaraan](../../../../docs/33-asus-oled-pixel-shift.md).
Menggunakan translasi seluruh output Xorg; bukan executable/driver ASUS.

Butuh Python 3, Bash, systemd user, `xorg-xrandr`, `xorg-xset`, Xorg lokal dan
panel eDP-1 sebagai satu-satunya output aktif. Paket tersebut sudah ada dalam
baseline Blueprint. Jalankan dengan akun pemilik sesi, tanpa sudo.

Pemasangan dari root checkout Blueprint:

```bash
python3 pilot/oled-shift.py reconstruct
python3 pilot/oled-shift.py verify
```

Empat target: `~/bin/oled`,
`~/.local/libexec/arch-blueprint/oled-shift`, dan dua unit
`blueprint-oled-shift{,-probe}.service` di direktori systemd user.
Installer memeriksa ownership/hash/mode, mempertahankan file yang dimodifikasi,
dan memulihkan perubahan bila copy gagal. Ia menambahkan satu blok OLED pada
Openbox setelah import lingkungan X11, tanpa mengganti bagian konfigurasi lain.
`install` hanya memasang file/startup; `reconstruct` juga mengaktifkan worker jika
DISPLAY tersedia. Host `desired/host/zenbook/reconcile.sh apply` memanggil
jalur reconstruct yang sama. Paket `xorg-xrandr` menjadi dependensi eksplisit.

Startup memanggil `oled _session` di luar controller mode PC, mengimpor
DISPLAY/XAUTHORITY, dan memakai saved proof untuk source/panel yang cocok.
Jika proof belum ada atau helper berubah, startup menjalankan probe otomatis
sekitar9detik sebelum worker. Startup berulang mempertahankan worker yang sama.
Worker sesi X yang lama dipulihkan/diganti saat sesi baru dimulai. Tidak ada
service enable sebelum display siap; blok Openbox yang persisten adalah owner
aktivasi setiap login/startx, termasuk setelah reboot.

Dari terminal **di dalam Openbox**, uji native manual tambahan (stop dahulu):

```bash
oled off
python3 pilot/oled-shift.py native
oled on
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

Kontrol manual untuk sesi ini:

```bash
oled on
oled status
oled off
```

`on` menolak aktivasi tanpa proof untuk byte source dan identitas/mode panel
yang cocok. `off` menghentikan kedua unit dan menjalankan recovery; startup
permanen tetap ada dan aktif kembali pada startx berikutnya. Jika sesi X lama sudah hilang, receipt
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
fixture. Rekonstruksi baru memasang startup lalu menguji target otomatis ketika
Openbox tersedia, sebelum mengaktifkan worker. Helper, unit dan
CLI harus dipasang sebagai satu bundle; `oled` adalah fitur owner-only pada
manifest guest.

Uji host asli mencakup sembilan posisi, interval nyata60s, startup/reconstruct
berulang tanpa duplikat, serta SIGKILL worker → ExecStopPost restore → restart
otomatis. Unit memakai `Restart=on-abnormal`; kegagalan validasi biasa tidak
diulang tanpa batas. Bukti lokal ada pada
`~/.local/state/arch-blueprint/oled-shift/native-permanent.json`.
Sistem tetap aktif setelah uji. Reboot/resume nyata dan penerimaan visual/efek
anti-burn-in belum diklaim. Perubahan mode AI/default diuji dengan provider
terisolasi; mode host aktif tidak diganti untuk pengujian.
