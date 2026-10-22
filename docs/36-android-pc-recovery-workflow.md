# Rancangan pemulihan Android ↔ PC

Tanggal: 22 Oktober 2026.
Status: workflow disetujui; status operasional dan next slice hanya di CURRENT_STATE.md.
Branch rancangan: `docs/android-pc-recovery-workflow`, dari
`fix/zenbook-caption-latency@ce4e957885236a3ad52d2148bef8605c07d058ed`.
Status operasional tunggal tetap [CURRENT_STATE](../CURRENT_STATE.md).
Riwayat diskusi: [Issue155](https://github.com/Asyraf2003/arch-blueprint/issues/155)
dan [PR156](https://github.com/Asyraf2003/arch-blueprint/pull/156).
PR156 merged `f5e84d232c921bc46d7b243b9b6554ab907b0c0e` setelah operator meminta
eksekusi. Branch implementasi A/B: `fix/drive-personal-folders`.

Pekerjaan A menetapkan sumber lokal media/document/download dan tujuan
mypc/media/documents/downloads. ~/media dibuat sesuai instruksi; legacy mypc/docs
dipertahankan. B merged melalui PR158 pada f4feae37; private PR35 merged ke main
pada cbdd77bf dan memperbarui pin/panduan. Exact CI native/installer/privat PASS;
status detail dan batas proof mengikuti checkpoint teratas CURRENT_STATE. Owner host lama ditahan
melalui drop-in native sementara karena script-nya masih mengunggah home.

## Keputusan operator yang sudah tetap

- Arch/pacman serta owner native tetap menjadi fondasi. Gunakan installer dan
  mapping existing; perluas bagian terkait, bukan membuat installer paralel.
- Android dan PC menjadi sumber pemulihan satu sama lain untuk Vault,
  kredensial dan bahan rekonstruksi. Pemulihan seluruh OS Android tidak termasuk
  bukti rekonstruksi Arch.
- Empat pegangan darurat: alamat email utama, password Google, sepuluh backup
  code Google delapan digit, dan satu passphrase paket recovery yang berbeda
  dari password Google. Nilainya tidak ditulis ke dokumen atau chat.
- Google menjadi pintu akses akun darurat. Google Authenticator adalah pengelola
  2FA; aplikasi itu belum dipilih sebagai penyimpan kunci pembuka backup.
- Google Drive hanya menyimpan `mypc/media`, `mypc/documents`, dan
  `mypc/downloads` sebagai file asli beserta struktur direktori, tanpa arsip
  atau rclone crypt untuk tiga tujuan ini. Nama/path aktual perlu diverifikasi.
- Penghapusan file lokal tidak menghapus salinan Drive. Upload tetap satu arah;
  restore adalah operasi tersendiri. Ini tidak menjanjikan riwayat versi untuk
  file yang isinya diganti pada path yang sama.
- Blueprint mengendalikan lifecycle fitur yang ditambah/dikurangi, dengan
  pembagian code/config, input privat, data mutable dan hasil regenerasi.
- README privat tetap satu-satunya panduan operator. Bantuan tambahan,
  improvisasi atau trial-and-error menggagalkan percobaan panduan terkait.
- Fase gagal dicatat, dependennya BLOCKED, pekerjaan independen diteruskan,
  dan Welcome melaporkan hasil parsial. Teks Welcome tidak membuktikan GREEN.
- Operator kemudian menyetujui workflow dan meminta eksekusi. Jalankan satu
  pekerjaan terfokus sesuai urutan; persetujuan rancangan bukan bukti fitur
  sudah dipasang. Aktivasi upload, ekspor nyata dan uji target mengikuti
  batas/proof pekerjaan masing-masing.

## Pembagian sumber

| Kelompok | Sumber dan pemilik | Cara pemulihan |
| --- | --- | --- |
| Sistem, paket, konfigurasi, fitur/model | Blueprint pada revisi yang dipin; owner native existing | Bangun/install/materialize sesuai manifest dan dependensi |
| Source proyek | Repo proyek yang dipilih secara eksplisit | Clone revisi/branch yang ditentukan |
| Kredensial dan pembuka data lama | Paket recovery terenkripsi pada Android/PC | Buka melalui perangkat yang tersedia, lalu jalankan consumer native |
| Database, uploads, .env dan state aplikasi penting | Mapping privat dan backup konsisten owner aplikasinya | Restore eksplisit; keberadaan repo source tidak membuktikan data ikut |
| File personal | Tiga folder Drive yang telah ditentukan | Upload file asli; restore Drive → target terpilih tanpa menghapus salinan Drive |
| Cache, sesi sementara dan identitas khusus perangkat | Provider/OS target | Regenerasi bila sesuai; data lama yang masih perlu dibuka mempertahankan pembukanya |

Rahasia mentah dan pembuka paket tidak menjadi isi Git yang baru. Materi privat
yang sudah terlanjur ada dalam repo dipertahankan sampai migrasi/recovery baru
terbukti; penghapusan, rotasi dan penanganan history harus menjadi pekerjaan
terfokus, bukan efek samping penulisan rancangan. Backup lama tidak dihapus.

Paket yang harus dipulihkan untuk data lama meliputi Vault dan pembukanya,
identity backup age, data/recovery keyring, input rclone yang relevan dan SSH
sesuai pilihan. Disk baru dan material TPM dapat dibuat/disiapkan ulang secara
native. Kunci crypt legacy dipertahankan bila masih ada data lama yang memerlukannya;
keberadaan remote legacy tidak membenarkan mengunggah tiga folder melalui crypt.

## Fakta dan celah yang sudah diketahui

- Alur repo privat jobs1–15 pernah tersambung; pin sebelum pekerjaan B adalah
  `cd07fb7513371d6f9d20456f4bc2869504af8f95`, private main waktu itu
  `c5857673831a68a0138d822159c282191d144245`. PASS198 installer dan PASS58
  private adalah bukti scoped sebelumnya, bukan bukti transport/pemulihan Android.
- Canonical `desired/host/zenbook/libexec/arch-drive-sync` pada PR158 sudah
  memakai tiga sumber raw dan My Drive root; `rclone_binding` menerima plain
  Drive sambil mempertahankan remote legacy/drift protection. Live script lama
  yang mengunggah home masih terpasang, ditahan sampai migrasi owner terverifikasi.
- CLI transfer personal existing memakai qrcp HTTP. Jangan mengasumsikan ia
  langsung memenuhi kontrak transfer bahan recovery; kaji enkripsi paket,
  autentikasi peer dan ketersediaan provider sejak ISO/bootstrap.
- KVM serta artefak QEMU/UEFI/swtpm dari uji lama ada. Itu belum membuktikan alur
  baru. Catatan VM lama memuat identitas SMBIOS uji; jangan menganggapnya bukti
  bahwa hardware Zenbook sungguhan tersedia di guest.
- Pilihan proyek nyata masih belum diisi. Jangan menebak repo, .env, DB atau
  file privat. Tanyakan input hanya di batas consumer yang benar-benar perlu.
- C mengevaluasi official Termux private app storage + OpenSSH + age untuk
  bootstrap tanpa desktop. Operator mengoreksi HP recovery menjadi POCO F6;
  Redmi12 hanya proof mirror historis. USB ADB-forward → SSH menjadi kandidat
  uji awal sesuai pertanyaan operator. Metadata USB/ADB privat sekarang PASS:
  Android16/SDK36/user0. Setelah guard awal ABSENT, operator memasang Termux
  Play Store googleplay.2026.10.09/code142; screenshot membuktikan pengambilan
  daftar paket gagal, belum package readiness. Operator mengonfirmasi app baru
  belum berisi data penting dan menyetujui ganti ke F-Droid stable1002/0.118.3.
  Operator kini memasangnya sendiri: metadata23Oktober membuktikan F-Droid
  code1002 terpasang/launched. User melaporkan dua perintah paket selesai;
  jangan ulang install. README privat PR37 memuat pemeriksaan command/version
  saja untuk tahap yang selesai; operator kini menjawab READY. Pairing USB
  foreground/dummy melalui runner manual sudah PASS8/8 + cleanup pada POCO F6;
  proof dan batasnya dijelaskan dalam docs37/CURRENT_STATE.
  DNS/VPN belum diubah. Host APK lengkap tetapi tidak dipakai memasang HP.
  Detail proof/artefak/CI dan next boundary ada di CURRENT_STATE. Fixture bukan
  acceptance pada HP nyata.
- Detail C dan6 kasus native dummy lokal/CI PASS (PR160, source bd89e3e, merge
  4ec1cfc) tercatat di [evaluasi transport](37-android-recovery-transport.md). Pairing pertama serta
  arah client-server foreground PC → Termux sudah terbukti. D dummy package
  berikutnya; production pairing, real snapshot dan consumer belum terintegrasi.
- Provider foreground USB Termux/OpenSSH/age diterima melalui proof C; jangan
  menganggap production pairing atau penyimpanan/consumer paket sudah siap.
  Kontrak envelope dummy D1 ada di docs38; format valid bukan snapshot readiness.
- Belum terbukti/dipilih: perlindungan kunci/penyimpanan Android untuk produksi,
  frekuensi/kriteria snapshot sukses, dan lokasi ciphertext darurat di luar
  kedua perangkat. Jangan otomatis menambahkan recovery kit ke tiga folder Drive.
- Skenario kehilangan dua perangkat dibahas setelah HP ↔ PC utama jelas;
  empat pegangan tidak cukup tanpa salinan ciphertext yang masih tersedia dan
  pembuka yang memang dapat dipulihkan. Jangan menyatakan jalur darurat sudah lulus.

## Urutan pekerjaan dan kriteria lulus

Satu baris dikerjakan sampai batasnya tertutup sebelum mulai baris dependen.
Keputusan prinsip di atas sudah diterima; pilihan alat yang belum diputuskan
tetap diselesaikan lewat diskusi/evaluasi yang diperlukan.

| Pekerjaan | Dependensi dan input | Kriteria lulus / batas |
| --- | --- | --- |
| A. Tegaskan mapping Drive dan sumber state | Baca owner/path lokal dan tujuan Drive tanpa mencetak token atau isi file; kebijakan tiga folder/no-delete sudah tetap | Mapping tepat tercatat; tidak menganggap seluruh home sebagai backup. Bedakan source proyek dan state penting |
| B. Perbaiki owner Drive secara terisolasi | A; script/unit/recovery consumers existing | Hanya tiga sumber → tiga tujuan raw; data luar/symlink keluar tidak ikut; delete lokal tidak menghapus remote; kegagalan satu folder tidak menutupi hasil lain; fixture bermakna, CI dan recovery milik owner lulus sebelum aktivasi riil |
| C. Pilih penyimpanan/transfer Android | Kebutuhan bootstrap dari ISO dan format paket yang jelas; model/versi Android bila diperlukan | Metode existing diuji untuk pasangan HP/PC yang benar, persetujuan peer, akses kunci dan kehilangan koneksi. Jangan membuat framework/aplikasi baru tanpa kebutuhan terbukti |
| D. Sambungkan paket recovery ke Android/PC | C; snapshot konsisten owner Vault/keyring dan mapping input | Snapshot lengkap memiliki versi/hash/revisi; gagal/terputus tidak mengganti versi sukses terakhir; pembuka tetap dapat dipulihkan. Awali dummy, lalu input nyata melalui langkah lokal eksplisit |
| E. Integrasikan consumer installer dan lifecycle fitur | B, D; profil fitur dan paket valid | Satu jalur installer; dependency/report jujur; kit tidak lengkap tidak dianggap siap; input lama dipertahankan sampai jalur baru terbukti. Integrasikan bertahap per owner |
| F. Perbarui panduan tunggal dan siapkan uji VM | E; README, source pin, private input yang dinyatakan, matriks hardware | README cukup untuk fresh target dan retry; tidak ada langkah rahasia yang hanya ada dalam chat atau driver uji |
| G. Uji VM dari kosong dengan Android nyata | F; disk/firmware/TPM guest terisolasi, source pin dan target test teridentifikasi | Ikuti panduan sampai boot, restore, desktop, reboot dan Welcome. Bandingkan artefak/fitur yang berlaku, bukan hanya exit0. Bantuan improvisasi menandai percobaan gagal; perbaiki sebab, buktikan ulang bagian terdampak |
| H. Uji arah PC → Android pengganti dan operator | G untuk klaim dua arah; persetujuan target HP yang sesuai | Vault/kredensial/bahan recovery tersedia pada Android target. Jangan reset HP utama untuk tes. Tes panduan operator dari target bersih membuktikan kemandirian panduan |

Pekerjaan pertama pada sesi implementasi adalah A → B pada batas Drive. Jangan
mengaktifkan timer atau upload live hanya karena kandidat script telah ditulis.
Perubahan owner, tests, panduan dan source pin mengikuti Issue/commit/PR serta
CI yang berlaku; stack fitur unrelated tidak dipromosikan ke main.

## Kontrak lifecycle fitur

Perluas mapping/profil serta reconciler existing. Untuk setiap fitur, tetapkan
paket/file/unit, prasyarat hardware/provider, input privat, state yang wajib
diselamatkan, cara apply/verify, serta disable/recovery. Penambahan kebutuhan
state harus terlihat pada pemeriksaan kelengkapan paket. Penghapusan fitur
melepaskan resource yang dimilikinya melalui owner native, mempertahankan state
personal, dan tidak memperluas/menghapus isi Drive. Perubahan live tidak otomatis
dipromosikan menjadi konfigurasi canonical.

## Bukti VM dan batas klaim

- VM menjalankan Arch dan installer nyata, bukan hanya unit test. Host tetap
  workstation sumber; target mutasi selalu guest/disk virtual yang teridentifikasi.
- Driver uji boleh mengetik langkah README dan mengamati hasil. Bundle source,
  credential injection atau konfigurasi tambahan di luar panduan merupakan
  instrumentasi yang harus dinyatakan dan tidak membuktikan akses awal panduan.
- Catat source SHA, input schema/snapshot ID tanpa nilai rahasia, langkah,
  waktu, reboot, hasil, intervensi dan keterbatasan. Data rahasia/log mentah
  tidak masuk commit publik.
- Kesetaraan file personal memeriksa isi dan struktur nama yang berlaku.
  Vault dipastikan berisi item lama; backup server sehat saja belum membuktikan
  akun/item terpulihkan. Proyek memeriksa state yang dinyatakan, bukan clone saja.
- Hardware kamera IR, audio fisik, firmware, radio dan tombol khusus memerlukan
  bukti perangkat asli. VM mengklasifikasikan unavailable/not-applicable dengan
  alasan; tidak memberi PASS palsu untuk owner hardware yang tidak tersedia.
- Hasil VM baru adalah bukti software/pemulihan yang berlaku. Klaim penuh
  workstation lintas hardware menunggu kontrak perangkat yang relevan.
- Jangan ulangi tes accepted tanpa source/dependensi berubah, kegagalan baru,
  atau kebutuhan integrasi yang dapat dijelaskan. Catat alasan pengulangan.

## Kelanjutan ketika konteks atau sesi terputus

Jangan mengandalkan perkiraan token tersisa. Sebelum pekerjaan panjang dan
setelah setiap hasil yang mengubah keputusan, simpan checkpoint walau konteks
masih cukup. Sesi dapat terputus tanpa kesempatan menulis catatan terakhir.

Sebelum berhenti/beralih sesi:

1. Perbarui checkpoint teratas CURRENT_STATE: fase, branch/source SHA, keputusan,
   selesai/belum, bukti accepted beserta scope, kegagalan dan satu langkah berikutnya.
2. Catat file yang berubah, commit/PR/CI head yang tepat, serta apakah masih
   ada mutation/approval/input yang belum terpenuhi. Jangan menyisipkan secret.
3. Untuk VM/proses panjang, simpan metadata di direktori proof privat: path
   disk/firmware/TPM, identitas guest, PID/start identity, tahap journal installer,
   lokasi log yang disanitasi dan command melanjutkan/menghentikan milik job itu.
   Jangan menyimpan password/token dalam metadata. Jangan menulis marker PASS
   sebelum pemeriksaan selesai.
4. Simpan perubahan ke disk dan commit terfokus bila sudah konsisten. Pekerjaan
   yang belum selesai ditandai belum selesai; jangan merge karena sesi hampir habis.

Saat pulih:

1. Baca AGENTS → PROJECT_DOCTRINE → checkpoint teratas CURRENT_STATE → dokumen ini.
2. Periksa branch/HEAD/diff yang aktual, lalu cocokkan dengan checkpoint;
   pertahankan perubahan yang belum committed, jangan reset otomatis.
3. Jika ada VM/proses, verifikasi identitas proses dan lock/journal dari metadata
   sebelum melanjutkan. Jangan menyalakan guest kedua pada disk yang sama atau
   menjalankan installer target di host karena kehilangan konteks.
4. Gunakan resume milik installer/owner pada revisi yang sesuai. Jangan format
   ulang disk uji yang punya journal hanya karena sesi agen berganti.
5. Lanjutkan satu langkah yang tercatat, memakai ulang bukti accepted yang
   cakupannya masih cocok. Jika checkpoint tidak lengkap, baca status aktual
   secukupnya; UNKNOWN tidak boleh diubah menjadi PASS atau izin mutasi.

Catatan historis akhir sesi rancangan: hanya dokumentasi berubah. Tidak ada VM,
transfer Android, ekspor key, upload Drive, perubahan timer atau rotasi secret
yang dimulai saat diskusi tersebut. Operator kemudian memulai eksekusi A/B;
gunakan checkpoint teratas CURRENT_STATE untuk perubahan dan langkah aktif.
