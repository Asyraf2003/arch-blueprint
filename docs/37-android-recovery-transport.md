# Evaluasi transport recovery Android ↔ PC

Pekerjaan C dari [workflow36](36-android-pc-recovery-workflow.md),
[Issue159](https://github.com/Asyraf2003/arch-blueprint/issues/159).
Status aktual dan source/CI tetap di checkpoint teratas CURRENT_STATE.

## Kandidat yang memiliki bukti native

Gunakan Termux pada Android, penyimpanan privat aplikasinya, OpenSSH/SFTP
untuk transfer, dan age untuk ciphertext paket. Ini masih kandidat untuk POCO F6:
fixture native Linux sudah lulus; pemasangan, pairing dan proses Android belum
dibuktikan. Tidak membuat aplikasi Android, protokol kripto atau installer kedua.

Alasannya berkaitan dengan bootstrap. SSH/SFTP berjalan dari terminal tanpa
desktop; age sudah menjadi format backup Vault existing. Kedua paket tersedia
di [recipe OpenSSH Termux](https://github.com/termux/termux-packages/blob/master/packages/openssh/build.sh)
dan [recipe age Termux](https://github.com/termux/termux-packages/blob/master/packages/age/build.sh).
Ketersediaan recipe bukan bukti paket terpasang/sehat pada HP operator. Di Arch,
pacman tetap menyediakan provider yang belum ada; jangan mengasumsikan age
sudah ada pada setiap ISO atau menyertakan binary download tersembunyi.

KDE Connect memiliki CLI tetapi memakai D-Bus pada
[source upstream](https://invent.kde.org/network/kdeconnect-kde/-/blob/master/cli/kdeconnect-cli.cpp).
Preferensi SSH untuk bootstrap adalah penilaian biaya dependensi, bukan klaim
bahwa KDE Connect mustahil dipakai tanpa desktop. Owner qrcp existing tetap
untuk transfer personal; acceptance-nya tidak menjadi bukti transfer recovery.

## Penyimpanan dan akses awal

- Android: kandidat direktori khusus di dalam home Termux, mode0700; material
  pembuka mode0600. Home default berada di private app data, bukan Downloads,
  shared storage, atau direktori ekspor SAF. Lihat
  [layout resmi Termux](https://github.com/termux/termux-packages/wiki/Termux-file-system-layout).
  Ini mengandalkan isolasi aplikasi Android; belum merupakan integrasi Android
  Keystore atau janji bahwa biometrik saja membuka paket.
- PC: direktori recovery privat di luar checkout Git, dengan owner pengguna
  yang dipilih. Path final mengikuti consumer existing pada pekerjaan D/E.
  Snapshot sementara, log dan pembuka tidak menjadi isi repo baru.
- Akses GitHub pertama sudah mempunyai jalur tersendiri di README privat:
  device login `gh` melalui browser HP, lalu clone privat. Token di dalam kit
  tidak boleh menjadi satu-satunya cara mengambil panduan atau kode pembuka kit.
  Panduan menguji jalur device login ini sendiri pada target nanti.
- Repo Blueprint/privat memuat code, metadata nonrahasia dan satu panduan
  operator. Instruksi Android lengkap baru dipasang di README yang sama setelah
  jalur aktual jelas; operator tidak perlu membaca dokumen teknis ini.

[Upstream Termux](https://github.com/termux/termux-app#installation) membedakan
sumber APK dan tanda tangannya; pergantian sumber membutuhkan uninstall.
POCO F6 terbukti memakai Android16/SDK36/user0. Guard ABSENT pada awal
penyambungan kini historis: operator memasang Termux Play Store
`googleplay.2026.10.09`, code142, installer com.android.vending. Itu versi modern;
[upstream Play](https://github.com/termux-play-store) menjelaskan codebase dan
paketnya berbeda dari F-Droid. Jangan mencampur repository kedua sumber.

Screenshot `~/download/tes.jpeg` membuktikan daftar paket dari termux.net gagal
(koneksi ditolak), lalu openssh/age tidak ditemukan. Ini PHONE_PACKAGES=FAIL,
bukan bukti kedua paket tidak tersedia. Pada PC, HTTPS gagal verifikasi nama
host melalui DNS bawaan tetapi berhasil lewat alamat publik dengan verifikasi
TLS tetap aktif; shell HP juga resolve alamat pada screenshot. Itu membatasi
sebab pada jalur konektivitas/DNS, belum membuktikan penyebab/provider HP.
DNS/VPN tidak diubah. Request host ke main repo F-Droid juga timeout, sehingga
pergantian app sendiri belum menjadi bukti jaringan sehat.

Operator mengonfirmasi aplikasi baru belum berisi data penting dan menyetujui
pergantian ke F-Droid, lalu memasangnya sendiri. Metadata23Oktober membuktikan
**0.118.3/code1002, installer org.fdroid.fdroid, user0 installed/launched**.
Operator sudah menjawab pemeriksaan paket=READY; jangan uninstall/install atau
mengulang paket untuk reconfirm. Batas berikut ialah sesi pairing USB yang
dituntun README privat. APK host juga lengkap dari HTTPS dan
hash cocok indeks, tetapi tidak dipakai; native Java menolak signature SHA1
indeks tersebut, sehingga verifikasi signature tidak diklaim atau dilemahkan.

Guide memakai native mirror selection dan strict APT update untuk persiapan
baru. Untuk persiapan yang sudah selesai, ada shortcut command/version saja.
PHONE_PACKAGES=READY hanya membuktikan tahap terminal; SSH/pairing dan alur HP
dua arah tetap memerlukan proof tersendiri. State artefak, source/CI dan boundary
terkini disimpan pada CURRENT_STATE. DNS/VPN HP tetap tidak diubah.

## Kontrak pairing yang harus ditutup pada HP

Operator menanyakan koneksi USB. Kandidat uji awal: kabel data → ADB USB yang
diizinkan operator → port-forward ke SSH Termux. ADB mendukung penerusan port
host ke port perangkat menurut [manual Android](https://developer.android.com/tools/adb#forwardports).
Ini usulan rute transport, belum bukti POCO. Gunakan satu endpoint/forward milik
pekerjaan, pemilihan perangkat eksplisit dan cleanup hanya resource miliknya;
jangan mengganggu server ADB shared atau memakai `adb kill-server` global.
Forward tidak mengubah ADB menjadi pembaca private app data; SSH tetap berjalan
sebagai pengguna Termux dan tetap memerlukan validasi peer/enrollment sendiri.

Langkah fisik awal ialah menghubungkan kabel data, membuka kunci HP, mengaktifkan
USB debugging di Developer options dan menerima prompt komputer yang benar.
[Android](https://developer.android.com/tools/adb#Enabling) menjelaskan syarat itu;
[Xiaomi](https://www.mi.com/global/support/faq/details/KA-168765/) menjelaskan
cara memunculkan Developer options melalui OS/MIUI version. Label menu aktual
tergantung versi HyperOS. Setelah operator menyambungkan HP, sysfs melihat
2717:ff48 dengan ADBff:42:01 dan normal-user read/write. Satu ADB foreground privat
dengan pemilihan USB eksplisit berhasil membaca metadata, lalu dihentikan/wait.
Belum ada forward SSH atau perubahan app/file HP. USB untuk uji ini tidak menambah
pegangan darurat atau mengubah kebijakan tanpa media USB wajib.

Transfer memakai identitas SSH per perangkat, terpisah dari pembuka data age.
Mengganti perangkat menghasilkan identitas SSH baru; pembuka ciphertext lama
tetap dipertahankan sampai re-encryption/restore terbukti. Tidak ada password
baru yang wajib dihafal sebagai pegangan darurat kelima.

Pairing pertama harus memberi dua persetujuan: pengguna memeriksa fingerprint
host dari perangkat yang benar dan endpoint menerima public key perangkat
pasangannya. `ssh-keyscan` saja tidak membuktikan identitas. Setelah enrollment,
pakai known_hosts khusus dan `StrictHostKeyChecking=yes`; peer berubah/asing
memerlukan pairing eksplisit, tidak otomatis dipercaya. Perilakunya dijelaskan
oleh [manual OpenSSH](https://man.openbsd.org/ssh_config#StrictHostKeyChecking).

Operator kini menjawab PHONE_PACKAGES=READY. Percobaan bootstrap pertama gagal
sebelum script HP berjalan: curl tidak dapat terhubung dan PC session kedaluwarsa.
Proof native membuktikan cases kosong serta semua owner/mapping ditutup. Perbaikan
menempatkan perintah PC foreground yang runnable sebelum blok HP, menampilkan
expiry dan menuntun restart dari PC saat sesi habis. Jangan mengulang paket atau
menyebut provider SSH gagal dari kegagalan lifecycle ini.
 Manual experiment
`tests/manual-android-usb.py` + `tests/android-usb-peer.sh` menutup batas berikutnya:
PC client → Termux SFTP server, hanya sementara dan dummy. Public bootstrap
script/key/age recipient diantar lewat satu native ADB reverse ke HTTP loopback
PC; tidak ada private key, file personal atau secret pada HTTP root. SSH di HP
memakai direktori/config/key khusus dan bind loopback, bukan mengubah owner SSH
existing. PC forward baru memakai tcp:0. Kedua resource memakai no-rebind dan
cleanup hanya resource miliknya menurut
[manual ADB](https://android.googlesource.com/platform/packages/modules/adb/+/refs/heads/main/docs/user/adb.1.md).

Operator membaca fingerprint yang dibuat di HP dan memasukkannya di PC sebelum
SFTP. Script tidak mempercayai keyscan sendiri. README privat menuntun satu blok
bootstrap HP setelah PC siap. Phone session dibatasi15menit, PC30menit; peer
STOP menutup child SSH miliknya. Ini menguji penyedia pada foreground HP nyata,
belum owner paket atau daemon background. Tidak ada plugin/izin storage bersama,
password baru, perubahan DNS/VPN, atau akses secret existing.
Fixture Linux sebelumnya belum membuktikan pairing/USB ini; hasil actual baru
harus dicatat terpisah setelah operator menjalankan bootstrap dan fingerprint.

Session transfer diaktifkan saat diperlukan dan ditutup setelah selesai/gagal.
Jangan bergantung pada daemon Android yang hidup terus: upstream mencatat
kemungkinan proses dihentikan Android. Layar/foreground, izin dan perilaku
background POCO harus diuji sebelum memberi status siap.

## Hasil eksperimen provider

Jalankan sebagai pengguna biasa:

```bash
python3 -B tests/native-recovery-transport.py
```

Ini hanya petunjuk developer/CI. Ia memakai key dan data dummy baru pada satu
direktori sementara0700 di NSS home pengguna, server127.0.0.1 pada port acak,
konfigurasi SSH tersendiri dan internal-sftp tanpa login shell/forwarding.
Tidak mengubah ~/.ssh, service SSH existing, aplikasi HP atau file personal.
StrictModes dipertahankan; direktori /tmp sebelumnya ditolak karena ancestor
world-writable, sehingga fixture dipindah ke private home.

| Kasus native | Hasil lokal dan maknanya |
| --- | --- |
| SFTP put/get ciphertext lalu age decrypt | Byte ciphertext dan plaintext dummy tetap sama pada dua arah |
| Pin host berbeda | Koneksi ditolak sebelum upload |
| Host belum didaftarkan | Koneksi ditolak; known_hosts tidak diisi otomatis |
| Client key belum didaftarkan | Tidak dapat mengunggah file |
| Ciphertext dipotong/diubah | age mengembalikan nonzero; output parsial tidak dianggap selesai |
| Client diputus saat upload, lalu retry | Ada file `.part` tidak lengkap; salinan sebelumnya tetap utuh; retry lengkap dapat didekripsi |

Seluruh6 kasus lokal dan [CI39785749318](https://github.com/Asyraf2003/arch-blueprint/actions/runs/39785749318)
job119848367770 PASS pada source `bd89e3edc9ffcf9db5c71c415856fd7495ffca0e`.
[PR160](https://github.com/Asyraf2003/arch-blueprint/pull/160) merged sebagai
`4ec1cfc33a957adf7ea6986ce57dae48efe76374`. CI memakai provider distro runner dan
dummy yang sama. Ini belum bukti
interoperabilitas binary Android, kecepatan HP/Wi-Fi, snapshot Vault, atau restore
consumer. Tidak ada secret nyata diekspor maupun uji accepted lain diulang.

## Hasil POCO F6 nyata — foreground/dummy

Sesi14095 pada23Oktober2026 menutup `ANDROID_USB_INTEROPERABILITY=PASS`, exit0.
Tested runtime source `b2cdf234f1e77d22383c4c3194c326dc977ef215`; syntax/ShellCheck
CI39860416360/job120109376906 PASS. Proof asli di lokasi privat yang dicatat
CURRENT_STATE; tidak meng-commit key atau gambar HP. Operator memberi gambar
HP tes2.jpeg; fingerprint dari gambar itu dibandingkan sebelum SFTP. Operator
juga mengonfirmasi PHONE_SESSION=CLOSED sesudahnya.

| Pemeriksaan HP nyata | Hasil |
| --- | --- |
| Fingerprint dari HP cocok sebelum enrollment | PASS |
| age HP → decrypt PC, byte sama | PASS |
| age PC → decrypt HP, hash sama | PASS |
| Host belum dikenal ditolak | PASS |
| Host berubah ditolak | PASS |
| Client key tidak terdaftar ditolak | PASS |
| Ciphertext terpotong ditolak native age HP | PASS |
| Upload client diputus, salinan sebelumnya utuh, retry byte-identik | PASS; partial261,120bytes |

Cleanup empat komponen TRUE: SSH HP ditutup, forward dihapus, reverse dihapus,
HTTP/ADB milik runner dihentikan/wait. Tidak ada sesi aktif yang perlu diulang.
Dua percobaan membuka runner kedua ditolak karena ADB milik sesi pertama masih
aktif; itu menjaga owner, bukan kegagalan provider HP. Guide menegaskan satu
terminal PC/sesi READY. Warning UsePAM pada build Termux tidak fatal; directive
yang diabaikan itu dihapus hanya dari template Android tanpa mengulang proof
hardware yang sudah diterima.

Provider yang dipilih untuk D ialah private app storage Termux + native
OpenSSH/SFTP + age, foreground dan on-demand melalui USB. Bukti ini tidak
menguji cabut kabel fisik, proses Android background, Keystore/biometrik,
pairing produksi persisten, snapshot Vault, consumer installer, atau uji guide
mandiri/fresh target. Jangan melaporkan workstation GREEN dari hasil ini.

## Batas menuju paket dan installer

Native transfer tidak menerbitkan snapshot sukses. Pekerjaan D harus memakai
staging dengan nama terpisah, menunggu status transfer dan **akhir dekripsi**,
memeriksa manifest/hash/revisi serta kelengkapan owner, baru mempromosikan versi.
[age](https://github.com/FiloSottile/age/blob/main/doc/age.1) dapat mengeluarkan
prefix plaintext yang terautentikasi sebelum menemukan kerusakan pada bagian
berikutnya. File output ada/nonkosong atau SFTP exit0 belum cukup. Jangan
stream plaintext langsung ke installer atau mengganti versi sukses saat transfer
belum tervalidasi.

Snapshot mempertahankan source aplikasi, state mutable dan pembuka yang berbeda
sesuai mapping workflow36. Backup Vault/keyring memakai mekanisme konsisten owner
existing; tidak menyalin database live sembarangan atau seluruh home. D boleh
mengarsipkan kit terenkripsi; tiga folder personal Drive tetap file raw terpisah.

Recipient perangkat memungkinkan pemulihan antarperangkat. Pembuka darurat
yang dilindungi passphrase independen tetap perlu desain/tes tersendiri; age
tidak menggabungkan `--passphrase` dan daftar recipient dalam satu perintah.
Jangan menjanjikan satu ciphertext dapat dibuka dengan password Google atau
backup code Google. Lokasi salinan ciphertext ketika kedua perangkat hilang
tetap keputusan setelah jalur utama ditutup.

Reuse C foreground/dummy PASS; jangan re-pair/ulang tanpa sebab baru. Kontrak
dummy package D1 berada di [docs38](38-recovery-package-envelope.md); status dan
next slice hanya di CURRENT_STATE.md. Consumer E dan README F mendahului VM G.
Migrasi/export nyata menunggu proof path pemulihannya.
