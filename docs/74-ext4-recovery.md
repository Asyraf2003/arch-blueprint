# Recovery ext4: CURRENT dan PREVIOUS-GREEN

Owner tetap pacman, Git dan mekanisme boot native. Tidak ada snapshot filesystem,
penggantian filesystem, bootloader, LUKS, Secure Boot atau partisi.

## Manifest

Jalankan dari checkout Blueprint yang dipilih:

```sh
python3 desired/host/zenbook/recovery/generations.py capture
python3 desired/host/zenbook/recovery/generations.py status
```

State lokal berada di `${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/recovery/`:
direktori 0700, `state.json` 0600, lock proses dan penggantian file atomik.
Hanya dua slot aktif disimpan dalam file itu:

- `CURRENT`: observasi terbaru, belum otomatis GREEN.
- `PREVIOUS-GREEN`: CURRENT sebelumnya yang telah ditandai GREEN dengan bukti.

Capture pertama belum mempunyai PREVIOUS-GREEN. Capture ulang tanpa perubahan
tidak mengganti generasi. Update berulang yang belum diuji mengganti CURRENT
saja; satu-satunya GREEN tetap dipertahankan. Ketika CURRENT yang baru sudah
GREEN, capture perubahan berikutnya baru boleh menggantikan GREEN yang lama.

Manifest mencatat semua versi paket terpasang, alasan explicit/dependency,
kelas native/foreign dan nama foreign yang termasuk AUR intent. `pacman -Qm`
bukan bukti asal AUR; paket lokal/foreign lain tetap `foreign-unclassified`.
Commit dan tree `desired/` mengidentifikasi konfigurasi canonical yang dapat
diambil melalui Git. Ini tidak mengarsipkan perubahan live yang belum dipromosikan,
database aplikasi atau konfigurasi rahasia. Kernel berjalan, filesystem root,
hash UKI/initramfs/kernel dan konfigurasi boot yang relevan dicatat tanpa
menyalin isi `/proc/cmdline`, kunci, kredensial atau header LUKS ke manifest.

File yang tidak ada dibedakan dari akses yang ditolak. Pada ESP seperti `/boot`
0700, capture mencoba probe `sudo -n` terbatas ke `_boot-files` dari source yang
sama. Probe root hanya membaca hash path boot tetap dan tidak menulis state,
mengubah izin atau konfigurasi boot. Manifest tetap ditulis sebagai user normal.
Jika sudo noninteraktif tidak tersedia, capture mempertahankan penanda
`unreadable`; GREEN ditolak sampai metadata lengkap dapat dibaca pada target.

## Menandai GREEN

`mark-green` adalah attestation operator setelah **perilaku target** terbukti:
boot yang dimaksud berhasil, fungsi penting bekerja, dan konfigurasi live sesuai
commit yang dipilih melalui verifier Blueprint yang relevan. Tes fixture tidak
menjadi bukti bahwa PC sudah boot atau konfigurasi live sudah sama dengan main.
Simpan ringkasan bukti tersebut secara privat di `green-proof.txt` dalam direktori
state di atas; jangan memasukkan secrets. Lalu:

```sh
state="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/recovery"
generation=$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["CURRENT"]["id"])' "$state/state.json")
python3 desired/host/zenbook/recovery/generations.py mark-green \
  --id "$generation" --proof "$state/green-proof.txt"
```

Perintah menolak state yang berubah sejak capture, Git kotor, filesystem selain
ext4 serta bukti boot yang tidak terbaca, symlink atau tipe file tidak didukung.
Isi proof tidak dicetak/disalin; hanya
path dan hash disimpan lokal. Tidak ada verifier otomatis yang menggantikan
penilaian perilaku operator. Jika bukti belum ada, biarkan CURRENT belum GREEN.

## Rencana paket lama

```sh
state="${XDG_STATE_HOME:-$HOME/.local/state}/arch-blueprint/recovery"
python3 desired/host/zenbook/recovery/generations.py plan \
  --slot PREVIOUS-GREEN --cache /var/cache/pacman/pkg --cache "$HOME/.cache/yay" \
  --output "$state/plan.json"
```

`plan` hanya membaca metadata arsip dengan pacman dan menghitung SHA256. Tidak
ada instalasi, penghapusan paket, download atau restore boot. Exit 3 berarti
arsip versi yang diperlukan atau commit Git belum tersedia. JSON privat memuat
arsip exact-version yang ditemukan, yang hilang, dan paket tambahan yang hanya
dilaporkan. Nama file arsip saja tidak dipercaya. `--fresh` mewajibkan arsip
**semua** paket, termasuk yang saat ini sudah terpasang; tanpa opsi itu hanya
selisih terhadap sistem yang sedang berjalan yang direncanakan. Untuk CURRENT,
gunakan `--slot CURRENT` secara eksplisit.

Arsip resmi versi lama dapat dicari secara manual di
[Arch Linux Archive](https://archive.archlinux.org/packages/); ketersediaan tiap
versi harus diperiksa. AUR memerlukan arsip hasil build yang dipertahankan atau
PKGBUILD/source revisi lama yang ditinjau dan masih dapat dibangun. Versi terkini
dari yay/AUR bukan pengganti versi dalam manifest. Jangan mematikan pemeriksaan
signature pacman pada recovery nyata.

Setelah rencana lengkap, tinjau semua paket bersama dependensinya. Recovery nyata
menggunakan transaksi native [pacman -U](https://man.archlinux.org/man/pacman.8.en)
dengan argv arsip dalam plan dan pemeriksaan ulang hash. Jangan memakai
`--nodeps`, `--overwrite`, `--noconfirm` atau menghapus paket tambahan secara
otomatis. Kernel, hooks dan initramfs dapat menulis boot; transaksi yang menyentuh
batas itu memerlukan persetujuan boot terpisah. Tidak disediakan auto-apply.
Pilih commit konfigurasi dengan worktree terpisah, lalu gunakan materializer
Blueprint yang relevan beserta rollback-nya; jangan reset checkout aktif.

## Gagal boot atau tanpa jaringan

1. Coba entry kernel/LTS/original yang memang masih tersedia melalui firmware
   atau menu boot yang ada. Jangan menganggap entry itu pasti sudah diuji.
   Password recovery LUKS tetap jalur resmi bila TPM gagal.
2. Jika perlu, boot media Arch yang sudah disiapkan. Identifikasi ESP/root yang
   benar dan buka/mount target secara manual; jangan format, repartisi, mengganti
   mapper atau menyalin identitas disk dari mesin lain. Jalankan rencana dalam
   konteks target yang benar, bukan database paket ISO. `arch-chroot` memerlukan
   mount yang benar; opsi `--root` pada tes di bawah bukan panduan mounted-guest.
3. Sebelum insiden, simpan salinan manifest, ringkasan proof, Git bundle yang
   memuat commit kedua slot, paket/signature yang diperlukan dan media boot pada
   storage independen. Gunakan `git bundle verify` serta clone/checkout percobaan
   dari bundle untuk membuktikan konfigurasi tersedia tanpa GitHub. Salin arsip
   paket yang dipilih plan ke kit itu dan buat ulang plan dengan `--cache` ke kit.
   Manifest di disk root yang rusak saja tidak cukup. Private inputs tetap
   memakai owner recovery masing-masing; manifest tidak memulihkan secrets.
4. Tanpa jaringan, recovery hanya mungkin untuk artefak yang benar-benar ada di
   kit. Missing archive, revisi Git yang tidak ada, media boot yang belum tersedia
   atau kunci yang tidak dapat dibuka adalah blocker nyata, bukan alasan untuk
   mengklaim offline restore berhasil. Boot/security tidak diubah otomatis.

## Integrasi update pc dan bukti

`update-pc` memakai `capture --before-update`: GREEN yang terakhir diamankan ke
PREVIOUS-GREEN dan CURRENT ditandai belum terverifikasi **sebelum** transaksi yay,
termasuk saat fingerprint belum berubah. Ini menjaga GREEN ketika listrik mati
atau SIGKILL melewati EXIT trap. Setelah interupsi fatal, jalankan capture manual
untuk mencatat keadaan paket terbaru. EXIT trap biasa menangkap lagi
setelah sukses/gagal, termasuk transaksi parsial. Gagal capture awal menghentikan
transaksi; gagal capture akhir menghasilkan status gagal. Tidak ada promosi GREEN
otomatis. Cache paket kini dipertahankan seluruhnya tanpa pruning otomatis;
dua generasi aktif membatasi manifest, bukan menghapus arsip versi lama.

```sh
python3 tests/test-recovery-generations.py
python3 tests/test-update-pc-worktree.py
```

Fixture memakai paket sintetis 1.0 → 2.0 → 1.0 dengan pacman/libalpm asli,
fakeroot, root/database/config/cache/hook/log terisolasi tanpa repository jaringan.
Restore konfigurasi berasal dari commit Git yang dipilih, menjaga checkout yang
lebih baru. Signature hanya dinonaktifkan untuk paket sintetis fixture. Tes ini
tidak memulihkan paket PC, meregenerasi boot atau membuktikan fresh boot nyata.
