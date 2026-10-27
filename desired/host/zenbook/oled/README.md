# Pixel Shift eDP-1 permanen

Otomatis setiap startx, independen dari mode PC AI/default. Interval
**60 detik** pilihan operator, radius **±1 piksel**, dan sembilan posisi
dari capture ASUS. Interval asli capture ASUS tetap200detik.
ASUS menyebut efek Pixel Shift nyaris tidak terlihat. Versi Arch menggeser
hasil komposisi seluruh layar melalui Picom, sesuai cakupan yang dipilih
operator. Ini adapter Linux; bukan executable, driver atau firmware ASUS.

Dari root checkout Blueprint, dengan akun pemilik sesi:

```bash
python3 pilot/oled-shift.py reconstruct
python3 pilot/oled-shift.py verify
oled status
```

Host `desired/host/zenbook/reconcile.sh apply` juga memakai jalur reconstruct
ini. Sebelum X11 tersedia, pemasangan menyiapkan startup untuk startx berikutnya.
Paket baseline menyediakan Python, Bash, systemd user, Picom13/public API,
base-devel, pixman/libxcb, xorg-xrandr dan xorg-xset. Plugin C dibangun lokal
melalui API resmi Picom; binary hasil build tidak masuk Git. Header types.h
berasal dari upstream Picom v13 (MPL-2.0), karena paket13-2 tidak memasangnya.

Lima target: `~/bin/oled`, helper `~/.local/libexec/arch-blueprint/oled-shift`,
`oled-render.so` di direktori yang sama, dan dua unit
`blueprint-oled-shift{,-probe}.service` di direktori systemd user.
Installer memeriksa hash/mode/ownership, meng-upgrade receipt empat-file lama,
menolak drift/symlink, dan memulihkan semua target bila copy/receipt gagal.
Satu blok Openbox ditambahkan setelah import lingkungan; bagian lain tetap
utuh. Tidak ada konfigurasi Picom pengguna yang ditimpa. Compositor lain yang
sudah aktif menyebabkan penolakan; worker tidak membunuh atau menggantikannya.

Startup memanggil `oled _session` di luar controller mode PC. Source/helper
**dan plugin** yang baru atau panel yang berubah menjalani probe sembilan
posisi sekitar9detik, lalu worker60detik dimulai. Startup/reconstruct berulang
mempertahankan PID yang valid. Picom adalah anak proses milik unit OLED,
memakai backend XRender, vsync, tanpa shadow/fade atau perubahan geometri window.
Final copy menggeser piksel utuh; tidak ada scale/bilinear. Tepi satu piksel
bisa menjadi hitam. Cursor hardware tetap pada koordinat input aslinya, jadi
selisih visual terhadap target maksimal satu piksel. Full-damage rendering
memakai sumber daya compositor; ini bukan mekanisme panel tanpa biaya rendering.

Kontrol untuk sesi ini:

```bash
oled status
oled off
oled test
oled on
```

`off` menghentikan unit dan compositor yang PID/start-token/command-nya cocok
dengan lease. Desktop asli muncul kembali melalui lifecycle XComposite,
termasuk saat controller crash. Proses lain dan konfigurasi RandR tidak ditulis.
OFF manual berlaku untuk sesi ini; startx berikutnya melanjutkan intent permanen.
Uji native tambahan dengan laporan:

```bash
oled off
python3 pilot/oled-shift.py native
oled on
```

Laporan berada di `~/.local/state/arch-blueprint/oled-shift/native-run.json`.
Proof API memerlukan ack present dari PID renderer dan serial request yang
cocok. Ini terpisah dari pembandingan piksel dan pengamatan fisik operator.
`physical_pixels_verified=false` dan `burn_in_benefit_measured=false` tetap
berlaku: tidak ada pengukuran umur atau degradasi panel.

Worker memeriksa panel/topologi sebelum setiap langkah, melewatkan DPMS-Off,
dan tidak mengejar langkah setelah suspend. Tidak ada xset write, gamma/CTM,
brightness, refresh-rate atau mode write. Penerapan lama melalui RandR
menyebabkan kedip pada host ini, termasuk percobaan API langsung tanpa
mode=None; jalur tersebut sudah diganti. Mengubah interval saja bukan perbaikannya.
Operator mengonfirmasi uji Picom tidak berkedip. Status live/proof terbaru
ada di [CURRENT_STATE.md](../../../../CURRENT_STATE.md).

Tes provider dan proof piksel terisolasi:

```bash
python3 -B tests/test-oled-shift.py
python3 -B tests/test-asus-oled-evidence.py
python3 -B tests/test-oled-render.py
```

Tes render memakai Xvfb dan D-Bus privat, pola wallpaper + window, lalu
membandingkan setiap piksel pada sembilan posisi. Ia tidak membuka display
operator. `OLED_TEST_XVFB` dapat menunjuk binary Xvfb yang sudah diverifikasi;
tanpa dependensi native, script melaporkan SKIP secara eksplisit. Suite OEM
memakai capture terpisah melalui `ASUS_OLED_CAPTURE`, tanpa menyalin binary OEM.
