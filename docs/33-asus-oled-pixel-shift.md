# ASUS UM3406GA Pixel Shift: bukti dan pilot Openbox

Tanggal analisis: 26 Oktober 2026. Fokusnya pergeseran piksel saat digunakan.
Pengaturan idle/display-off tetap dimiliki `bat` dan mode harian/kerja `pc`.

Startup15November membuktikan properti EDID tidak tersedia melalui RandR, walau
CRTC/transform/filter lengkap dan kernel DRM menyediakan EDID panel yang valid.
Helper membaca identitas kernel saat properti RandR itu absen: tepat satu
konektor internal connected, nama sesuai output, header/jumlah blok/checksum
EDID valid. Identitasnya harus tetap cocok dengan proof panel; EDID cached atau
transform tebakan tidak dipakai. Properti RandR yang ada tetapi rusak tetap
ditolak. Jalur ini hanya membaca metadata, tanpa modeset atau perubahan timeout.
Lihat [properti EDID DRM upstream](https://www.kernel.org/doc/html/v6.18/gpu/drm-kms.html).

## Sumber data asli

Capture dipertahankan di repository `Asyraf2003/pc`, direktori
`pc/zenbook-um3406ga/`:

- `windows-oled-care-evidence-2026-09-26.md`: pengamatan UI, proses, signature,
  batas interpretasi dan pointer ke data mentah.
- `raw/oled-care-2026-09-26/AsusOLEDShifter.exe`: helper native x86-64 versi
  **1.0.21.0**, dipanggil MyASUS 4.0.77.0 dengan `-EnableShifter`.
- `raw/oled-care-2026-09-26/config.ini`: `RunningState=true`, `ShiftInterval=200`.
- `SHIFTER-METADATA.txt`, `SHIFTER-SIGNATURE.txt`, `PROVENANCE.txt` dan
  `SHA256SUMS.txt`: provenance capture, signature ASUS yang diamati di Windows.
- `asusoledcare.inf` dan `OLED Care Screensaver.scr`: jalur **Pixel Refresh**,
  terpisah dari helper **Pixel Shift**.

Binary yang dianalisis memiliki SHA-256
`017ecf78ea961946df4c90c12a3f2a28ae8c714c1e0454f8175823e1e09efb60`,
sama dengan checksum capture. Binary OEM hanya dibaca dari clone terpisah;
tidak dijalankan lewat Wine, disalin ke Blueprint atau didistribusikan ulang.

Checksum `config.ini` dalam working tree berbeda karena normalisasi newline
Git: LF menghasilkan `f2b5144126685c294e9f80b42ed2ee83abcdd4a667a134d73cf16b9136ee8071`;
konversi kembali ke CRLF menghasilkan checksum capture
`4a7a8bd08c983dc7a8d41e82d43a214a5a0ef4cc1d081337fbb0366e56678e11`.
Nilai INI tetap sama. Berkas capture tidak diubah selama analisis.

## Temuan baru dari instruksi binary

Alamat berikut adalah **RVA**, bukan posisi byte berkas. Image base binary
adalah `0x140000000`. Deductions hanya berlaku untuk hash/version di atas.

| Batas yang dulu belum diketahui | Bukti instruksi | Kesimpulan terbatas |
|---|---|---|
| Satuan `ShiftInterval` | RVA `0xdaed` memuat key INI, `0xdafb` memanggil `GetPrivateProfileIntW`, `0xdb07` menyimpan hasil di member `+0x250` | Nilai konfigurasi diteruskan ke member interval |
| Timer desktop | `0xddb1`: member `+0x250 × 0x3e8`; `0xddc8`: import `SetTimer` | `200 × 1000 = 200000 ms`, yaitu **200 detik** pada jalur ini |
| Timer FSE | `0xd8a7`: member yang sama ×1000; `0xd8bf`: `WaitForMultipleObjects` | Jalur move FSE juga memakai interval dalam detik |
| Default internal | `0xbd09` mengisi member interval dengan `0xc8` | Default binary juga **200 detik** |
| Radius wallpaper/ikon | `0xbd43` dan `0xbd71` mengisi member radius `+0x2a0` dan `+0x2c8` dengan 1; generator di `0x11b90` dan `0x11cb0` | Radius awal kedua jalur **1 piksel** |
| Offset FSE | `0xd54c` menunjuk tabel RVA `0x56f60`; `0xd779` membaca pasangan int32; `0xd841` memanggil `SetWindowPos` | Tabel berisi sembilan pasangan offset di bawah |

Tabel posisi FSE yang diekstrak langsung:

```text
(0,0), (1,0), (1,1), (0,1), (-1,1),
(-1,0), (-1,-1), (0,-1), (1,-1)
```

Jalur wallpaper menyusun posisi spiral; jalur ikon menggunakan perubahan
antarposisi dan pembalikan arah. Jangan menganggap tabel FSE adalah seluruh
algoritma desktop Windows. Ada pemeriksaan gaming fullscreen, allowlist,
pemilihan monitor serta stop/restart timer saat suspend/resume.

Allowlist constructor memuat pasangan kelas/identitas `explorer.exe`,
`ApplicationFrameWindow`, Xbox/GamingApp dan ArmouryCrateSE. Jalur desktop
melakukan `ShiftWallPaper` dan `ShiftDesktopIcon`. Ini **tidak membuktikan**
setiap window aplikasi biasa ikut bergeser atau seluruh scanout panel digeser.

Script berikut memeriksa hash binary, key INI, import target instruksi,
perkalian interval dan tabel offset secara read-only:

```bash
python3 scripts/analyze-asus-oled-shifter.py \
  ../arch/pc/pc/zenbook-um3406ga/raw/oled-care-2026-09-26/AsusOLEDShifter.exe \
  --config ../arch/pc/pc/zenbook-um3406ga/raw/oled-care-2026-09-26/config.ini
```

Ini menutup GAP **analisis statis** interval/radius. Trace runtime Windows,
proteksi firmware/panel mandiri, efektivitas pengurangan burn-in, umur layar,
dan kompensasi panel tetap belum dibuktikan.

## Penerapan Openbox / Arch

ASUS mendeskripsikan Pixel Shift sebagai gerakan sangat kecil yang nyaris
tidak terlihat dan tidak mengganggu pemakaian. Angka interval/radius tidak
tercantum di FAQ umum; **200detik/±1px/tabel sembilan posisi** di sini berasal
dari capture dan analisis statis yang dipin di atas, bukan asumsi semua model.
Operator meminta memakai acuan ASUS dan mengoptimalkan adapter Arch tanpa
mengembalikan pilihan teknis rutin kepadanya. Setelah jalur Picom halus,
operator meminta interval60/100detik; interval aktif dipilih **60detik** sesuai
permintaan awal. Interval capture OEM tetap200detik, tidak diubah sebagai bukti.

Cakupan tetap seluruh eDP-1, sesuai pilihan operator. Helper OEM yang diamati
menarget wallpaper/ikon dan jendela tertentu; seluruh hasil komposisi adalah
perbedaan adapter Linux yang eksplisit. Tidak ada executable OEM yang dijalankan
atau disalin ke instalasi. Tidak ada klaim firmware kompensasi atau penurunan
burn-in yang terukur.

### Penyebab kedip dan jalur final

Versi awal `xrandr --transform` mematikan CRTC ketika batas transform berubah.
Upstream `apply()`/`crtc_disable()` dan dry-run host memperlihatkan tahap itu.
Percobaan perbaikan melalui `XRRSetCrtcTransform`/`XRRSetCrtcConfig` langsung
mempertahankan mode77/output66 dan mencatat0 disable events, tetapi operator
**masih melihat kedip hitam** pada uji60detik. Xorg21.1.25 modesetting/glamor
pada Radeon840M tetap melewatkan transform ke penerapan mode driver. API PASS
pada kedua percobaan tersebut tidak berarti kenyamanan visual PASS.

Implementasi final memakai **API plugin resmi Picom0.1/backend2.0**, backend
XRender dengan vsync. Plugin menerjemahkan final copy dari gambar komposisi
ke back buffer, sebelum present. Wallpaper/window/pop-up ikut bergeser; layout
Openbox dan koordinat input tetap. Satu piksel tepi dapat hitam dan cursor
hardware dapat berbeda maksimal satu piksel dari target visual. Tidak ada
mode, resolusi, refresh, gamma/CTM, brightness atau idle write.

State request privat berisi serial + offset. Plugin menerima hanya offset
-1..1, file biasa milik UID yang sama dan mode privat, lalu menulis ack atomik
berisi PID/serial/offset setelah present berhasil. Worker memerlukan kecocokan
ketiganya. Source proof mengikat byte helper **dan plugin hasil build**.
Picom dijalankan sebagai anak unit OLED, tidak memakai/menimpa config pengguna;
compositor yang sudah aktif ditolak. Full-damage rendering dipilih untuk
menjaga copy/background konsisten; ada biaya CPU/GPU/memori compositor.

Cadence aktif mengikuti60detik pilihan operator. DPMS-Off dilewatkan tanpa membangunkan output;
langkah tertinggal setelah suspend tidak diputar ulang. Perubahan panel,
topologi atau transform pengguna diperiksa sebelum langkah berikutnya dan
menghentikan worker. Recovery hanya mengakhiri PID Picom dengan UID,
start-token dan command plugin yang cocok, lalu XComposite menampilkan desktop
asli. Ia tidak menebak ulang mode layar atau menimpa transform pihak lain.
Kedua unit menggunakan `KillMode=mixed` dan `ExecStopPost` recovery.

### Permanen dan rekonstruksi

Lihat [pemasangan dan kontrol](../desired/host/zenbook/oled/README.md).
Host reconcile memasang lima aset dan blok Openbox setelah import lingkungan,
di luar controller mode PC AI/default. Sebelum X11 siap, aktivasi menunggu
startx. Source/panel proof yang tidak cocok menjalankan probe otomatis terlebih
dahulu. Startup/reconstruct yang sama mempertahankan worker valid. `oled off`
hanya berhenti untuk sesi ini; intent normal aktif lagi pada startx berikutnya.

Installer membangun plugin dari source kanonis/header API Picom yang terpasang,
memverifikasi hash/mode/ownership, meng-upgrade receipt empat-file sebelumnya,
dan rollback seluruh target bila copy/receipt gagal. Binary build tidak masuk
Git. `include/types.h` dipertahankan persis dari Picom v13 commit
`d87a5ba3af7a9ee3c4e040ee29b2dea7e9e46317` dengan notice MPL-2.0; paket Arch13-2
menyediakan api.h/backend.h tetapi tidak types.h. Baseline sudah memuat
base-devel/Picom; xorg-xrandr dinyatakan eksplisit untuk pembacaan status.

### Laporan pengujian

Pembaruan interval operator: **60detik**, helper/plugin proof baru dan native
sembilan posisi otomatis PASS. OLED52 dan CLI21 dijalankan ulang:73 tes PASS.
Plugin renderer tetap byte-identik; proof piksel sebelumnya dipakai ulang.
Interval render nyata **60.05943detik**, frame1920×1200 tetap,
source SHA256 `8444156dbd27b28e643ee890b0f2ba21f16fd1c5ef2ac6a183e9179ef0e519fa`.
Bukti: `~/.local/state/arch-blueprint/oled-shift/native-cadence-60.json`.
Data capture OEM dan hasil200detik sebelumnya tetap disimpan sebagai histori.

Pada27Oktober2026, OLED52 dan CLI21 tes lokal PASS; suite OEM5, bat10 dan
guest37 yang source-nya tidak berubah memakai proof sebelumnya. Ditambah satu
uji render terisolasi yang lulus = **126 pemeriksaan berlaku**;74 di antaranya
dijalankan pada revisi rendering final,52 memakai provider tiruan. Angka ini
tidak menyamakan fixture dengan proof panel fisik.

| Proof | Hasil dan batas |
|---|---|
| Provider52 | Cadence60s pilihan operator, sembilan posisi tanpa akumulasi, DPMS/suspend, proof/source/plugin, singleton, kedua mode PC, PID reuse/exec, drift/rollback/receipt upgrade, startup idempotent |
| CLI21 | Regresi CLI/help dan mode executable; provider tiruan |
| Render Xvfb | Wallpaper berpola + window;64000piksel dibandingkan pada setiap9posisi;0 mismatch di seluruh posisi; D-Bus privat dan display terpisah |
| Native prototipe Picom |9 present/restore,0 perubahan event RandR; operator mengonfirmasi **tidak ada kedip hitam** |
| Bundle final |5/5 aset dan blok Openbox terverifikasi; source/plugin proof baru, production60s aktif; API acknowledgment bukan pengukuran degradasi panel |

Hasil interval200s sebelumnya dan crash/restart disimpan pada
`~/.local/state/arch-blueprint/oled-shift/native-render-permanent.json` dan
checkpoint aktif di `CURRENT_STATE.md`: interval nyata **200,08095detik**,
offset(1,0), frame1920×1200 dan0 event perubahan RandR. Startup/reconstruct
berulang menjaga PID; exact Openbox block PASS. SIGKILL controller memulihkan
desktop lalu restart otomatis menghasilkan controller/Picom baru dengan
offset(0,0). Kedua proses tidak dimiliki controller PC AI. Picom RSS8964KiB
pada pengamatan ini; ini tidak mengukur konsumsi GPU atau benchmark idle.
Backup sebelum pemasangan dirujuk oleh
`/tmp/blueprint-oled-analysis/render-backup-path.txt`. Regresi RandR dan hasil
visual yang menolaknya tetap dicatat; tidak dipromosikan menjadi PASS final.
Reboot/resume fisik penuh tidak dipaksa. Umur panel/burn-in belum diukur.

## Referensi primer

- [ASUS MyASUS Device Settings](https://www.asus.com/support/faq/1045651/):
  Pixel Shift nyaris tidak terlihat; Pixel Refresh, Target Mode dan DC Dimming
  adalah fitur berbeda, dengan dukungan menurut model.
- [ASUS screen maintenance](https://www.asus.com/support/faq/1044809/).
- [X.Org xrandr source](https://gitlab.freedesktop.org/xorg/app/xrandr/-/blob/master/xrandr.c):
  `apply()`/`crtc_disable()`.
- [Xorg21.1.25 modesetting](https://gitlab.freedesktop.org/xorg/xserver/-/blob/xorg-server-21.1.25/hw/xfree86/drivers/modesetting/drmmode_display.c):
  `drmmode_set_mode_major()`.
- [Picom v13 backend API](https://github.com/yshui/picom/blob/d87a5ba3af7a9ee3c4e040ee29b2dea7e9e46317/include/picom/backend.h),
  [plugin API](https://github.com/yshui/picom/blob/d87a5ba3af7a9ee3c4e040ee29b2dea7e9e46317/include/picom/api.h),
  [types header/MPL-2.0](https://github.com/yshui/picom/blob/d87a5ba3af7a9ee3c4e040ee29b2dea7e9e46317/include/picom/types.h),
  [manual](https://picom.app/).
- [Microsoft SetTimer](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-settimer)
  dan [WaitForMultipleObjects](https://learn.microsoft.com/en-us/windows/win32/api/synchapi/nf-synchapi-waitformultipleobjects):
  satuan milidetik pada jalur timer yang diaudit.
