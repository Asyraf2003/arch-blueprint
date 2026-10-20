# Prompt sesi Codex berikutnya — Arch Frankenstein

Diperbarui: 21 Oktober 2026. Salin blok berikut ke sesi Codex yang membuka
workspace ini. `CURRENT_STATE.md` tetap sumber status operasional utama;
dokumen ini menyampaikan tujuan dan batas pekerjaan sesi berikutnya.

```text
Lanjutkan proyek Arch Blueprint / Personal Arch v2 milik Asyraf.
Worktree: /home/asyraf/projects/arch-blueprint-features
Branch: fix/zenbook-caption-latency
Repository: Asyraf2003/arch-blueprint

TUGAS SESI INI: pahami tujuan, analisis seluruh struktur dan alur rekonstruksi
repo, lalu susun workflow konkret untuk saya periksa. BERHENTI setelah rancangan
disampaikan. Saya harus memeriksa/mengoreksi workflow sebelum implementasi.
Urutan yang saya minta: pahami → analisis → rancang workflow → saya cek →
eksekusi satu pekerjaan terfokus pada satu waktu. Jangan mengerjakan semuanya.

TUJUAN AKHIR

Saya ingin Arch yang mengadaptasi gagasan Nix dan Gentoo, dengan pengalaman
akhir “Welcome to Arch Frankenstein”. Arch/pacman tetap fondasi sebenarnya.

Pada Zenbook UM3406G yang setara dengan mesin acuan (repo menyebut UM3406GA),
saya ingin boot dari Ventoy, mendapatkan repo, menjalankan alur yang jelas,
memasukkan identitas/password/login/pemulihan yang memang diperlukan, lalu
sistem terpasang seperti workstation acuan: aplikasi, tuning, fitur AI, model,
script ~/bin, shortcut, sesi desktop, layanan, dan proyek yang saya pilih.
Targetnya kesetaraan perilaku yang sudah diterima, bukan sekadar paket terpasang.
Identitas mesin yang memang harus unik dibuat ulang sesuai pemilik nativenya.

Alur harus menjelaskan titik mulai sebenarnya: live ISO atau Arch minimal,
instalasi disk/boot/base OS, clone, pemulihan, konfigurasi, hingga desktop siap.
Jangan menganggap git clone sendiri sudah menginstal OS atau memulihkan data.
Saya menginginkan interaksi minimum yang diperlukan; pekerjaan rutin setelah
input berjalan otomatis, dengan hasil dan kegagalan yang dapat dipahami.

Pada hardware berbeda, bagian portable tetap dipasang. Ketidakcocokan fitur
hardware nonkritikal harus dikabarkan dan dilewati, sambil meneruskan bagian
independen yang bisa berjalan. Kegagalan fondasi/dependensi wajib dibedakan
agar tidak melaporkan sistem siap secara palsu. Jangan menerapkan parameter
speaker/kamera/perangkat Zenbook secara membabi buta pada hardware lain.

TIGA FONDASI YANG HARUS DIPERTAHANKAN

1. Arch-native: pacman -Syu tetap jalur update normal. Paket/native service
   tetap mempunyai pemilik yang jelas. Tuning, script dan shortcut operator
   harus dipisahkan agar tidak ditimpa pembaruan paket. Rancang juga deteksi
   perubahan kompatibilitas upstream dan pemulihan bila adapter terganggu.
2. Nix-inspired: rekonstruksi dari sumber eksplisit, portable intent terpisah
   dari adapter host, state GREEN yang jelas, dan pemulihan/pergantian adapter
   ketika dibutuhkan. Ini bukan instruksi pindah ke NixOS atau memasang Nix.
   Hexagonal adalah prinsip pemisahan intent dan implementasi; symlink adalah
   kandidat mekanisme, BUKAN kewajiban untuk semua file. Pilih primitive paling
   kecil sesuai ownership aktual dan kebijakan materialisasi repo yang ada.
3. Gentoo-inspired: tuning terarah untuk komponen seperti Brave dan bagian
   sistem yang relevan, melalui flag, wrapper, config, atau build option bila
   buktinya membutuhkan. Tuning harus tercatat dan ikut rekonstruksi; pacman
   tetap bisa mengelola paket, dengan fallback stock bila sesuai boundary.
   Ini bukan instruksi compile seluruh sistem atau membuka eksperimen baru
   sebelum alur rekonstruksi dasar terbukti.

BACA DAN ANALISIS DAHULU

Baca AGENTS.md → PROJECT_DOCTRINE.md → checkpoint TERATAS CURRENT_STATE.md.
Kemudian petakan struktur repo dan entrypoint eksekusinya. Gunakan dokumen
berikut sebagai pintu masuk, bukan alasan menyalin ulang semua inventaris:
- README.md dan docs/21-clean-reconstruction-runbook.md;
- docs/12-package-reconstruction.md, docs/19-private-recovery.md;
- docs/16-drive-sync-reconstruction.md, docs/10-services-baseline.md,
  docs/11-account-sudo.md;
- desired/portable, desired/host/zenbook, scripts/, pilot/, manifest, unit,
  reconciler dan CI yang benar-benar memiliki boundary terkait;
- docs/32-zenbook-feature-checklist.md dan docs/34-zenbook-shortcut-map.md
  untuk kontrak fitur dan kontrol yang harus terbawa.
Baca detail provider/dokumen tambahan sesuai hubungan dependensi yang ditemukan.
Bedakan desired intent dari core/evidence, snapshot, state generated dan sejarah.

Analisis seluruh struktur pada tingkat ownership dan hubungan dependensi.
Telusuri jalur rekonstruksi sampai aktivasinya: paket native/AUR, user/root,
boot/session, layanan, script, shortcut, asset/model AI, tuning aplikasi/sistem,
penyimpanan data dan input pemulihan. Periksa asumsi hardcoded username, home,
UID, hardware dan path agar input username baru benar-benar bisa digunakan.
Bedakan: sudah ada dan terbukti; ada tetapi belum terhubung ke rekonstruksi;
belum ada; konflik; dan fakta yang masih belum diketahui. Jangan menyimpulkan
kesiapan dari banyaknya file atau CI yang lulus saja.

PRIVATE INPUT, DATA DAN BOOTSTRAP

Saya mengonfirmasi bahwa di GitHub SUDAH ADA repo privat terkait Vaultwarden
dan repo privat berisi kredensial/pemulihan saya. Keduanya harus masuk analisis
alur bootstrap dan rekonstruksi; bukan dianggap dokumen yang baru akan dibuat.
Nama/URL/path persis belum disebut dalam prompt ini. Temukan melalui metadata
GitHub dan referensi repo yang tersedia, lalu periksa struktur, dokumentasi dan
kontrak pemulihannya tanpa menampilkan nilai rahasia. Jika tidak ditemukan atau
akses belum tersedia, tandai GAP dan tanyakan lokasi/akses, bukan isi password.
Jangan mengarang nama repo atau mengklaim isinya sudah dibaca.
docs/19-private-recovery.md sebelumnya memilih Bitwarden Secure Notes untuk
artifact tertentu. Cocokkan catatan itu dengan kedua sumber privat GitHub yang
saya konfirmasi; jangan menganggap Bitwarden satu-satunya sumber atau mengubah
mekanisme pemulihan sebelum hubungan dan pemilik datanya jelas.

Susun daftar input yang harus saya siapkan: jenis input, sumber/owner, tahap
pemakaian, apakah dibuat ulang/restore/login, dan apakah benar-benar wajib.
Nilai rahasia tidak boleh dimasukkan ke prompt, log, commit atau repo ini.
Jangan menjanjikan cukup username/password root bila ternyata masih perlu
akses GitHub, jaringan, akun vault, 2FA, OAuth atau input pemulihan lainnya.

Cakup paling tidak:
- identitas user/root, password dan akses sudo;
- akses awal jaringan, GitHub dan sumber pemulihan dari mesin kosong;
- Vaultwarden: instalasi layanan, pemulihan data dan login adalah hal berbeda;
- Google Drive/rclone: autentikasi, config, data dan sync sesuai owner;
- daftar repo proyek yang dipilih, lokasi clone, .env dan data proyek yang
  memang harus dipulihkan, bukan menganggap clone memulihkan semuanya;
- layanan/aplikasi lain yang membutuhkan login atau artifact privat.
Urutkan dependensinya agar akses pemulihan tidak bergantung hanya pada layanan
lokal yang justru belum dipulihkan. Gunakan bukti/input existing; jangan membaca
atau mempublikasikan isi vault, token, password atau file rahasia untuk audit.

KONDISI EXISTING YANG HARUS DIBAWA

Fitur AI, script, shortcut, tuning dan layanan yang diterima harus masuk jalur
rekonstruksi, bukan hanya kebetulan tersedia pada home mesin lama. Pengembangan
fitur Windows→Linux tetap berlanjut; setiap perubahan yang diterima harus ikut
canonical intent, deployment dan proof sehingga hasil clone tidak tertinggal.
Jangan mengejar semua fitur Windows sebagai prasyarat tanpa akhir untuk rebuild.

Pertahankan GREEN dan pakai bukti CURRENT_STATE. Jangan ulang pengujian yang
sudah diterima tanpa perubahan/dependensi baru yang membuatnya relevan.
Baseline baru/target baru tetap perlu proof rekonstruksi sendiri; hasil simulasi
pada mesin sekarang bukan bukti bahwa target baru sudah setara.

Konteks tertunda, BUKAN instruksi langsung untuk mengerjakan semuanya:
- helpme belum sesuai format operator; penjelasan format masih akan diberikan;
- Copilot+huruf sudah terpasang untuk fitur, Super+huruf untuk aplikasi;
  Super+Copilot dilaporkan masih gagal fisik meskipun private CI/XTest lulus;
- V masih placeholder; VPN sungguhan diminta, provider/config belum dipilih;
- caption dan beberapa kualitas AI belum diterima; HP USB sudah diterima;
- profil AI harian/non-AI kerja sudah diimplementasikan; OEM tuning selalu ON;
- stack PR fitur belum diintegrasikan seluruhnya; jangan menganggap clone main
  sekarang sudah setara workstation. Jangan auto-merge.
Paket proof, backup, receipt, local overlay dan batas penerimaan ada di
CURRENT_STATE. Jangan replay full rc.xml/helpme di atas overlay live yang dikenal.

HASIL YANG SAYA MINTA SEBELUM IMPLEMENTASI

Buat satu rancangan workflow yang sesuai struktur existing, berisi:
1. Pemahaman tujuan akhir dan definisi selesai untuk hardware setara/berbeda.
2. Peta ringkas alur yang sudah ada dan gap kausal dari Ventoy sampai desktop.
3. Pemisahan owner pacman/native, intent/tuning, adapter host, generated state,
   artifact privat dan data; mekanisme minimum untuk pemisahan/update/recovery.
4. Daftar prasyarat dan input operator beserta sumbernya, termasuk pertanyaan
   yang hanya saya yang bisa menjawab. Tanyakan sesudah memeriksa data existing.
5. Urutan pekerjaan berdasarkan dependensi. Untuk setiap pekerjaan: hasil
   konkret, bagian repo yang memiliki perubahan, prasyarat, batas lingkup,
   kriteria lulus, bukti yang bisa digunakan ulang, dan cara pemulihan.
6. Satu pekerjaan pertama yang direkomendasikan beserta alasan pemilihannya.

Simpan rancangan di dokumen yang sesuai dan ringkas hasilnya untuk saya review.
Pada tahap ini lakukan analisis read-only dan penulisan rancangan/handoff saja.
Jangan memasang/mengubah layanan, tuning, package, shortcut, helpme atau VPN;
jangan format, reinstall, reboot atau merge. Gate review ini berasal langsung
dari permintaan saya: “sesi lain buat workflow setelah analisis semua struktur
→ saya cek → eksekusi satu demi satu”.

Setelah workflow saya setujui: kerjakan satu boundary terfokus sampai hasilnya
konkret, lakukan proof sesuai risiko, simpan checkpoint dan pemulihan, lalu
pilih langkah berikutnya dari dependensi yang sudah disetujui. Tidak perlu
meminta izin per perintah rutin dalam lingkup tersebut. Jangan membuka banyak
fitur sekaligus, mengulang mapping yang sudah cukup, membuat framework baru
spekulatif, atau mengaku selesai sebelum target baru terbukti berfungsi.
```
