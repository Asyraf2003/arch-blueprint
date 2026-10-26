# Handoff — Arch Frankenstein

Diperbarui26Oktober2026. Status operasional tunggal, branch/HEAD, proof dan next
slice berada di checkpoint TERATAS CURRENT_STATE.md. Dokumen ini adalah prompt
kelanjutan; tidak menyalin status mutable dari checkpoint tersebut.

## Cara melanjutkan

Baca AGENTS.md → PROJECT_DOCTRINE.md → checkpoint teratas CURRENT_STATE.md →
workflow docs36. Periksa branch/HEAD/diff serta hanya proses/artefak yang relevan
untuk boundary aktif. Sambung pekerjaan yang belum selesai, jangan restart dari
awal atau mengulangi tes accepted hanya karena sesi berganti.

Untuk kesinambungan HP, VM aktif dan buku tes lokal, ikuti
[continuity47](47-recovery-session-continuity.md) serta dua indeks privat yang
dirujuk checkpoint. Bagian riwayat di bawah mempertahankan scope saat ditulis;
pending/status lama tidak mengalahkan checkpoint teratas atau keputusan terbaru.

C foreground POCO USB diterima dan dipublikasikan melalui Blueprint PR164 serta
private PR43. Delapan kasus native PASS dan empat cleanup flags TRUE; session
sudah CLOSED. Tidak ada fingerprint, bootstrap, package check atau input HP yang
tertunda. Scope-nya provider foreground/dummy, bukan recovery data nyata atau
workstation GREEN. Gunakan proof lengkap di CURRENT_STATE/docs37.

D dipecah menurut dependensi: envelope dummy dengan context/hash/promosi
(docs38), kemudian staging konsisten owner native dan jalur pembuka/transfer
produksi, baru consumer installer E, panduan tunggal F, VM G dan arah balik H.
Kelulusan satu bagian tidak berarti seluruh D selesai. Ekspor/rotasi rahasia,
aktivasi native, deployment host dan target VM tetap mengikuti boundary/proof
masing-masing. Alur Drive lama yang mengunggah home tetap ditahan; jangan membuat
ready marker untuk menyalakannya.

Fixture integrasi D2 dijelaskan di docs39; barrier native owner Vault dan proof
layanan disposable dijelaskan di docs40. Gunakan proof accepted/pin owner dari
checkpoint. Proof disposable tidak menggantikan enrollment writer produksi,
capture nyata, keyring/item nyata atau integrasi paket sebelum consumer.
Sambungan selected-owner ke D1 dan output keyring di luar Git ada di docs41;
kontrak tiga input owner tambahan ada di docs43. Dukungan format lima owner
belum membuktikan kelengkapan input nyata atau kesiapan kit rekonstruksi.
Kontrak pembuka luar native age terenkripsi ada di docs44; bundle pembukanya
harus tersedia sebelum dan di luar kit. Status enrollment/proof mengikuti
checkpoint, bukan asumsi dari tersambungnya kabel USB.

## Prompt sesi berikut

```text
Lanjutkan /home/asyraf/projects/arch-blueprint-features,
repo Asyraf2003/arch-blueprint. Gunakan branch aktif yang dinyatakan checkpoint
teratas CURRENT_STATE.md; target feature stack fix/zenbook-caption-latency.
Jangan memindahkan seluruh stack fitur unrelated ke main.

Baca AGENTS.md → PROJECT_DOCTRINE.md → checkpoint TERATAS CURRENT_STATE.md
→ docs/36-android-pc-recovery-workflow.md; lalu kontrak slice aktif yang dirujuk.
Workflow sudah disetujui dan eksekusi diotorisasi. Pilih satu pekerjaan terfokus
berdasarkan dependensi, lanjut sampai hasil konkret/proof/publikasi yang berlaku,
lalu derive next valid slice. Jangan meminta izin ulang untuk langkah rutin.

TUJUAN FINAL
Operator hanya membaca README privat Asyraf2003/arch-credentials lewat HP:
Ventoy → Arch → login GitHub/clone → input yang dituntun → workstation berfungsi
→ Welcome to Arch Frankenstein. Termasuk akses awal GitHub dan setiap input
manual/provider. Jika perlu panduan lain, arahan AI, perintah improvisasi atau
trial-and-error, percobaan panduan gagal. Perbaiki penyebab dan buktikan bagian
terdampak; keberhasilan perbaikan manual tidak mengubah hasil percobaan awal.

KEPUTUSAN YANG SUDAH TETAP
- Arch/pacman/systemd/native owner fondasi. Nix/Gentoo gagasan switch/portability
  dan tuning terarah, bukan distro/tool baru atau framework kedua.
- Android ↔ PC sumber pemulihan utama. Empat pegangan darurat: email, password
  Google, sepuluh backup code Google, passphrase recovery yang terpisah.
  Pembuka paket harus benar-benar dapat dipulihkan; login Google bukan pembuka.
- C memilih Termux private app storage + OpenSSH/SFTP + age foreground via USB.
  Jangan ulang persiapan/pairing accepted. Persistent pairing, kunci produksi,
  background/biometrik dan lokasi ciphertext darurat belum otomatis terbukti.
  Tidak menambahkan kewajiban USB pada semua jalur pemulihan.
- Repo privat credentials: panduan/mapping; repo privat vault: native Vaultwarden
  backup/restore. Notes SSH/rclone lama berada di Vaultwarden lokal, bukan sumber
  Bitwarden cloud independen. Dua repo tetap masuk analisis clone/recovery.
- Tidak menambah raw secret/pembuka paket ke Git. Input/backup/history lama tetap
  dipertahankan sampai migrasi terfokus membuktikan jalur baru. Jangan audit
  nilai rahasia atau memintanya lewat chat; gunakan fixture untuk implementasi.
- Drive hanya ~/media, ~/document, ~/download → mypc/media, documents, downloads,
  file raw dan no-delete. Media dibuat jika belum ada; legacy mypc/docs tetap.
  Bukan backup home/kit; DB/.env/uploads/proyek butuh owner mapping eksplisit.
- Gagal dicatat, independen lanjut, dependen BLOCKED. Welcome ringkas hasil
  sukses/gagal/skipped/blocked. FORMAT/ASSEMBLY/CI PASS bukan workstation GREEN.
- Pertahankan GREEN. Reuse evidence accepted tanpa discovery/tes ulang kecuali
  source/dependensi berubah, kegagalan baru, atau kebutuhan integrasi nyata.
- Issue/commit/PR/CI dan publish hasil terfokus. Private guide ke main, Blueprint
  ke target feature stack yang ditentukan; runtime pin maju hanya saat consumer
  terintegrasi dan proof relevan. Jangan klaim clone-main sudah sama workstation.
- Publikasi manual dari terminal lokal memakai git/gh; kuota Actions habis.
  Gunakan [skip ci] pada head DAN merge subject. Tes lokal tetap berjalan;
  jangan ubah billing/workflow atau mengklaim hosted CI. Draft belum terbukti
  tidak dimerge/dipin pada main karena sesi berganti; kandidat pengujian mengikuti
  aturan continuity47 dan dicatat terpisah.
- Gunakan keputusan proyek terbaru dari checkpoint: operator memilih clone saja
  untuk proyek yang dipilih; database/.env/uploads lokal dummy. Jangan membuka
  kembali side quest inventaris DB yang sudah ditutup operator.
- Pembahasan terbaru mengungguli docs lama. Angkat fakta lama hanya bila ada
  konsekuensi kritikal konkret yang masih perlu keputusan operator.

SEBELUM BERHENTI / SESI PULIH
Simpan checkpoint sebelum pekerjaan panjang dan tiap hasil penting: source SHA,
proof, batas klaim, branch/diff, proses/target milik sesi, cleanup/rollback, next
step dan input yang sungguh tertunda. Jangan reset edit, mengulang format disk,
menghidupkan proses/VM atau tes accepted dari prompt historis. Data proyek nyata
yang belum dipilih tidak boleh ditebak kosong. Detail evidence/hardware/VM lama
ada di CURRENT_STATE serta docs32/docs34; pakai sesuai scope, bukan full GREEN.
```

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
