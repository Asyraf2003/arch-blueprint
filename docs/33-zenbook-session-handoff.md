# Handoff — Arch Frankenstein

Diperbarui21Oktober2026. Status operasional utama tetap CURRENT_STATE.md.

```text
Lanjutkan /home/asyraf/projects/arch-blueprint-features,
branch fix/zenbook-caption-latency, repo Asyraf2003/arch-blueprint.

Baca AGENTS.md → PROJECT_DOCTRINE.md → checkpoint TERATAS CURRENT_STATE.md.
Workflow docs/35-reconstruction-workflow-review.md SUDAH DIBACA DAN DISETUJUI.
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
- Seluruh bahan pemulihan di dua repo PRIVATE: Asyraf2003/arch-credentials dan
  Asyraf2003/vault. Tidak ada kewajiban store/key/USB eksternal atau enkripsi baru.
- Vaultwarden untuk kredensial harian; repo credentials untuk panduan tunggal,
  input/token/bootstrap dan pembuka backup/akses vault/PC baru.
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

PEKERJAAN BERIKUTNYA
Pekerjaan3–6 CLOSED. Terbaru blueprint Issue128/PR129 merged ke feature stack
(source175d62c, merge4503ab0); private Issue13/PR14 merged ke main64ed8ca.
Private pin175d62c3af9e53fc6a37f759482c881b628ed0de. Checklist utama6/15=40%,
bukan estimasi usaha/waktu karena pekerjaan11 mempunyai beberapa owner terpisah.
Log eksekusi CI144 installer +39 privat PASS. Metadata check GitHub masih QUEUED
pada publikasi meskipun log selesai; merge normal memakai expected SHA berhasil,
tanpa admin/check override. Bukan klaim badge check completed. Rincian di checkpoint.
Bukti pekerjaan4/5 berikut dipakai ulang, tanpa sweep paket/boot/fitur tambahan.
Target disposable pekerjaan4 membuktikan password
root/user/guest, akun/home/UID/GID alternatif, handoff privat, UKI bertanda tangan,
SecureBoot=1/SetupMode=0, login biasa → private continue, dan enrollment TPM PCR7.
Poweroff penuh → QEMU baru dengan disk/TPM/firmware yang sama membuka disk tanpa
input passphrase; login berikutnya FOUNDATION=BOOT_CHECKS_PASS, TPM_REBOOTED PASS.
Welcome tetap PARTIAL, workstation BLOCKED. Satu timeout signature mirror pulih
melalui ./start resume yang sudah ditulis dalam panduan; ini proof fondasi yang
di-resume, bukan penerimaan end-to-end tanpa intervensi. Proof warm crash/cold ISO
resume tanpa format dari source91d82d6 dipakai ulang; lihat batas di checkpoint.

Pekerjaan5 memakai overlay disposable dari fondasi yang diterima, tanpa menulis
disk dasarnya. Semua146 native +6AUR incl yay +3recipe lokal terpasang/terperiksa,
dlib CPU dan MediaPipe vision import PASS, artefak/hash/recipe/native owner PASS,
kernel/header/DKMS/UKI/signature PASS. Semua12 fase paket PASS, tanpa reboot kernel
tambahan. Mirror timeout dan SourceForge gagal tercatat sebagai FAILED; retry
memakai ulang receipt sukses. Pamtester memakai cache arsip sumber publik dengan
checksum AUR yang sama; bukan bukti live download atau alur panduan penuh. Entry
packages menolak journal/source lama; proof memanggil fungsi paket sebagai user
normal dari source bersih tanpa memalsukan journal7b. Welcome tetap PARTIAL dan
workstation BLOCKED. Lihat cakupan fixture dan proof path di checkpoint.

Pekerjaan6 membuktikan53 file native di root/home kosong dan akun alternatif
frank2401:2402. Absent→create, exact byte/mode/owner→reuse, drift→preserve/refuse.
Receipt memakai hasil rendered; ds0755 dan secure-launch0711 di .local/bin,
CLI lain di bin. Handoff privat/PAM/Howdy dan state layanan tidak berubah.
Rollback native/skeleton, overlay refusal, partial write serta SIGKILL recovery
PASS; staging tercatat dibersihkan sesuai inode. Reapply exact menjaga inode dan
journal rollback. Entry files menolak source journal fondasi lama tanpa menulis
ulang journal; proof scoped phase/worker bukan alur panduan penuh. Lihat batas dan
lokasi bukti di checkpoint. VM/helpers pekerjaan6 sudah dihentikan; disk dan bukti
tersimpan. Jangan ulang proof file/paket/boot/fitur accepted tanpa sebab baru.

Berikutnya pekerjaan7 SAJA: lengkapi layanan native dasar pada target disposable.
Network/time/DNS, storage/power/maintenance dan PipeWire/WirePlumber mengikuti owner
serta kebijakan accepted. Jangan enable template/static unit membabi buta, reset
network/container lain, atau mencampur mode PC dengan ordinary services. Pemulihan
mencatat konfigurasi/drop-in dan enablement milik pekerjaan tersebut. Bukan job
Vault/SSH/asset/PAM/provider/sesi sekaligus, dan belum perlu input rahasia riil.
Pekerjaan14 harus mengikat transisi pending handoff→canonical profile dan receipt
payload; pekerjaan6 belum membuktikan transisi integrasi akhir itu. Panduan tunggal
privat/final acceptance tetap menjadi pekerjaan15 setelah dependensi tersambung.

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
