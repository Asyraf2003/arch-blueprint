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
- Eksekusi SATU pekerjaan terfokus, pertahankan GREEN. Tidak perlu izin tiap
  perintah rutin yang sudah berada dalam lingkup. Gunakan Issue/commit/PR dan
  main untuk hasil terfokus yang selesai; jangan merge stack fitur tak terkait.

SUDAH SELESAI: PEKERJAAN1
Repo PRIVATE Asyraf2003/arch-credentials dibuat; checkout lokal
/home/asyraf/projects/arch-credentials, clean main. Issue1/PR2 merged;14tes
input baru dan CI PASS. README, peta sumber, template input dan ./start ada.
./start input adalah input lokal operator; ./start check melaporkan kelengkapan.
./start run masih menolak deploy: installer belum disambungkan. Tidak ada nilai
input riil diimpor, vault dibuka atau perubahan sistem live. SHA/bukti lengkap
ada di checkpoint. Repo vault existing tidak diubah.

GitHub API melalui direct curl dengan auth gh existing sudah berhasil dan owner
terverifikasi. Transport gh/Git sendiri gagal DNS pada lingkungan eksekusi ini;
gunakan jalur API yang terbukti, jangan meminta login/permission ulang tanpa
sebab. Temporary auth config jangan dicetak dan hapus setelah dipakai.

PEKERJAAN BERIKUTNYA:2
Pilih dan sambungkan SATU installer existing ke private entrypoint. Kandidat:
- feat/one-command-clean-installer, install + scripts/installer;
- feat/zenbook-reconstruction-installer, install.sh + installer.
Analisis ownership/gap awal sudah tersimpan di docs35. Bandingkan delta yang
menentukan pilihan, jangan memetakan ulang semuanya atau membuat installer3.
Jangan jalankan installer pada workstation acuan. Jangan membuka username,
package, model AI, helpme, Copilot atau VPN sebagai banyak pekerjaan paralel.
Input riil yang belum tersedia tidak memblokir pemilihan source installer.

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
