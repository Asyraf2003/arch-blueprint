# Aturan kerja Arch Blueprint

- Bedakan konfigurasi yang diinginkan di Git dari kondisi aktual host. Periksa pemilik berkas, unit dan proses aktif sebelum mengubahnya.
- Implementasikan otomasi baru dengan Rust di workspace. Batasi Bash pada inisialisasi shell. Biarkan paket dan layanan dikelola alat native.
- Jalankan `update pc` hanya saat diminta karena perintah ini juga memperbarui paket dan merekam konfigurasi.
- Gunakan `blueprint logs` untuk diagnosis dan `blueprint verify-cutover` untuk memeriksa tautan. `blueprint cutover` menjalankan instalasi.
- Pisahkan kunci, token, data pengguna dan cadangan privat dari Git. Uji rekonstruksi di VM terisolasi. Minta persetujuan khusus sebelum mengubah boot, partisi, keamanan atau data fisik.

## GTA V di Zenbook

1. Pulihkan instalasi pribadi di `~/projects/game/Grand Theft Auto V Legacy`, launcher `~/projects/game/GTA5` dan prefix Wine `~/projects/game/prefixes/gtav`. Direktori game bermode 0755. Di `drive_c/users/asyraf/` gunakan direktori biasa untuk `Desktop` dan `Documents`. Saat migrasi, pindahkan hanya pintasan GTA dan `Rockstar Games/GTA V` ke sana. Pertahankan data aplikasi lain di tempat asal.
2. Saat guest keluar, buat `/usr/local/share/guestgames` milik `root:guest` dengan mode 0750 dan direktori kosong `gtav` di bawahnya. Pasang unit `usr-local-share-guestgames-gtav.mount` dari konfigurasi systemd Zenbook lalu aktifkan dengan `systemctl enable usr-local-share-guestgames-gtav.mount`. Unit mengikuti sesi UID 1001.
3. Terapkan `guest-features.json` dan konfigurasi Labwc guest. Di bawah `/usr/local/share/arch-blueprint/guest-home/projects/game/prefixes/gtav/drive_c`, buat `users/guest/Desktop` dan `users/guest/Documents` kosong. Pasang hanya `d3d9.dll`, `d3d10core.dll`, `d3d11.dll` dan `dxgi.dll` dari DXVK 3.2.1 x64 ke `windows/system32`. Gunakan direktori 0755 dan berkas 0644 milik root. Jangan salin profil, registri atau save pemilik.
4. Saat login guest, cek mount baca-saja dengan `findmnt -M /usr/local/share/guestgames/gtav`. Tekan Super + G dua kali beruntun dan pastikan hanya satu GTA V berjalan. Sesudah sesi guest berakhir, pastikan mount dilepas dan login berikutnya mendapat profil kosong.
