# Handoff — Arch Frankenstein

Diperbarui23Oktober2026. Status operasional utama tetap CURRENT_STATE.md.

## Checkpoint terbaru — Drive A/B merged; pemilihan Android C aktif

PHONE_PACKAGES=READY tetap diterima. Percobaan bootstrap kini FAIL: operator
mengonfirmasi curl gagal terhubung, dan proof native menunjukkan sesi PC56080
sudah expired, kasus transfer kosong, seluruh mapping/server miliknya ditutup.
Bukan alasan mengganti paket/Termux/DNS. README privat sedang dikoreksi agar
langkah PC foreground yang eksplisit selalu mendahului HP, dengan expiry yang
terlihat dan restart dari PC saat habis. PR164 masih OPEN; belum pairing/transfer
nyata. Ikuti checkpoint CURRENT_STATE untuk source, sesi baru dan next boundary;
sesi lama/proof lsiw0fws tidak aktif lagi. Koreksi sourceb2cdf23 dan private guide
1a541df8 lulus exact CI; sesi baru14095/proof39xskmo8 kini WAIT_PHONE, expiry
06:05:39WITA. Pertanyaan async menautkan guide yang memulai dari PC dan menunggu
fingerprint aktual HP. Bukti HTTP200/cocok bytes dari shell Android tersimpan;
belum eksekusi Termux/SSH. Jangan menganggap READY lama atau keyscan sebagai
identitas yang diterima. Periksa proof owner/stage baru untuk melanjutkan.

- Operator meminta eksekusi; PR156 merged `f5e84d232c921bc46d7b243b9b6554ab907b0c0e`.
  Source A/B merged melalui PR158 pada `f4feae37a45046d0c713346105220ee34e1db32f`.
  Branch aktif `feat/poco-usb-pairing`, setelah PR163 checkpoint POCO merged.
  Mapping lokal media/document/download
  sudah ditetapkan ke mypc/media/documents/downloads; ~/media dibuat sesuai
  instruksi. Upload home lama terbukti sedang berjalan lalu dihentikan melalui
  unit existing. Timer disabled/inactive, MainPID/ControlPID0, ControlGroup kosong.
  Source owner pengganti sudah diuji; pemasangan host/aktivasi upload belum
  dilakukan. Lihat CURRENT_STATE untuk proof terkini; pairing Android dan VM
  belum dimulai.

- Source B lulus7 native-copy,12 recovery dan12 identity cases; exact CI native
  dan installer PASS. PR158 merged ke feature stack, private PR35 merged ke main
  pada `cbdd77bff0e283691221b4e1048bd8065ad219a6`, pin f4feae37. Owner host lama
  tetap ditahan oleh drop-in
  ~/.config/systemd/user/drive-sync.service.d/90-blueprint-policy-hold.conf
  dengan ready path yang masih tidak ada (lihat CURRENT_STATE). Jangan mengisi
  marker untuk melewati hold selama helper lama masih terpasang. Kedua unit
  inactive/dead; tidak ada cloud copy baru atau migrasi data.

- Keputusan terbaru: Android/PC saling memulihkan Vault/kredensial/bahan
  rekonstruksi. Empat pegangan: email utama, password Google, sepuluh backup
  code Google, dan passphrase paket recovery terpisah. Tidak mewajibkan USB.
- Drive hanya `mypc/media`, `mypc/documents`, `mypc/downloads`, file asli tanpa
  arsip/crypt pada jalur ini; penghapusan lokal tetap menyimpan salinan Drive.
  Canonical source sudah sesuai; live helper lama yang mengunggah home masih
  terpasang dan ditahan. Jangan membuat ready marker untuk menyalakannya.
- Rancangan dan tata cara sebelum/sesudah pergantian sesi tersimpan di docs36.
  Pada sesi pulih baca AGENTS → PROJECT_DOCTRINE → checkpoint teratas
  CURRENT_STATE → docs36, lalu cocokkan branch/HEAD/diff dan metadata proses/VM.
  Jangan mengulang proof accepted tanpa alasan baru, reset edit, atau format
  target ulang. Catat checkpoint sebelum pekerjaan panjang dan tiap hasil penting.
- C mengevaluasi Termux private app storage + OpenSSH + age untuk bootstrap
  tanpa desktop. POCO F6 adalah HP recovery; Redmi12 hanya mirror historis.
  USB/ADB privat PASS: model24069PC21G/peridot, Android16/SDK36/user0. Server
  probe sudah berhenti; belum ada forward/pairing. Proof privat ada di
  recovery-android/poco-metadata.ytm77ugr; serial tidak masuk repo.
  Metadata awal Termux ABSENT sudah historis: user memasang Play Store
  googleplay.2026.10.09/code142. Screenshot tes.jpeg membuktikan InRelease
  termux.net gagal dan openssh/age belum siap; jangan percaya pesan up-to-date.
  Probe menemukan perbedaan jalur DNS pada PC; Android shell juga resolve IP
  screenshot. DNS/VPN belum diubah. Operator menyetujui ganti aplikasi baru
  yang kosong, lalu memasang F-Droid sendiri. Metadata23Oktober PASS:
  Termux0.118.3/code1002, installer org.fdroid.fdroid, user0 installed/launched.
  User melaporkan dua perintah awal selesai; jangan uninstall/reinstall atau
  ulang paket tanpa sebab. Cukup pemeriksaan native command/version pada
  README privat. Host APK/index selesai dari HTTPS dan SHA256 APK cocok indeks;
  signature JAR tidak diverifikasi karena SHA1 ditolak native Java. Cache UNUSED;
  jangan memasang ulang HP dari cache. Pemilik download/ADB sudah berhenti.
  Private PR37 source7134aa8 PASS CI39823504654/job119980607441; guide menyediakan
  shortcut capability-only, merged ke private main8324aca1639e9a028b99fc423317352bcfcc5812.
  Pertanyaan async menautkan guide exact itu; tunggu hasil pemeriksaan minimum.
  Operator sudah menjawab pemeriksaan=READY. Siapkan runner USB/guide pairing
  dan minta hanya bootstrap/fingerprint HP. Reuse proof;
  pemasangan aplikasi belum merupakan C acceptance.
  Belum ada uji VM, ekspor/rotasi rahasia, pairing, upload atau aktivasi timer.
  Evaluasi dan batasnya di docs37 / Issue159;6 kasus native SSH/SFTP+age lokal
  dan exact CI39785749318/job119848367770 PASS pada source bd89e3e. PR160 merged
  4ec1cfc, hanya provider experiment/docs; private pin tetap f4feae37. Key/data
  dummy dan server loopback sementara membuktikan provider/penolakan peer/
  kerusakan/putus-retry, belum pairing pertama/transport HP nyata. Lokasi
  ciphertext darurat dibahas setelah alur dua perangkat.
- Jobs1–15 di bawah adalah bukti wiring alur input repo yang lama. Tidak
  membuktikan kemampuan Android ↔ PC atau workstation GREEN. Dokumen lama yang
  mewajibkan seluruh pembuka berada dalam dua repo dikalahkan keputusan terbaru.

## Riwayat jobs12–15 — wiring input repo; acceptance target ditunda

- Job12 blueprint PR146 merged ke `fix/zenbook-caption-latency` pada merge
  `e28f2826999554924c75dc0ed6f9406a39903e44`; source head
  `c4c30e861699acc840ea0514156cb3c0f5b2c6b5` dan CI final lulus. Private PR27
  merged ke `main` pada `0acc3838fc7246bdcf99de34cde5b76a56d612e1`; exact CI juga
  lulus. Face/password fisik tetap ditunda sampai instalasi lengkap.
- Job13 mengurai Node/NVM, Codex install/sign-in, Claude install/sign-in,
  Neovim/Mason dan proyek menjadi fase independen. Source/proyek berasal dari
  dua repo privat; `inputs/projects.json` membedakan pilihan belum selesai dari
  pilihan kosong yang disengaja. Retry memperbarui clone credentials dengan
  fast-forward tanpa menimpa perubahan lokal. Pemulihan file sumber hanya boleh
  berasal dari `arch-credentials` atau `vault`.
- Blueprint PR148 source `2a37b124d6778d368d4324252420abad760070f8` merged
  sebagai `c6fc5777401bd99cd06c7c0241734c79d8984476`; exact CI run39724182865
  lulus. Private guide PR29 merged `4b703a3b4ef5bc93ac94165f5f8c23e1df4595b5`,
  source-pin PR31 merged `72cb1bc280fcb5b75be70c0c31609b476bd0178d`. Issues147,
  28, dan30 menjadi riwayat pekerjaan; fixture proyek/fase/sumber/sintaks serta
  14 test bridge privat lulus. Nilai pilihan proyek operator belum diisi dan
  tidak ditebak. Jangan menguji provider atau meminta login target sebelum
  job14–15 dan penerimaan akhir siap.
- Job14 startup/session handoff: blueprint PR150 source
  `d6211eccdfcd4e02f865d30d631e6ed366d9b3a7` merged sebagai
  `35b1514f0bdad255bb49784bb9bceb4a12aceff4`; exact installer CI run39725272435
  PASS198, ShellCheck dan clean-tree. Closure assembly PR152 merged sebagai
  `cd07fb7513371d6f9d20456f4bc2869504af8f95`; exact CI run39725500878 PASS.
- Job15 private sole-guide PR33 merged `c5857673831a68a0138d822159c282191d144245`;
  exact CI run39725660816 PASS58. Pin tersebut menghasilkan semua subsystem
  CONNECTED, `ASSEMBLY=CONNECTED`, `WORKSTATION=NOT_PROVEN` saat `./start plan`.
  README mengarahkan Ventoy → Arch → clone/input → `./start run` → Welcome,
  termasuk input manual, retry dan interpretasi hasil parsial. Pilihan proyek
  operator masih belum diisi dan tidak ditebak.
- Progress wiring 15/15 (100%); target acceptance gabungan tetap ditunda sesuai
  arahan operator. Jangan klaim GREEN sebelum target baru lulus kontrak wajib.

```text
Lanjutkan /home/asyraf/projects/arch-blueprint-features,
branch aktif feat/poco-usb-pairing, repo Asyraf2003/arch-blueprint.
Base/target feature stack tetap fix/zenbook-caption-latency.

Baca AGENTS.md → PROJECT_DOCTRINE.md → checkpoint TERATAS CURRENT_STATE.md
→ docs/36-android-pc-recovery-workflow.md.
Docs35 pernah disetujui untuk alur lama. Eksekusi workflow docs36 sudah disetujui;
C aktif dengan F-Droid terpasang dan PHONE_PACKAGES=READY diterima.
Batas berikut ialah bootstrap sesi USB dan fingerprint HP; jangan ulang paket.
Pairing/transfer nyata belum terbukti. Gunakan checkpoint teratas untuk boundary.
Jangan mengulang discovery/tes accepted hanya karena berganti sesi.

TUJUAN FINAL
Operator membaca hanya README repo privat Asyraf2003/arch-credentials lewat HP:
Ventoy → pasang Arch → login GitHub/clone → input yang dituntun → workstation
berfungsi → Welcome to Arch Frankenstein. Semua instruksi, termasuk akses awal
GitHub, harus ada di halaman itu. Script mengambil blueprint dan repo vault.
Jika perlu panduan lain, arahan AI, perintah improvisasi atau trial-and-error,
percobaan panduan GAGAL walaupun kemudian berhasil diperbaiki manual. Perbaiki
penyebab/panduannya dan buktikan alur yang diperbaiki pada target yang sesuai.

KEPUTUSAN OPERATOR TERBARU
- Arch/pacman/native lifecycle tetap fondasi. Nix/Gentoo adalah gagasan untuk
  rekonstruksi/switch/portability dan tuning terarah, bukan instalasi distro lain.
- Android dan PC adalah sumber recovery utama satu sama lain. Empat pegangan
  darurat: email utama, password Google, backup code Google dan passphrase kit.
  Belum dipilih penyimpanan Android, transfer serta lokasi ciphertext darurat;
  jangan menganggap Google Authenticator membuka backup atau mewajibkan USB.
- Vaultwarden untuk kredensial harian; repo credentials untuk panduan tunggal
  dan mapping. Target baru tidak memasukkan raw secret/pembuka paket ke Git.
  Existing input privat tidak dihapus sebelum migrasi terfokus membuktikan recovery.
- Drive hanya mypc/media, documents dan downloads, raw dan mempertahankan
  salinan file yang dihapus lokal. Blueprint/proyek membangun source/config;
  database, .env dan uploads tetap perlu mapping data penting yang eksplisit.
- Notes SSH/rclone existing berada di Vaultwarden lokal yang dipulihkan, bukan
  Bitwarden cloud independen. Input otomatis bila native boundary memungkinkan;
  bila perlu input manual, petunjuk dan informasi tetap dari README privat.
- Pembahasan terbaru mengungguli dokumen/keputusan lama. Bahas kembali hanya
  fakta lama dengan konsekuensi kritikal konkret yang masih perlu dipertimbangkan.
- Kegagalan komponen dicatat; lanjut semua pekerjaan independen. Dependensi
  yang kehilangan prasyarat ditandai BLOCKED. Welcome di akhir tetap tampil
  dengan ringkasan berhasil/gagal/dilewati/terblokir, termasuk hasil parsial.
  Status GREEN hanya setelah kontrak wajib benar-benar lulus.
- Eksekusi SATU pekerjaan terfokus, pertahankan GREEN. Tidak perlu izin tiap
  perintah rutin yang sudah berada dalam lingkup. Gunakan Issue/commit/PR dan
  main untuk hasil terfokus yang selesai; jangan merge stack fitur tak terkait.

RIWAYAT PEKERJAAN1–2 / BUKTI LAMA DIPAKAI ULANG
Repo PRIVATE Asyraf2003/arch-credentials ada di
/home/asyraf/projects/arch-credentials. README adalah panduan tunggal; start
input/check menyiapkan input lokal. Tidak ada input riil yang diimpor agen.
Pekerjaan2 memilih SATU installer existing: install + scripts/installer dari
one-command-clean-installer@a8af926. Kandidat install.sh tidak digabungkan.
Private start plan mengambil commit penuh yang dipin lalu memanggil describe,
tanpa deploy. Pada checkpoint pekerjaan2, assembly identitas/paket/private/fitur
belum selesai. Bukti dan SHA publikasi terbaru lihat checkpoint TERATAS.
81 tes installer +14 source bridge +14 input lokal PASS. Proof VM native
boot/resume kandidat digunakan ulang sesuai cakupannya, tidak diulang dan
bukan bukti rekonstruksi feature tree baru atau Ventoy/perangkat fisik.

Native gh dan Git HTTPS dengan credential helper gh sekarang berhasil untuk
read/push/fetch/merge; owner sudah terverifikasi. GitHub MCP tidak tersedia pada
turn penutupan pekerjaan5. Prioritaskan connector yang tersedia dan cukup, atau
gunakan transport native yang sudah terbukti. Jangan meminta login/permission
ulang atau mengekstrak token untuk audit tanpa sebab baru.

PEKERJAAN BERIKUTNYA / ANDROID C
Workflow docs36 sudah disetujui dan eksekusi berjalan. A/B source serta panduan
privat merged, CI PASS; cloud copy/host deployment belum dilakukan. C memilih
penyimpanan/transfer bootstrap dengan native provider dan dummy input terlebih
dahulu. POCO F6 Android16/SDK36/user0 dan ADB metadata sudah PASS; Termux belum
terpasang pada user aktif. Lanjut persiapan Termux F-Droid, guard paket global,
native OpenSSH/age, pairing lalu dummy USB proof. Jangan meminta ulang metadata
yang sudah ada; proof mirror Redmi12 lama tetap historis. Setelah paket,
consumer serta panduan siap, agen menguji VM kosong mengikuti README, dengan
interaksi pemilik hanya bila provider/perangkat perlu.

Pekerjaan1–10 tersambung. Bukti native accepted1–7 tetap dipakai ulang.
Pekerjaan8: blueprint PR133 source48f7dc5/merge044891e, private PR20 source9ddbaf3/
merge33b2ae5, Vault PR2+PR3 source4f61a1e/merge37254c4. CI162 installer +46 privat
+19 Vault PASS. Source code Vault dipin terpisah dari arsip terbaru; restore
mempertahankan data/arsip miliknya, dispatcher melanjutkan fase independen.
Snapshot nyata/SQLite dan server Docker lokal VM lulus. Kunci baru sudah menjadi
recipient backup berikutnya; native backup/push main berhasil setelah perbaikan
HTTPS eksplisit untuk origin SSH. Server/database lama tidak direstore/direstart.

Koreksi operator22Oktober: "belakangan ujinya, fokus pasang setelah sudah semua
baru saya uji coba sekaligus". Tunda permintaan login node Tailscale/uji target
operator hingga semua wiring siap. CLI upstream menolak HTTP loopback; bukan
bukti password salah. HTTPS/item lama dan acceptance final tetap NOT_PROVEN.
Lanjut implementasi satu per satu dengan fixture terarah, bukan menandai semua
GREEN atau mengulang bukti accepted. VM8/helpers dihentikan; disk/TPM tersimpan.

Pekerjaan9 tersambung: PR135 code0c5d7bb/mergef9c8ec2, private PR22 codeb0ce21e/
mergea5570e1. CI172 installer +50 privat PASS. ./start recovery-input menyiapkan
mapping Note UUID/file privat; ./start recovery memakai consumer SSH/root-rclone/
user-rclone yang terpisah, fingerprint native, TPM/agent dan provider. Token OAuth
native boleh refresh; key/crypt/remote drift dipertahankan. File privat dapat
melanjutkan saat Vault Note tertunda. Actual input dan native acceptance ditunda;
tidak ada ekspor key/config/TPM pada PC acuan oleh agen. Semua detail di checkpoint.

Pekerjaan10: PR137 codeb237bcc dan private PR24 code61bcd56 sudah merged;
CI178 installer +13 keyring lifecycle +54 privat PASS. ./start keyring-input
menyiapkan backup native secara eksplisit oleh operator, bukan agen. Target
./start keyring mengimpor→reseal→apply native; tidak setup vault kosong, tidak
menimpa app writes sesudah handoff. Actual input/TPM/app acceptance ditunda.

Pekerjaan11 tersambung: wallpaper PR138, fokus PR139, OEM audio PR141, OCR PR142,
camera PR143, caption PR144; semuanya merged dengan CI PASS. Fokus/audio menerima
hanya exact canonical CLI staged dan menjaga drift/native rollback. Owner lain
tidak diubah; accepted model/native proofs dipakai ulang. Private PR26 merged main,
pin de42fcd; README dan command enam aset tersedia. Target acceptance ditunda.
Sekarang14 startup,15 panduan+penerimaan tertunda.
Pekerjaan14 mengikat handoff→canonical profile dan receipt payload; pekerjaan6
belum membuktikan integrasi itu. Jangan deploy pada PC acuan.

TETAP DIBAWA
- Source fitur belum terintegrasi seluruhnya ke main. Jangan mengklaim clone-main
  setara workstation atau merilis installer yang diam-diam melewatkan accepted state.
- Native/AUR/3recipe lokal berbeda; fresh-file deployment berbeda dari pilot
  existing-live; model/asset/owner activation harus ikut rekonstruksi.
- Username/home/UID dan hardware adapters belum portable penuh. Hardware lain
  meneruskan fungsi independen; skip nonkritikal bukan sukses palsu fondasi gagal.
- Bukti accepted di CURRENT_STATE/docs32/docs34 dipakai ulang. Target baru tetap
  harus membuktikan perilakunya sendiri, termasuk boot/data/auth/perangkat.
- Super+Copilot fisik masih punya laporan gagal, helpme menunggu format dan V
  belum VPN sungguhan. Caption/kualitas AI/lifecycle pending tidak menjadi PASS
  hanya karena CI. Tidak membuka semuanya sebagai prasyarat tanpa akhir.
- rc.xml W-a AppFlowy dan overlay helpme live yang dikenal harus dipertahankan;
  jangan replay seluruh canonical di atasnya. Backup/receipt ada di checkpoint.

Tutup setiap pekerjaan dengan hasil konkret, proof sesuai risiko, checkpoint,
pemulihan dan next valid step dari dependency workflow yang sudah disetujui.
```
