# Aturan kerja Arch Blueprint

- Bedakan konfigurasi yang diinginkan di Git dari kondisi aktual host. Periksa pemilik berkas, unit dan proses aktif sebelum mengubahnya.
- Implementasikan otomasi baru dengan Rust di workspace. Batasi Bash pada inisialisasi shell. Biarkan paket dan layanan dikelola alat native.
- Jalankan `update pc` hanya saat diminta karena perintah ini juga memperbarui paket dan merekam konfigurasi.
- Gunakan `blueprint logs` untuk diagnosis dan `blueprint verify-cutover` untuk memeriksa tautan. `blueprint cutover` menjalankan instalasi.
- Pisahkan kunci, token, data pengguna dan cadangan privat dari Git. Uji rekonstruksi di VM terisolasi. Minta persetujuan khusus sebelum mengubah boot, partisi, keamanan atau data fisik.
