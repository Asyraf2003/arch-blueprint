# Kelanjutan sesi dan bukti Android ↔ PC

Dokumen maintainer, bukan panduan operator kedua. Operator tetap mengikuti satu
README privat `Asyraf2003/arch-credentials`. Fase, persen, branch dan langkah
aktif hanya mengikuti checkpoint TERATAS [CURRENT_STATE](../CURRENT_STATE.md).

## Urutan pulih

1. Baca AGENTS → PROJECT_DOCTRINE → checkpoint teratas CURRENT_STATE →
   [handoff33](33-zenbook-session-handoff.md) →
   [workflow36](36-android-pc-recovery-workflow.md).
2. Baca dua ringkasan privat di
   `~/.local/state/arch-blueprint/recovery-production/`:
   `session-handoff-2026-10-26.json` dan `phone-handoff-2026-10-26.json`.
   Keduanya indeks bukti, bukan sumber kunci. Jangan mencetak profile, identity,
   input owner, isi Vault, token GitHub atau output provider mentah.
3. Cocokkan branch/HEAD/diff dengan indeks. Pertahankan pekerjaan lokal dan
   draft; jangan reset, cherry-pick ulang checkpoint atau menganggap draft sudah
   termasuk source pin. Referensi commit/PR terbaru ada pada
   `session-handoff-publication.json` di direktori privat yang sama.
4. Ambil direktori VM dari `selected-software-vm.json`. Periksa identitas proses
   QEMU/swtpm PID **dan** starttime dari `metadata.json`; `control.py status`
   memverifikasi QEMU sebelum QMP. Jangan hidupkan VM kedua pada disk yang sama.
   Jika executor hanya melihat namespace PID Codex dan `/dev` minimal, PID
   host yang tidak terlihat bukan bukti VM berhenti. Simpan GAP akses executor,
   pertahankan identitas/artefak terakhir, dan lanjutkan pekerjaan terisolasi.
   Otorisasi operator tidak mengubah visibilitas sandbox dengan sendirinya.
5. Ikuti satu langkah aktif yang tercatat. Sesudah boundary berubah, perbarui
   checkpoint dan indeks bukti sebelum melanjutkan operasi panjang.

## Kelanjutan HP tanpa mengulang pairing

Proof POCO F6 dengan Android16/user0 dan Termux F-Droid0.118.3/code1002 diterima
pada23–26Oktober2026. Python, Git, age dan OpenSSH sudah disiapkan. Izin perangkat,
pin SSH yang dibandingkan independen, routine opening, emergency capsule dan kit
produksi memiliki bukti terpisah; sambungan USB saja tidak menggantikan bukti itu.

- Gunakan metadata pasangan kanonis privat. Jangan menginstal ulang Termux,
  menerima keyscan sebagai pin, membuat kunci baru, memulai enrollment ulang atau
  meminta passphrase lagi hanya karena sesi berganti.
- Routine key dan capsule darurat berbeda, di penyimpanan privat di luar Git.
  Hash mengikat bytes; age/native keys yang membuka. Jangan menyalin material
  mentah ke checkpoint, PR atau chat.
- Perhatikan pemilik USB saat ini di metadata VM: Phone yang dipassthrough ke
  guest tidak boleh diakses bersamaan oleh ADB/recovery_phone source PC.
- Alamat perangkat USB dapat berubah saat reenumerasi. Infrastruktur VM harus
  mengikuti physical hostbus/hostport dari perangkat terpilih yang diverifikasi;
  jangan replay `hostaddr` lama dari argv historis. Jangan memasang semua USB
  atau menebak target berdasarkan model saja.
- Proof job mencatat terminal/session/forward/reverse/server milik job. Gunakan
  flag cleanup yang sudah diarsipkan; jika proof job baru belum dicatat, tandai
  belum diketahui. Jangan menghentikan semua ADB/SSH/Termux untuk "cleanup".
- Jangan tampilkan screenshot konsol yang mungkin memuat hasil `boot-key`.
  Secret display hanya terminal lokal pemilik; bukti cukup mencatat hasil tetap,
  tanpa nilai. Hapus gambar sementara setelah observasi yang disanitasi.
- H memerlukan Android target terpisah. Jangan reset Phone utama atau menyebut
  fixture Linux sebagai proof Android pengganti.

## Buku bukti lokal yang berlanjut

Untuk tiap proof simpan: source SHA/berkas, nama suite/job, hasil/jumlah, scope,
path artefak, alasan pengulangan dan batas klaim. Setiap status harus membedakan:

| Status | Arti |
| --- | --- |
| Accepted/reused | Source/dependensi masih cocok; tidak dijalankan ulang |
| Local PASS | Tes lokal selesai; bukan hosted CI atau acceptance perangkat |
| Native PASS | Target dan perilaku native yang disebut benar-benar diamati |
| Draft/unverified | Implementasi tersimpan; proof yang diperlukan masih kosong |
| Failed/corrected | Percobaan awal tetap gagal; bukti perbaikan dicatat terpisah |

Pergantian sesi bukan alasan menjalankan ulang tes. Perubahan boot policy
memerlukan tes policy/target/legacy yang terdampak dan boot VM nyata. Perubahan
dispatch `start` memerlukan proof dispatch privat. Perubahan itu tidak otomatis
mewajibkan pengulangan transport accepted, snapshot Vault atau enrollment HP.

Jangan mengubah "check dipanggil" menjadi "check PASS" tanpa exit/status yang
terekam. `INPUTS=COMPLETE`, `ASSEMBLY=CONNECTED`, native decryption, workstation
GREEN dan physical-hardware acceptance adalah klaim terpisah.

Pada driver TTY, tunggu command selesai sebelum mengetik command berikutnya.
Provider interaktif dapat mengonsumsi input terminal yang sudah terantre.
Untuk merekam exit, parse command dan marker dalam baris shell yang sama
(`command; printf ... "$?"`); marker adalah observasi, bukan perbaikan perilaku.
Marker yang tidak muncul bukan izin mengasumsikan status atau mengulang proof
yang hasilnya masih dapat dibaca dari state native.

Observasi journal saat installer aktif boleh memakai TTY guest terpisah dan
serial emulasi existing untuk mengirim hanya field metadata yang diizinkan;
jangan kirim input owner atau rahasia. Tutup socket QMP **beserta makefile-nya**
sebelum memanggil helper kontrol lain: makefile yang masih terbuka menahan
koneksi monitor tunggal. Jika helper observasi macet, cocokkan identitasnya dan
hentikan helper itu saja, bukan QEMU, swtpm atau installer yang masih berjalan.

## Batas publikasi dan draft boot

Gunakan native git/gh lokal untuk Issue, push, PR dan merge yang sudah layak.
Selama kuota Actions habis, gunakan `[skip ci]` pada head dan subject merge;
periksa jumlah run untuk SHA terkait. Jangan mengubah workflow, billing atau
budget dan jangan mengklaim hosted CI. App checks tetap dihormati.

Blueprint mengikuti feature stack yang ditentukan checkpoint; private/Vault
ke main melalui PR terfokus. Draft yang belum memiliki proof tetap draft,
tidak mengubah pin main dan tidak dimerge demi menutup sesi. Setelah tes isolasi,
README/pin kandidat boleh dipublikasikan pada draft privat untuk proof native;
catat revisi kandidat dan batas klaim, lalu merge hanya sesudah proof relevan.

Draft signed-PCR first boot harus dibuktikan sebelum menjalankan installer
guest: config idempotent/drift refusal, token/policy target binding, jalur
legacy, native UKI sections, enroll tanpa rahasia di argv/log, first boot tanpa
input kunci, Secure Boot aktif, final TPM enrollment dan reboot berikutnya.
Perintah mutator draft tidak boleh dijalankan pada source PC. Jangan hotpatch
guest; setelah tes isolasi, publikasikan source dan panduan/pin kandidat yang
cocok lewat draft PR. Guest memperoleh kandidat lewat GitHub sebelum memulai
journal/format, lalu mengikuti README kandidat. Native boot/reboot membuktikan
kelayakan merge; penerimaan panduan terbit tetap diberi source/revisi yang tepat.

Proof terisolasi berada pada `tests/test_installer_paired_boot.py`. Proof native
UKI pada `tests/native-paired-boot-uki.py` menerima direktori tools userspace dan
dua kernel secara eksplisit; tidak memasang paket host. Config/key fixture
disimpan sementara, initrd sintetis, dan tidak ada disk/TPM target yang disentuh.
Signature RSA serta section `.pcrpkey`/`.pcrsig` yang benar membuktikan konstruksi
UKI, bukan boot, unseal TPM atau auto-unlock. Metadata/pemilihan tools dan hasil
tetap berada di indeks proof privat; jangan menjalankan ulang setelah sesi
berganti bila source/dependensinya sama.

Kontrak upstream yang dipakai adalah [ukify262](https://www.freedesktop.org/software/systemd/man/262/ukify.html)
untuk signature fase initrd dan [cryptenroll262](https://www.freedesktop.org/software/systemd/man/262/systemd-cryptenroll.html)
untuk kebijakan public-key PCR dan penggantian slot. Native cryptenroll menyelesaikan
enrollment sebelum wipe dan mengecualikan slot yang baru dienroll; consumer
memverifikasi token akhir serta slot recovery setelah operasi. Format token
mengikuti [source systemd262](https://github.com/systemd/systemd/blob/v262/src/shared/tpm2-util.c).
