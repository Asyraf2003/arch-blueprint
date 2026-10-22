# Rancangan rekonstruksi Arch Frankenstein — untuk review

Update22Oktober2026: rancangan ini merekam alur repo-input jobs1–15. Kebijakan
rahasia dua-repo saja dan Drive/home di bawah bersifat historis setelah keputusan
Android ↔ PC, empat pegangan darurat, dan Drive raw tiga folder/no-delete.
Lihat checkpoint teratas CURRENT_STATE serta docs/36-android-pc-recovery-workflow.md
untuk rancangan diskusi terbaru; implementasi Android belum dimulai.

Tanggal analisis: 21 Oktober 2026. **DISETUJUI operator untuk eksekusi satu pekerjaan terfokus pada satu waktu.**
Worktree: `/home/asyraf/projects/arch-blueprint-features`.
Sumber analisis: `fix/zenbook-caption-latency`, HEAD awal `e2056bb`.
Status operasional dan keputusan terbaru tetap di [CURRENT_STATE](../CURRENT_STATE.md).
Dokumen ini menyimpan analisis dan pekerjaan yang diusulkan, bukan installer yang sudah siap.

Persetujuan terbaru: nama repo diserahkan kepada agen; dipilih
`Asyraf2003/arch-credentials`. Operator menegaskan keputusan terbaru mengungguli
dokumen lama kecuali bukti lama mengungkap konsekuensi kritikal yang perlu
dipertimbangkan. Gunakan input privat otomatis bila memungkinkan, dan tuntun
input manual yang memang diperlukan dari README privat yang sama. Pekerjaan
repo memakai Issue, commit dan PR, lalu main untuk hasil terfokus yang terverifikasi.
Status hasil aktual dan pekerjaan berikutnya berada di CURRENT_STATE.

## 1. Tujuan dan kriteria sukses yang Anda tetapkan

Membangun workstation personal yang bisa dipindahkan melalui sumber eksplisit,
dengan kesetaraan perilaku yang sudah diterima: aplikasi, desktop, shortcut,
script, tuning, fitur/model AI, layanan, vault, data serta proyek yang dipilih.
Identitas native yang memang unik dibuat ulang pada target.

Tiga fondasinya:

- **Arch-native:** Arch/pacman tetap fondasi; `pacman -Syu` tetap jalur update.
  systemd, boot tooling, aplikasi dan provider tetap memiliki lifecycle masing-masing.
- **Nix-inspired:** Git menyatakan intent; pemulihan dari input eksplisit;
  pemisahan portable/host; previous-GREEN dan pergantian adapter pada boundary
  yang memerlukannya. Materialisasi satu arah, tanpa reverse sync otomatis.
  Symlink dipilih hanya jika cocok dengan ownership, bukan untuk semua file.
- **Gentoo-inspired:** tuning terarah melalui config/flag/wrapper/patch/PKGBUILD.
  Tidak mengompilasi seluruh sistem atau membuka eksperimen sebelum rebuild dasar.
  Brave saat ini punya launcher libsecret dan bukti H264 hardware decode;
  bukti itu tidak membenarkan penambahan flag tuning baru secara spekulatif.

**Kriteria sukses akhir terbaru:** Anda cukup membuka panduan tunggal dalam
repo kredensial privat, mengikuti langkahnya dari akses/login GitHub dan clone
sampai workstation siap. Tidak perlu membuka panduan lain, bertanya kepada AI,
menebak perintah atau melakukan trial-and-error. Jika itu masih diperlukan,
**alur/panduan gagal**, sekalipun mesin akhirnya berhasil diperbaiki manual.
Perbaiki penyebab dan panduan, lalu buktikan kembali alur yang diperbaiki;
keberhasilan setelah debugging tidak mengubah percobaan gagal menjadi PASS.

Panduan tersebut boleh memanggil script blueprint dan bootstrap repo Vaultwarden
secara otomatis. Detail teknis di blueprint tetap berguna bagi pengembang, tetapi
bukan pekerjaan membaca tambahan bagi Anda. Reboot, input yang sudah dinyatakan,
dan interaksi provider yang memang diwajibkan harus dituntun di panduan yang sama.
Tidak ada klaim durasi “sekejap” sebelum waktu download, build, restore dan boot diukur.

Pada hardware setara, seluruh kontrak yang berlaku harus terbukti pada target
baru. Sebutan UM3406G belum cukup untuk mengasumsikan topology UM3406GA cocok.
Pada hardware berbeda, fungsi portable tetap berjalan; adapter nonkritikal yang
tidak cocok diberi alasan dan dilewati. Fondasi/dependensi wajib yang gagal
menggagalkan kesiapan. Hasil parsial tidak disebut setara penuh Zenbook.

## 2. Keputusan dua repo privat — dikoreksi selama sesi ini

Pernyataan awal bahwa repo kredensial sudah ada **dikoreksi oleh operator**:
belum terkonfirmasi ada; operator meminta membuat repo privat baru.
Keputusan berikut sudah diberikan, tidak perlu ditanyakan ulang:

| Sumber | Peran yang dipilih |
| --- | --- |
| `Asyraf2003/vault` | Repo existing: infrastruktur Vaultwarden, bootstrap dan backup datanya; Vaultwarden menyimpan kredensial sehari-hari. |
| `Asyraf2003/arch-credentials` | Repo baru sudah dibuat PRIVATE pada pekerjaan1. Panduan operator tunggal, input bootstrap/akses vault/token/file pemulihan PC dan pemetaan kebutuhan proyek. Nama dipilih agen sesuai delegasi operator. |
| `Asyraf2003/arch-blueprint` | Intent, paket, tuning, implementasi dan proof teknis; diambil otomatis oleh alur repo privat. Nilai kredensial tidak ditulis ke blueprint. |

Operator secara sadar memilih seluruh bahan pemulihan berada dalam **dua repo
privat tersebut**, dengan akses akun miliknya. **Tidak diwajibkan penyimpanan
ketiga, USB recovery, kunci di luar kedua repo atau enkripsi tambahan.** Input
yang membuka backup Vaultwarden juga harus tersedia dalam repo kredensial.
Format backup `age` existing tidak otomatis diganti; adapter harus dapat memakai
bahan pembukanya dari checkout privat, bukan memaksa mencari USB.
Nilai input dimasukkan operator secara lokal ke repo privat; analisis/log/commit
blueprint cukup memuat jenis, sumber, target, owner dan status.

Operator memastikan tiga Secure Notes SSH/rclone berada pada **Vaultwarden
lokal yang akan dipulihkan**, bukan Bitwarden cloud independen. Maka urutan
pemulihannya tidak boleh lagi mengasumsikan Notes bisa dibuka lebih dahulu.
Repo baru menyediakan bahan untuk memulihkan/mengakses vault; sesudah vault
tersedia, input operasional diambil dari sana. Jika suatu file dipilih menjadi
input langsung repo kredensial, tetapkan satu sumber deploy yang jelas, bukan
memilih sembarang salinan Notes dan file yang mungkin berbeda.

Panduan login GitHub, clone repo privat, pemilihan revisi dan menjalankan bootstrap
semuanya ditulis dalam README repo kredensial. Operator membacanya lewat GitHub
sebagai pemilik akun; login awal CLI dituntun dari halaman yang sama. Tidak ada
syarat membaca petunjuk eksternal. Login aktual/faktor provider tetap interaksi
yang dituntun jika diperlukan, bukan dianggap sudah terjadi hanya karena ada file token.

### Bukti akses dan lokasi yang benar-benar tersedia

- FACT: `/home/asyraf/projects/vault`, origin `Asyraf2003/vault`.
  README, recovery doc, compose, bootstrap/backup/push scripts dan timer dibaca;
  file yang diperiksa sama dengan HEAD lokal `1fe51fe7f96246565672ce8e521383a25275b321`.
  Ada backup `backups/vaultwarden-*.tar.gz.age`; terbaru dalam tree lokal
  bertanggal 19 Oktober. Arsip tidak dibuka/dekripsi; ini tidak membuktikan
  freshness remote maupun isi/restore data.
- FACT saat analisis: transport `gh` gagal koneksi. Pada pekerjaan1 sesudah
  persetujuan, direct curl dengan credential existing berhasil: akun Asyraf2003,
  kedua repo PRIVATE dan akses owner terverifikasi. Repo baru Issue1/PR2 sudah
  masuk main dengan CI PASS. Bukti dan SHA di CURRENT_STATE.
- FACT: `Asyraf2003/pc` adalah catatan hardware/OEM, bukan repo kredensial.
  Checkout lokal `dotfiles-private` belum mempunyai commit; tidak dipromosikan
  menjadi sumber kredensial. Daftar pemetaan proyek/private recovery installer
  di `~/.config/arch-blueprint/` belum ada pada lingkungan yang diperiksa.
- GAP tersisa: input riil belum diisi; mapping item vault/keyring/proyek serta
  consumer installer belum terhubung. Pekerjaan1 memakai template/dummy dan
  tidak membuka vault atau menjalankan backup. Repo baru sudah dibuat.

## 3. Peta repo dan ownership

| Boundary | Sumber/entrypoint | Owner dan batas aktual |
| --- | --- | --- |
| Aturan/intent | `PROJECT_DOCTRINE.md`, `AGENTS.md`, `CURRENT_STATE.md` | Tujuan, kebijakan dan checkpoint; bukti historis tidak mengganti keputusan terbaru. |
| Bukti | `core/evidence`, `core/etc-snapshots`, `core/packages`, `core/storage`, `core/services`, `core/home` | Snapshot/reference; bukan payload restore. Jangan menyalin UUID, fstab, PAM, generated state dari sini secara massal. |
| Portable | `desired/portable/{bash,alacritty,nvim,openbox,dev-db}` | Payload regular file dan tool DB localhost. Belum merupakan desktop portable lengkap: rc.xml/autostart/bashrc/paket masih host-scoped. |
| Host Zenbook | `desired/host/zenbook` | Manifest, shell, Openbox, CLI, device policy, tuning, model, unit dan reconciler per boundary. Tidak otomatis portable karena memakai `$HOME`. |
| Paket | `packages/native.txt`, `foreign.txt`; tiga `*/package/PKGBUILD` | Tree saat analisis: **146 native**, **6 AUR termasuk yay**, **3 recipe lokal**. Angka 125/145 di dokumen lama bukan daftar install. pacman tetap owner; build nonroot via makepkg. |
| Materialisasi live existing | `pilot/*.sh` | Candidate/live/receipt, mode, drift guard, backup dan rollback. Pilot batch CLI mensyaratkan target sudah ada; bukan fresh-file installer. `ds` dan `secure-launch` ditangani pilot sendiri ke `~/.local/bin`, CLI lain ke `~/bin`. |
| Komposisi host | `desired/host/zenbook/reconcile.sh` | Hanya input, SSH, gesture, fokus, audio, Smart Wi-Fi, TaskFirst. `set -e` menghentikan komposisi saat satu gagal. Bukan seluruh workstation/installer dan belum dispatcher portability. |
| Boundary lain | `camera`, `ocr`, `captions`, `wallpaper`, `keyring`, `pc`, `wifi-smart`, `taskfirst`, `input`, `ssh-agent`, `gesture`, `audio`, `fokus` | Sebagian mempunyai apply/verify/rollback, sebagian runtime CLI. Wajib menghubungkan file, paket, asset dan aktivasi; memanggil agregator saja tidak mencakup semuanya. |
| Script repo | `scripts/setup-local-dev-db.sh`, `apply-zenbook-osd.sh`, `bootstrap-main-maintenance.sh`, `retire-chatgpt-desktop.sh` | Entry khusus. OSD/maintenance mengasumsikan live payload existing; retirement bukan langkah instalasi umum. Tidak dijalankan untuk analisis. |
| Sesi | `.bash_profile` → `startx` → `.xinitrc` → `openbox-session-start` → Openbox/autostart | `pc _session` memiliki mode harian/kerja, wallpaper/malam/sync dan idle; bat watcher sesudahnya. Exit wrapper menghentikan sync. Tidak replay autostart pada workstation sekarang. |
| Dev/providers | docs14/15/17/26, Neovim lock, portable DB reconciler | Paket sistem native; NVM/Node dan coding CLI punya provider sendiri. Lazy/Mason dibuat ulang; database dev lewat migrations/seeds. Vaultwarden SQLite **bukan** database dev yang boleh dibuang. |
| Proof | `tests/`, `.github/workflows/*.yml` | Kontrak terarah/fixture/native terbatas; tidak membuktikan instalasi disk, login provider, firmware atau kesetaraan target baru. |
| Maintenance | `~/bin/update-pc`, canonical main worktree, docs13 | Update native + review promosi script. Tidak menggabungkan PR fitur otomatis. Repo main yang belum memuat feature stack tidak boleh menimpa baseline baru. |

Git menyimpan intent/tuning operator; regular-file materialization tetap default
boundary yang sudah dipilih. Paket tidak diganti lifecycle-nya. Untuk `/etc`
package-owned gunakan drop-in atau edit semantik beranchor unik seperti kontrak
PAM; jangan wholesale replace. Generated identities, receipts, lock, PID/session
journal, TPM enrollment, UKI, OAuth/session cache dan hasil tangkapan bukan
payload canonical. Data dan file pemulihan mempunyai sumber tersendiri.

### Installer yang sudah ada, tetapi bukan di branch aktif

| Revisi lokal | Temuan yang mengubah rancangan |
| --- | --- |
| `feat/one-command-clean-installer` @ `a8af926` | Ada `install`, `scripts/installer/*`, payload map, private-project map, laporan, first-session/resume, dan tes keselamatan. README menyebut kandidat PR92; proof instalasi fisik masih pending. ISO menolak selain UM3406GA; postboot mengunci `asyraf`, `/home/asyraf`, UID1000. Jalur paket mengirim seluruh foreign selain yay ke yay: salah untuk tiga recipe lokal pada fitur terbaru. Replay baru memanggil input/gesture; belum menyambungkan model/owner fitur terbaru. Referensi emoji/wallpaper eksternal sudah tertinggal dari branch fitur, sedangkan `github-audit` masih direferensikan bashrc tanpa payload di branch fitur. Provider Codex kandidat memakai npm; docs15 memilih standalone: jangan diam-diam mengganti owner. |
| `feat/zenbook-reconstruction-installer` @ `b317316` | Ada `install.sh`, `installer/*`, kontrak ISO/target/resume/verify. Dokumen arsitektur membahas kegagalan komponen independen, snapshot root dan boot security. Berbeda dengan kandidat di atas; bukan bukti kedua installer sudah saling terintegrasi. |
| Branch aktif dan `main` lokal | Branch aktif tidak mempunyai kedua entry installer. `main` lokal @ `f69179c` terpisah dari stack fitur. Perbandingan ancestry lokal menunjukkan divergensi; tidak ada fetch/merge. “Clone main lalu satu command” belum menjadi jalur yang terbukti. |

Rekomendasi: manfaatkan implementasi existing setelah perbandingan kontrak yang
terfokus. Pilih satu jalur installer, lalu sambungkan satu boundary tiap pekerjaan.
Jangan membuat installer ketiga atau bulk merge kedua kandidat. Status PR/CI
remote terkini belum dibaca; nama PR di atas adalah bukti lokal/history.

## 4. Gap kausal dari Ventoy sampai desktop

| Kelas | Gap/konflik dan akibat |
| --- | --- |
| FACT yang bisa dipakai | Fresh baseline 6 Oktober sudah membuktikan boot, jaringan, user, shell/Openbox, banyak paket/dev/auth/SSH/rclone. Bukti runtime fitur dan CI terbaru juga tersedia. Ini kemajuan nyata; expanded feature stack, panduan tunggal dan final security/rebuild baru belum terbukti. |
| Belum ada | Repo kredensial baru, README tunggal yang lengkap, serta bootstrap yang benar-benar memakai kedua repo sesuai keputusan terbaru. |
| Ada, belum tersambung | Payload/model/recipe/reconciler fitur lebih maju daripada installer. Keyring, OCR, camera, captions, wallpaper/PC assets, OSD dan layanan privat belum otomatis tercakup satu alur di branch aktif. |
| Ada, belum cocok fresh target | Pilot mensyaratkan live file existing; installer perlu create-if-absent tanpa melemahkan drift guard target existing. Asset rekonsiler kadang juga menulis CLI/helpme/autostart; urutan harus menghindari overwrite lintas boundary dan receipt basi. |
| CONFLICT kebijakan pemulihan | README/docs19/docs21 lama menyebut Bitwarden sebagai root independen; operator kini memastikan Notes berada di Vaultwarden lokal dan memilih bootstrap repo privat baru. Keputusan operator menutup arah; dokumen/consumer belum diperbarui. |
| CONFLICT kebijakan sesi | docs16/runbook lama menyebut timer sync disabled/session policy lama; PC terbaru menyalakan sync di harian dan mematikannya di mode kerja. Bat idle lama 3/10 berbeda dari daily 3/30 terbaru. Gunakan checkpoint/PC owner terbaru, jangan aktifkan timer dari dua pemilik. |
| GAP identitas | `operator.conf` dan sudoers mengunci asyraf/1000; bashrc PATH, rc.xml launcher, root `arch-drive-sync` dan deskripsi unit mengandung `/home/asyraf`. Kandidat installer juga mengunci user/UID/home. Input username baru belum benar-benar bekerja. Tidak perlu mengganti fingerprint SSH milik operator hanya karena nama user berubah. |
| GAP hardware | Input memakai DMI UM3406GA, I2C2/alamat0x15/topology touchpad; gesture/SSH/keyring juga mempunyai gate DMI. Audio mengunci sink/codec speaker Zenbook; camera/PC rules mengunci vendor/product/PCI path RGB/IR; Howdy `/dev/video2`; vram mengunci model. Adaptasi harus berbasis bukti target, bukan penggantian string model. |
| GAP fondasi | Runbook menjelaskan OS minimal, tetapi branch aktif tidak menjalankannya. zram/acpid dan kebutuhan implementasi boot harus berasal dari paket yang eksplisit; kandidat installer menambahkan paket di luar manifest. Snapshot fstab lama bukan layout target; partition/LUKS/UKI/TPM/Secure Boot harus dibentuk/dibuktikan di target. Status boot historis tidak dianggap proof security terkini. |
| GAP data/proyek | Daftar repo yang dipilih, lokasi clone, sumber .env dan data nonregenerable belum menjadi input nyata. Clone tidak memulihkan vault database, .env, upload, token, atau data personal. `rclone copy` saat ini adalah upload backup, bukan restore. |
| GAP penerimaan | Super+Copilot fisik masih gagal menurut operator; helpme menunggu format; VPN V masih placeholder/provider belum dipilih. Caption, speaker AI, framing/eye, kualitas blur/headset/BT dan beberapa lifecycle masih terbuka. Tidak diubah menjadi PASS karena file atau CI ada. |

Kontrak yang sudah diterima (OCR pada cakupan contoh, HP USB Redmi12, kontrol
media/input, laptop mic, OEM speaker, gesture, Smart Wi-Fi, TaskFirst dan mode
kerja pada cakupan masing-masing) tetap dipertahankan. Kandidat tidak dibuang
diam-diam dan tidak dihitung sebagai kualitas GREEN. Default PC existing tetap:
harian menginisialisasi blur ON, framing/eye/mic AI/speaker AI/caption OFF,
OEM ON; mode kerja mempertahankan OEM serta owner native yang dipilih.
Boot50/50 dan uji target/hardware lain tetap membutuhkan bukti yang belum ada.

## 5. Alur operator yang dituju

```text
README repo kredensial privat (satu-satunya panduan yang Anda ikuti)
  → persiapan Ventoy + ISO Arch dan pilihan target yang dijelaskan di sana
  → boot UEFI/live ISO → jaringan/jam/DNS → login GitHub → clone repo kredensial
  → bootstrap mengambil revisi blueprint yang sudah direview + repo vault
  → preflight input, paket, hardware dan disk → tampilkan rencana target
  → disk/ESP/LUKS/base OS → identitas/password → UKI/native boot/security
  → boot target + login biasa → lanjut fase yang dituntun otomatis
  → pacman/native + AUR nonroot + recipe lokal terpisah
  ├─ file shell/desktop/script/shortcut + layanan native
  ├─ provider dev + Lazy/Mason + DB dev localhost
  ├─ asset/model + tuning + adapter hardware yang cocok
  └─ input repo kredensial → restore Vaultwarden → akses vault
       → SSH/rclone/keyring dan kebutuhan proyek sesuai pemetaan owner
       → clone proyek → .env/data yang dipilih → migrations/seeds
  → aktivasi sesi PC/default yang sudah dipilih setelah dependensinya siap
  → bukti boot/perilaku/data/proyek + perilaku update pada target baru
  → Welcome to Arch Frankenstein + ringkasan berhasil/gagal/dilewati/terblokir
  → GREEN hanya jika semua kontrak wajib PASS dan hanya panduan privat dipakai
```

Jalur Arch minimal yang sudah ada masuk setelah validasi fondasi dan identitas;
**tidak** masuk lagi ke format disk. Live ISO dan installed-target harus dibedakan
oleh entrypoint. Resume tidak boleh dispatch partition/format. Pada hardware
lain, dependensi portable diteruskan meski adapter nonkritikal tidak cocok.
Gagal jaringan/paket wajib/boot/auth tidak disamarkan menjadi “skip fitur”.

Koreksi operator terbaru: kegagalan komponen dicatat dan pekerjaan independen
tetap diteruskan. Dependensi yang kehilangan prasyarat ditandai BLOCKED beserta
alasannya. Simpan status fase menggunakan journal/report existing, bukan engine
baru. Bedakan PASS, FAIL, input/acceptance belum tersedia, dan SKIP karena tidak
didukung. Report menyebut langkah berikut yang **sudah ditulis pada panduan
privat**. Penutup Welcome tetap tampil dengan ringkasan singkat hasil, termasuk
hasil parsial; status kesiapan/GREEN hanya jika gate wajib terpenuhi. Fondasi
gagal memblokir pekerjaan yang bergantung padanya, bukan pelaporan independen.

## 6. Input dan pemulihan — informasi yang harus tersedia

| Jenis input | Sumber/owner yang dituju | Tahap/cara pakai | Wajib? |
| --- | --- | --- | --- |
| Panduan login/clone/run, revisi blueprint | README repo kredensial privat | Dibaca di GitHub, dituntun step by step; sisanya dipanggil script | Ya; panduan tunggal |
| Login GitHub/faktor yang diminta | Operator/account GitHub; petunjuk di README privat, bahan yang disimpan berada pada dua repo sesuai keputusan | Akses awal, clone private, kemudian hak push backup/recovery | Ya; file token tidak membuktikan provider menerimanya |
| Jaringan/SSID/password, keyboard/timezone/hostname | Input privat dan pilihan target | ISO sebelum clone; target lewat native NetworkManager; profil dibuat ulang | Jaringan ya; Wi-Fi secret hanya jika diperlukan |
| Disk tujuan/layout, username/home/UID/GID | Pilihan target; canonical defaults menjadi input, bukan hardcode diam-diam | Preflight sebelum mutation; ownership file mengikuti akun nyata | Ya; disk tanpa default berbahaya |
| Password root/user dan passphrase LUKS | Input operator/repo kredensial privat menurut kebijakan yang dipilih | Set native pada target; tidak dari Git blueprint/log | Ya sesuai fondasi; identitas target dibentuk ulang |
| Sumber backup Vaultwarden + pembukanya | Backup repo `vault`; key/passphrase atau identity yang diperlukan di repo kredensial | Restore database/files via native age/SQLite sebelum server/client login | Ya untuk mempertahankan isi vault; clone saja tidak restore |
| Status server vault lama | Pilihan migrasi operator dituntun di README privat | Saat cutover target pengganti; bootstrap existing menolak data/container existing | Wajib saat mengganti server; jangan menjalankan restore pada server aktif sekarang |
| Tailscale/access HTTPS | Token/input repo kredensial, provider native Tailscale | Menyiapkan akses vault, menghasilkan URL target; login dituntun bila diperlukan | Ya untuk desain tailnet-only existing |
| Login Vaultwarden/master password/faktor yang diminta | Input bootstrap di repo kredensial; kredensial harian dalam vault | Sesudah service/data pulih; client URL mengikuti target | Ya; health service berbeda dari berhasil membuka isi lama |
| SSH private key + passphrase | Sumber deploy ditetapkan pada mapping privat; Notes existing dalam Vaultwarden | Restore mode0600 ke home target; verifikasi fingerprint; TPM credential dibuat ulang | Ya untuk workflow SSH yang diterima |
| Root rclone dan user rclone | Dua artifact berbeda di vault/mapping privat | Restore terpisah root0600/user0600; verifikasi remote; OAuth native bila diperlukan | Ya untuk sync/rclone; tidak boleh saling disubstitusi |
| Native keyrings + `recovery.age` | Disediakan dalam dua repo privat sesuai kebijakan baru; lokasi/kelengkapan belum terbukti | Restore native encrypted data; SSH key membuka recovery; reseal TPM baru | Ya untuk mempertahankan kredensial/no-dialog existing; bukan `setup` di atas vault lama |
| Face/TPM/UUID/UKI/Secure Boot | Native target, bukan file lama | Face enroll, identitas disk/boot/security regenerate dengan fallback password | Sesuai kontrak target; tidak kloning biometric/TPM/UUID lama |
| Model/source/license AI | Canonical asset/metadata blueprint + sumber pinned yang dirujuk | Camera/OCR dibawa repo; caption download pinned ~59,7MB; recipe lokal dibangun native | Untuk fitur dipilih; checksum/import/provider harus lulus |
| Akun aplikasi/coding tools | Kredensial vault atau bootstrap input, lalu auth provider | Install provider sesuai ownership; login normal yang dituntun | Sesuai aplikasi; jangan menjanjikan token/session selalu reusable |
| Proyek yang dipilih + target clone | Daftar di repo kredensial privat | Clone authoritative source ke lokasi yang dipilih; dependency install native proyek | Ya untuk cakupan workstation yang dipilih; daftar belum ditetapkan |
| `.env`, file privat/data proyek | Item/file vault atau repo kredensial dengan mapping eksplisit | Sesudah source ada; file tujuan ignored/private; migrations/seeds untuk dev DB | Per proyek; DB Vaultwarden tidak termasuk regenerasi dev |
| Data personal/backup Drive yang hendak dikembalikan | Dataset yang dipilih dan owner backup | Restore terarah terpisah dari `ds` upload; tanpa overwrite snapshot seluruh home | Hanya dataset yang dipilih; bulk upload bukan gate readiness |

Tidak ada permintaan memasukkan nilai password/token ke percakapan. Tahap
pembuatan repo menyiapkan lokasi input lokal dan peta pemakaiannya. Input di
vault yang tidak dibutuhkan bootstrap tidak perlu disalin massal ke repo baru.
Tidak ada auto live→repo reverse sync; pembaruan input privat dilakukan eksplisit
supaya pemulihan tidak mengambil salinan yang sudah basi tanpa diketahui.

## 7. Urutan pekerjaan setelah workflow disetujui

Koreksi operator22Oktober: selesaikan wiring instalasi secara berurutan sampai15, lalu operator menguji sekaligus. Bukti fixture/CI tetap terarah; native acceptance yang ditunda tidak disebut GREEN.

Ini urutan dependensi, bukan izin mengerjakan semua tahap sekaligus. Satu baris
ditutup sebelum memilih pekerjaan berikutnya; daftar sub-boundary juga dikerjakan
satu per satu. Perubahan layanan/format/boot hanya pada target yang memang
dipilih untuk pekerjaan tersebut, bukan workstation acuan sekarang.
Implementasi dapat dibuktikan dahulu dengan fixture/disposable root sesuai
boundary; bukti semacam itu tidak menutup penerimaan target pada pekerjaan15.
Alur runtime yang diikuti operator tetap urutan pada bagian5.

| Pekerjaan / hasil konkret | Pemilik perubahan | Prasyarat | Batas lingkup | Kriteria lulus / bukti yang dipakai ulang | Pemulihan |
| --- | --- | --- | --- | --- | --- |
| **1. Buat repo kredensial privat dan kontrak panduan tunggal** | Repo baru: README, struktur input bootstrap dan mapping; docs19/README/docs21 blueprint serta checkpoint menyelaraskan sumber | Review workflow; API GitHub tersedia, akun owner bisa create/read/write | Lokasi input, langkah akses awal, seluruh kebutuhan pemulihan dan satu entry bootstrap; belum menjalankan restore atau mengganti vault lama | PRIVATE/access terverifikasi tanpa mencetak token; semua input punya sumber/target/owner; README menuntun dari login GitHub; tak ada syarat sumber ketiga. Bukti vault/Notes existing dipakai ulang, tidak perlu audit nilai | Revisi Git untuk panduan/mapping; jangan hapus file atau reset credential existing. Jika API tetap gagal, hasil berstatus belum dibuat, bukan PASS |
| **2. Pilih dan selaraskan satu sumber installer** | Salah satu `install` + `scripts/installer/` atau `install.sh` + `installer/`; docs21; source/proof map | 1; static comparison existing sudah cukup untuk menentukan delta terarah | Satu kandidat dan kontrak revisi; tidak bulk merge/installer ketiga/auto-merge PR | Satu entry resmi dari repo privat menunjuk commit lengkap; source installer/desired/provider selaras; accepted vs candidate serta overlay tercatat. Reuse proof CI terdahulu hanya untuk source yang tidak berubah | Git previous-GREEN dan checkout kandidat terisolasi; main/live tetap tidak disentuh |
| **3. Buat input akun benar-benar mengalir ke consumer** | Account/sudoers, installer target context, bashrc, launcher rc.xml, Drive root script/unit | 2, kebijakan akun/sudo existing | Satu boundary identitas; render nilai target hanya di tempat yang benar; bukan search-replace seluruh repo | Fixture akun default dan nama/home/UID alternatif; tidak tersisa path identitas lama pada output aktif; `visudo`/owner/mode benar. Tidak membuat user baru di host sekarang | Restore file sebelumnya dengan drift guard; identitas live existing tidak diganti |
| **4. Tutup jalur ISO → boot target → resume** | Entry installer terpilih dan README privat, boot docs60/62/42 | 1–3; rencana disk/target eksplisit; kontrak boot existing | Satu jalur fondasi: disk/UKI/security native, checkpoint dan handoff; pekerjaan boot dipisah dari pengubahan fitur | Safe fixture memeriksa no-format-on-resume, identity/path, error/partial propagation; lalu target disposable membuktikan boot/passphrase/direct UKI/Secure Boot/TPM sesuai kontrak. Mock bukan proof fisik | ISO/recovery dan journal existing; resume tidak format ulang; Git rollback tidak diklaim memulihkan partisi/data/firmware |
| **5. Sambungkan deployment paket bertipe** | Manifest existing + package phase installer, tiga recipe lokal | 4, network/pacman/native user+sudo | Native terlebih dahulu, yay bootstrap nonroot, lima AUR lain, tiga local recipes terpisah; paket fondasi tambahan dinyatakan oleh pemiliknya | Tidak ada local recipe dikirim ke AUR; paket resolve/install/provenance benar, Howdy dan v4l2loopback cocok kernel. Manifest 146/6+3 adalah bukti tree, bukan pin seluruh versi; reuse kontrak recipe accepted | Simpan artefak versi sebelumnya yang diperlukan untuk boundary berisiko; pulihkan paket dengan pacman sesuai ABI/dependensi, bukan Git saja |
| **6. Sambungkan materialisasi fresh-file** | Payload map/materializer kandidat dan pilot yang benar-benar perlu | 3/5 | Absent → create; existing sama → reuse; drift → stop/review. `ds`/secure-launch dan mode tepat, receipt mengikuti output rendered | Disposable fresh home/root menunjukkan shell/terminal/nvim/Openbox/CLI/unit terpasang tanpa dummy live files; conflict/partial apply rollback lulus. Bukti pilot existing dipakai ulang, guard-nya tidak dilemahkan | Backup before/absent + hash/mode/owner; rollback hanya file milik apply. W-a AppFlowy dan overlay helpme pada acuan tidak ditimpa |
| **7. Lengkapi layanan dasar** | Replay network/time/storage/power/audio user services; docs10/50/61 dan installer service phase | 4/5/6, fondasi target | Native service enablement dan kebijakan DNS/radio; pisahkan ordinary services dari mode PC | Target memiliki network/time/DNS, PipeWire/WirePlumber, maintenance yang diminta; dependency tersedia. Reuse accepted policy; jangan mengaktifkan daemon template/static unit membabi buta dari snapshot | Restore drop-in/config dan state enablement yang dicatat; jangan reset jaringan/container lain |
| **8. Hubungkan pemulihan Vaultwarden dari kedua repo** | Repo `vault` bootstrap/adapter dan pemanggil pada repo kredensial/installer | 1/5/7; backup dan bahan pembuka tersedia; target pengganti dipilih | Hilangkan keharusan USB pada jalur baru, gunakan input privat; restore/data/service/client berbeda; tidak memanggil bootstrap pada vault aktif | Disposable restore membuktikan archive/SQLite integrity, Docker+tailnet HTTPS, login/item lama dan jalur backup/push yang benar. Lama/new URL dituntun; error partial restore tidak menghapus data. Bukti script lokal reused; isi archive belum dianggap proven | Preserve snapshot/data target dan bukti fase; jangan rerun setup overwrite. Cutover hanya satu server pemilik perubahan; rollback data mempertimbangkan perubahan sejak cutover |
| **9. Hubungkan pemulihan SSH dan rclone** | Consumer input privat/Notes; SSH reconciler; Drive units/script | 8 untuk sumber Notes; 3/6/7; mapping source terpilih | Dua config rclone dipisah, key/fingerprint, chmod/chown target dan native TPM reseal | SSH autentikasi dan rclone resolve pada target, root/user owner benar; tidak mengunci penerimaan ke hash token OAuth historis yang sudah berubah. Reuse fingerprint/proof kontrak, bukan ulang tes pada mesin lama | Backup per artifact; rollback file/credential yang matching. Jangan rotasi key atau ganti remote secara implisit |
| **10. Hubungkan keyring native** | `keyring/reconcile.py`, input privat, user unit drop-in | 9; keyrings dan recovery artifact tersedia | Restore/recover/reseal/apply; setup hanya untuk keputusan vault baru kosong yang eksplisit | Vault lama terjaga, native Secret Service owner benar, target Spotify/Brave tanpa form dan password/face fallback tetap. Reuse native dummy/fault proof; external copy baru harus tersedia | Disable/restore native drop-in sesuai lifecycle; jangan menghapus vault/recovery untuk mengulang setup |
| **11. Sambungkan satu owner asset/fitur tiap pekerjaan** | Reconciler+installer map terkait, matching CLI/receipt, manifest/recipe jika diperlukan | 5/6; bukti hardware untuk owner terkait | Antrean: wallpaper+media → fokus overlay → OEM audio → OCR → camera/model/PC rules → caption. Setiap panah berarti pekerjaan terpisah; recipe camera dan Cast tetap milik package phase | Setiap owner punya payload/model/license/hash/import/aktivasi yang lengkap; camera IR tetap private, hanya update idle; caption pinned download valid. Tidak menyalin Downloads/cache/runtime receipt. Reuse accepted fixture/proof saat source/deps sama; kualitas kandidat tetap pending | Existing rollback per owner, busy-reader gate, native stock/previous-GREEN pada boundary yang mendukung; tidak full rollback autostart/helpme lama |
| **12. Hubungkan Howdy/PAM dan face enrollment** | Package-owned PAM melalui edit semantik, config Howdy/browser-auth, pemanggil installer | 5/6/11 untuk capability IR/RGB target | Boundary autentikasi tersendiri: bukti device IR, enrollment lokal, sudo/login dan secure-launch; tidak wholesale replace PAM | Anchor unik benar sebelum write; password fallback tetap; face/password aplikasi diuji sebagai desktop user pada target. Reuse kontrak auth/IR yang sudah diterima; fixture tidak mengganti observasi target | Backup PAM sebelum edit; pulihkan native password path bila enrollment/adaptasi gagal; jangan membuka IR ke user atau menjalankan browser sebagai root |
| **13. Sambungkan dev provider dan satu proyek pertama** | Provider phase dan repo proyek/mapping privat | 5/6/8/9; proyek dipilih | Provider lifecycle sesuai docs14/15; DB portable opt-in existing; satu proyek dahulu sebelum daftar lain | Shell/Node/Nvim regenerate, coding provider auth yang dipilih; clone + .env + migrations/seeds + run proyek pertama tanpa perintah ad hoc. `github-audit` diberi owner/input atau keputusan eksplisit; tidak dibiarkan dependensi tersembunyi | Hapus hanya hasil generate/clone milik percobaan bila perlu; config sebelumnya disimpan; jangan memulihkan raw DB dev/vault secara tertukar |
| **14. Tutup dependensi startup PC** | `pc`, autostart/session wrapper dan integrasi owner fitur | 7–13 untuk dependensi wajib yang dipanggil sesi | Satu owner startup; daily/work, timer sync/TaskFirst/Smart Wi-Fi/backup, OEM selalu ON, once-per-boot50/50 | Target startup/readback sesuai mode, dependency gagal terlihat, tidak ada setter bersaing, layanan vault tetap. Reuse OFF→AI proof lama sebagai kontrak; target boot proof baru tetap diperlukan | Existing PC recovery/off/native path; selected-mode marker milik target, bukan copy runtime journal lama |
| **15. Buktikan penerimaan ujung-ke-ujung dan update** | Target disposable/setara, proof report existing, README privat, CURRENT_STATE | 4–14; scope kontrak wajib dan pending jelas | Operator mengikuti hanya README privat. Setelah baseline target lulus, satu native update untuk boundary kompatibilitas terkait; tidak menjalankan seluruh regresi tanpa sebab | Tidak ada arahan/CLI di luar panduan; boot/desktop/dev/auth/vault/data/proyek/accepted controls lulus. Report mengikat revisi, target, boot dan package set; pending jujur. Update yang mengubah dependency membenarkan focused smoke dan boot yang relevan | Jika perlu debugging, tandai percobaan FAIL, perbaiki satu penyebab dan guide, lalu proof baru pada jalur yang terdampak. Jangan memalsukan first-run sukses |

Portability adalah pekerjaan terpisah setelah jalur baseline setara terhubung:
angkat hanya intent yang memang portable, sediakan sesi/package subset yang
tidak memanggil hardware Zenbook, lalu buktikan fresh target hardware berbeda.
Tidak melonggarkan gate DMI/udev saja dan menganggap semua tuning cocok.
Report harus membuktikan unsupported adapter tidak memblokir cabang independen
dan kegagalan fondasi tidak menghasilkan status GREEN. Tidak perlu menunggu
seluruh parity Windows atau implementasi HDR/NPU sebelum baseline bisa direbuild.

Helpme, Super+Copilot fisik dan VPN tetap pekerjaan produk terpisah:
format helpme perlu penjelasan operator, shortcut perlu discriminator kausal
yang belum ditutup, VPN perlu provider/config/route policy. Tidak dimasukkan
diam-diam ke pekerjaan pertama. Jika dipilih menjadi kontrak wajib release,
tutup boundary itu sebelum acceptance release; jangan menandainya berhasil
atau mengubah cakupan tanpa persetujuan.

## 8. Update, deteksi kompatibilitas dan pemulihan minimum

- Pertahankan update native; `update-pc` tetap pemilik workflow maintenance.
  Tidak membekukan seluruh Arch atau menambah daemon reconciliation.
- Cocokkan consumer dan provider yang berubah: PAM anchors setelah update
  Howdy/PAM, kernel+DKMS untuk Camera AI, OpenCV/MediaPipe dan model import,
  PipeWire graph, Whisper CLI/model, Openbox keymap/RandR dan browser/libsecret.
  Cek hanya boundary yang dependency/source-nya berubah; readback bukan
  alasan mengulang accepted call/HP/OCR pada mesin lama setiap kali.
- Recipe lokal menyimpan patch/source/checksum; source update berarti rebuild
  terarah dan proof terkait sebelum promosi. Flag/wrapper operator berada di
  payload sendiri, bukan edit binary/package-generated config tanpa owner.
- Konfigurasi gagal apply memakai backup dan drift guard existing. Adapter
  runtime bermasalah boleh kembali stock/previous-GREEN bila boundary mendukung.
  File Git rollback, package/ABI rollback, native vault/data recovery, dan
  disk/firmware recovery adalah operasi berbeda; jangan menyebutnya satu switch ajaib.
- Perubahan fitur yang diterima wajib membawa canonical intent, dependency,
  replay, default, proof dan catatan input ke revisi sumber rekonstruksi yang
  disepakati. Tidak auto-merge stack PR atau menganggap origin/main sudah setara.

Kontrak pacstrap sebagai pemasang ke root baru sesuai [manual Arch](https://man.archlinux.org/man/pacstrap.8.en).
Lifecycle paket/update mengikuti [pacman](https://man.archlinux.org/man/pacman.8.en);
recipe source menghasilkan paket native melalui [makepkg](https://man.archlinux.org/man/makepkg.8.en).
Referensi upstream itu menjelaskan mekanisme, bukan bukti target sudah berjalan.

## 9. Hasil pekerjaan pertama dan kelanjutan

**Pekerjaan1 dilaksanakan setelah persetujuan:** repo kredensial privat,
README tunggal, alat input dan kontrak ownership recovery sudah tersedia.
Ini langsung melayani kriteria sukses operator dan menutup dependensi yang
menentukan urutan restore. Mengerjakan helpme, VPN atau memulai installer
lebih dahulu tidak menutup masalah tersebut.

Hasil pekerjaan pertama yang dapat diperiksa: repo PRIVATE benar-benar ada,
README dari akses GitHub sampai alur akhir, struktur lokasi input lokal dan
mapping dua repo, daftar prasyarat yang eksplisit, serta satu command entry
yang status implementasinya jujur. Kerangka/panduan belum disebut “berhasil
rekonstruksi” sebelum pekerjaan dependent dan proof target selesai.
Tidak memasukkan kredensial user ke percakapan atau menyimpan nilai di blueprint.

Hal yang masih membutuhkan keputusan saat boundary-nya tiba: target
disposable/disk yang dipakai, pilihan username/identitas target,
daftar proyek/dataset wajib, serta apakah fitur kandidat tertentu wajib sebelum
release. Format helpme dan provider VPN tetap pilihan yang belum diberikan.
Tidak perlu memutuskan semua itu sekarang untuk mereview urutan ini.

**Pekerjaan2:** dipilih `install` + `scripts/installer` dari kandidat
`one-command-clean-installer@a8af926`. Fondasi native boot/resume kandidat
mempunyai proof VM sebelumnya; proof itu dipakai ulang sesuai cakupannya,
bukan diklaim sebagai rekonstruksi feature tree terbaru. Kontrak `describe`
dan private `./start plan` mengikat sumber ke satu commit penuh. Sambungan
identitas/paket/restore/fitur masih dinyatakan dalam `assembly_pending`, sehingga
mutator lama tidak dijalankan seolah integrasi selesai.

**Pekerjaan2b:** sesuai koreksi operator, ubah pelaksana fase existing
untuk mencatat kegagalan, lanjut pekerjaan independen, BLOCKED untuk prasyarat
gagal, lalu Welcome + ringkasan. Ini satu boundary orchestration/report, sebelum
pekerjaan3 identitas dan consumer berikutnya. Tidak membangun engine baru atau
mengulang proof VM/fitur accepted. Input riil dan proof rekonstruksi tetap pending.


Hasil pekerjaan2b: pelaksana postboot existing kini memakai worker Bash strict per
fase dan journal atomic, melanjutkan pekerjaan independen, serta mencatat BLOCKED
dengan prasyaratnya. Adapter input dan gesture terpisah. Penutup Welcome singkat
merangkum hasil; laporan lengkap disimpan. Partial mempertahankan pending dan
belum masuk handoff/reboot sukses. Job4 tetap menutup laporan kegagalan fondasi
ISO serta panduan operator lengkap. Berikutnya pekerjaan3, input identitas.


Hasil pekerjaan3: satu profil target publik dari input privat mengalir ke native
account/group, sudoers, hostname, handoff dan pemeriksaan owner/izin. Shell dan
Openbox memakai home sesi; helper Drive memilih akun profil melalui NSS. UID/GID
opsional tetap kompatibel dengan input awal; tidak mengubah akun PC acuan.
Proof fixture/default+alternatif, visudo native, ekspansi libobt dan file/mode
terarah tidak mengganti proof native account/boot target. Berikutnya pekerjaan4:
panduan dan input native ISO/boot/resume, termasuk laporan kegagalan fondasi.
