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

PEKERJAAN BERIKUTNYA / TERUSKAN SAMPAI15
Operator kini meminta lanjut berurutan sampai15. Kabarkan setiap pekerjaan selesai
melalui commentary lalu teruskan pekerjaan berikutnya; tidak perlu turn/izin baru.
Jika input/keputusan konkret belum ada, tanyakan pada consuming boundary dan
teruskan pekerjaan independen. Jangan menandai dependensi gagal sebagai PASS.

Pekerjaan1–7 CLOSED,7/15 checklist utama≈47%, bukan estimasi usaha/waktu.
Terbaru blueprint Issue130/PR131 merge9a060b7, sourceac8beab; private Issue15/PR16
merge8ee1106 di main, pinac8beabb090084fc8d816845998e1e31897a4eac.
CI155 installer +41 privat PASS. Langkah7 native network/time/storage/ACPI/radio
policy/user audio apply/reuse/rollback PASS pada target disposable frank2401:2402.
DNS berfungsi tanpa restart NM, NTP synchronized, zram/TRIM/ACPI aktif, PipeWire
graph native tersedia; Bluetooth radio tidak diaktifkan. Rollback konfigurasi dan
enablement awal terbukti. Root scoped API dan observer user manager adalah fixture,
bukan acceptance panduan penuh; source journal fondasi lama tidak dipalsukan.
Lihat checkpoint untuk SHA lengkap, proof path, cakupan dan batas. VM/helpers
pekerjaan7 dihentikan; bukti paket/boot/file/fitur accepted dipakai ulang.

Sekarang pekerjaan8: pemulihan Vaultwarden dari Asyraf2003/vault ditambah input
pembuka/bootstrap di Asyraf2003/arch-credentials. Baca owner existing serta lokasi,
akses archive dan input minimum tanpa mencetak rahasia. Jangan menjalankan bootstrap
pada vault server aktif. Bukti archive/SQLite, service/client/backup dan panduan
harus dipisah; fixture bukan penerimaan data nyata. Bila input riil diperlukan,
pandu pengisian lokal dalam repo privat. Bukan Bitwarden cloud sebagai sumber tunggal.
Sesudah8 tutup satu per satu9–15 sesuai dependencies docs35; pekerjaan11 mempunyai
beberapa owner terpisah. Jangan memulai semuanya sekaligus atau mengulang accepted
proof tanpa perubahan source/dependency yang relevan. Pekerjaan14 harus mengikat
transisi pending handoff→canonical profile dan receipt payload; pekerjaan6 belum
membuktikan integrasi akhir itu. Final acceptance15 tetap hanya dari README privat.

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
