# Checklist fitur Zenbook UM3406GA

Issue utama: [#27](https://github.com/Asyraf2003/arch-blueprint/issues/27). Wallpaper: [PR #28](https://github.com/Asyraf2003/arch-blueprint/pull/28). Keyboard manual: [Issue #29](https://github.com/Asyraf2003/arch-blueprint/issues/29).

## Cara kerja yang disepakati

- Sebelum mengimplementasikan fitur baru, jelaskan fungsinya dan tanyakan CLI/perilaku yang diinginkan operator. Nama, on/off/start/preset dan arti tiap perintah ditentukan operator; jangan membuat keputusan UX itu sendiri.
- Satu fitur diimplementasikan dalam satu iterasi yang bisa diuji.
- Sesudah implementasi, berikan langkah uji A/B/C dan tunggu hasil operator.
- Sambil menunggu, analisis fitur independen berikutnya boleh berjalan.
- Bila gagal, kembali ke fitur yang gagal dan perbaiki sebelum melanjutkan implementasi.
- GREEN memerlukan proof sesuai risiko, termasuk konfirmasi operator untuk perilaku visual/audio.
- Tambahkan fitur ke bagian paling bawah `helpme` hanya sesudah operator mengonfirmasi berhasil. Jangan hapus atau ubah bagian lama.
- Semua perubahan blueprint dicatat melalui Issue, branch, commit/push dan PR di `Asyraf2003/arch-blueprint`. Jangan merge otomatis.
- CLI pengguna berada di `~/bin`. Konfigurasi sistem tetap memakai lokasi native Linux. Jangan membuat framework atau service bila primitive yang ada cukup.
- Existing GREEN dan seluruh semantik `bat`, `vol`, `mic`, `light`, `wifi`, `bt`, serta CLI lain tetap kontrak.
- Jika interface/backend tidak ada, laporkan `UNAVAILABLE` beserta sebab dan exit nonzero. Jangan menganggap command sukses sebagai proof perilaku.
- Pisahkan hardware tersedia, pemrosesan CPU/GPU, dan workload yang benar-benar terbukti memakai NPU.

Keputusan wallpaper terbaru: cukup `wp on` dan `wp off`, tanpa subcommand status atau preset kedua. Tanpa argumen menampilkan petunjuk. Gambar gunung tampil utuh tanpa crop; ruang sisa hitam. Media dipindahkan dari Downloads ke `~/bin/.wp/`. Sesudah operator menyatakan berhasil, kebijakan startup diperjelas: **setiap startx otomatis wp on**. Off berlaku untuk sesi berjalan, bukan preferensi yang bertahan melewati startx.

## Sumber dan batas bukti

- `Asyraf2003/pc`, commit `6afe0e2`, direktori [pc/zenbook-um3406ga](https://github.com/Asyraf2003/pc/tree/main/pc/zenbook-um3406ga): capability map, capability/feature-stack/OEM captures 25 September 2026, audio/touchpad, post-service, OLED Care 26 September, raw OLED dan kedua ICC.
- `PROJECT_DOCTRINE.md`, `AGENTS.md`, `CURRENT_STATE.md`, desired payload, `~/bin`, dan konfigurasi Openbox aktual.
- Matriks `docs/26-hardware-feature-parity.md` di branch `feat/zenbook-reconstruction-installer` adalah referensi historis. Bukti main terbaru dan live yang relevan lebih tinggi.
- Main lokal saat pemetaan: `f69179c` (13 Oktober); remote main melalui konektor: `3457974`. Commit screenshot lokal tidak termasuk scope wallpaper.
- Status hardware yang sudah tersimpan tidak ditemukan ulang tanpa alasan. Sesi eksekusi ini tidak dapat membuka X11 `:0` dan tidak melihat device nodes kamera/DRM/accel, meskipun sysfs dan checkpoint hardware tersedia. Jangan menafsirkan namespace ini sebagai hardware tidak ada.
- Nilai idle aktual `~/.config/arch-blueprint/power-idle.conf`: display-off 10 menit, suspend 30 menit. Angka 3/10 dalam checkpoint adalah default/proof sebelumnya, bukan alasan mereset preferensi aktual.
- Threshold terbaca 100%, platform profile balanced, kernel `7.2.9-arch1-1` saat pemetaan. Setter `bat` tidak dengan sendirinya membuktikan replay threshold/profile setelah reboot.
- Raw OLED menyimpan `ShiftInterval=200`; satuan, urutan offset dan perilaku runtime belum terbukti. Jangan mengeklaim interval 200 detik/ms.
- ICC `UM3406GA_1002_834C420D_CMDEF.icm` dan `ASUS_DisplayP3.icm` cocok dengan identitas panel tersimpan. Tag P3 memuat `MHC2`; pemeriksaan tidak menemukan `vcgt`. File profil saja tidak membuktikan gamut clamp desktop atau Splendid.
- UMA live tersedia di `card1/device/uma`: indeks 0=512 MB, 1=1 GB, 2=2 GB, 3=4 GB, 4=6 GB; current=0 dan VRAM=536870912 byte. Kernel mendokumentasikan perubahan berlaku pada boot berikutnya. Belum ada write.
- Beberapa bagian capture Windows berisi error pencarian service/task. Tidak adanya hasil pada bagian error tidak membuktikan fitur tidak ada.

## Matriks lengkap

Status: **G** sudah bekerja dengan proof tersimpan; **H** hardware/interface tersedia, fitur belum diterapkan; **U** bisa dibuat di userspace; **V** butuh verifikasi yang menentukan keputusan; **X** belum ada padanan aman pada stack ini; **N** tidak relevan. Status gabungan berarti cakupan proof berbeda. Prioritas 1=awal, 2=berikut, 3=sesuai kebutuhan, —=pertahankan/tidak dibuat.

| FITUR WINDOWS | BUKTI WINDOWS | KONDISI ARCH | MEKANISME LINUX | CLI USULAN | GAP | RISIKO | PRIORITAS |
|---|---|---|---|---|---|---|---|
| Battery Care | UI limit 80% | G threshold dan bat | BAT0 charge_control_end_threshold | bat desk/mobile/full/40..100 existing | Replay boot belum terbukti dari setter | Rendah | — |
| Instant Full-Charge 24 jam | UI kembali ke Care setelah 24 jam | U | Threshold + deadline/timer persisten | bat full24 on/off | Reboot, waktu habis saat mati, cancel, care target | Sedang | 2 |
| Fan/power profile | Whisper/Standard/Performance | G quiet/balanced/performance | platform_profile | bat 1/2/3 existing | Tidak membuktikan kurva manual/sync EPP | Rendah | — |
| AMD EPP | Windows power policy, AMD PMF | H amd-pstate-epp | cpufreq EPP | epp on/off/1..3 | Koordinasi profile, restore dan replay | Sedang | 2 |
| Idle display/suspend | Windows power settings | G owner bat; actual 10/30 | DPMS/xprintidle/systemctl | Sintaks titik bat existing | Behavioral wait dan resume | Sedang | — |
| Sleep Assistant | Modern Standby ke hibernate | V s2idle exposed | Pengukuran drain; suspend-then-hibernate bila perlu | sleepp on/off | Drain, swap/resume, recovery boot | Tinggi | 3 |
| GPU memory allocation | UI alokasi shared GPU diamati | H UMA carveout tersedia | amdgpu uma/carveout | gpu mem 1..5/off | Write tertunda sampai reboot, restore baseline | Tinggi | 3 |
| AMD NPU | 1022:17f0, VitisAI, Studio Effects | H amdxdna/accel exposed | Runtime/model XDNA yang cocok | npu bila ada workload | Hasil benar + bukti accelerator dipakai | Sedang–tinggi | 3 |
| Brightness | Kontrol Windows | G light/OSD | brightnessctl amdgpu_bl1 | light existing | Persen driver bukan nits/flicker | Rendah | — |
| OLED display-off | OLED Care | G DPMS baseline | Owner bat existing | bat existing | Proof sesi aktual | Rendah | — |
| Pixel Shift | Signed helper/timer/window APIs; raw config | V native interface tidak ditemukan | Belum dipilih | UNAVAILABLE sementara | Cadence, offset, exclusions, resume | Sedang | 3 |
| Pixel Refresh | UI >30 menit; SCR/INF | X padanan aman belum terbukti | Pertahankan DPMS | UNAVAILABLE | Screensaver bukan proof kompensasi panel | Sedang | — |
| Flicker-Free Dimming | Slider MyASUS tersendiri | X | Brightness/gamma bukan proof ekuivalen | UNAVAILABLE | Interface dan pengukuran panel | Sedang | — |
| Color gamut | Selector + ICC tersimpan | V | ICC-aware apps/pipeline warna | warna 1..N | ICC bukan otomatis global gamut clamp | Sedang | 3 |
| Splendid Normal/Vivid | UI dan MyASUS_Splendid | V | Transform warna tervalidasi | warna 1/2 | Tuning ASUS belum diketahui | Sedang | 3 |
| Eye Care/manual temperature | UI diamati | U | Gamma/temperature X11 | warna mata on/off | Berbagi owner transform dengan ICC/night light | Rendah–sedang | 2 |
| E-Reading | UI grayscale | U | Shader/matrix lintas kanal | warna baca on/off | Gamma RGB sederhana tidak cukup | Sedang | 3 |
| Target Mode | Window aktif normal, area lain redup | U | Compositor/dim/overlay | layar fokus on/off | Coverage area, fokus, fullscreen | Sedang | 3 |
| HDR | Spesifikasi panel UM3406GA | X desktop Openbox/Xorg sekarang | Jalur display HDR berbeda | UNAVAILABLE pada sesi ini | Perubahan stack perlu keputusan terpisah | Tinggi | — |
| Refresh rate/resolusi | 1920x1200 60Hz capture | V eDP connected, modes ada | RandR/EDID | layar rate 60 | Active rate belum dibaca; jangan tawarkan 120Hz | Rendah–sedang | 2 |
| Night Light | Quick Settings | U | Color temperature X11 | malam on/off/1..2 | Restore dan koordinasi warna | Rendah–sedang | 2 |
| Wallpaper | Wallpaper/raw path tersimpan | G runtime dikonfirmasi operator | feh existing | wp on/off | Auto-on dikonfigurasi; observasi startx berikutnya belum dilaporkan | Rendah | 1 selesai |
| Speaker/mic dasar | ALC294, Cirrus, array mic | G playback + record/playback | PipeWire/WirePlumber/firmware | vol/mic existing | Bukan Dolby/AI PASS | Rendah | — |
| AI mic noise cancellation | MyASUS/intelliGo | U paket DSP tersedia | RNNoise/PipeWire CPU | ai mic on/off | Routing, A/B, latensi, replay | Sedang | 2 |
| AI speaker cancellation | UI MyASUS | U | DSP output CPU | ai speaker on/off | Speech/music; bukan peredam ruangan | Sedang | 3 |
| Dolby Atmos OEM | Components/XML/wrapper | X runtime Linux belum terbukti | DSP generik hanya alternatif | UNAVAILABLE | Lisensi/runtime/tuning OEM | Sedang | — |
| EQ/sound presets | Stack pemrosesan Windows | U EasyEffects/LSP/Calf tersedia | PipeWire EQ/filter | audio on/off/1..N | Preset dan proof speaker/headphone | Sedang | 2 |
| Volume enhancement | DSP Windows; mode spesifik belum pasti | U | Compressor/loudness/limiter | audio jelas on/off | Headroom/clipping; vol tetap <=100% | Sedang | 3 |
| RGB/IR camera | Dua fungsi UVC | G topologi video0/1 RGB, video2/3 IR | UVC/V4L2 | Native controls bila diperlukan | Live capture/controls sesi ini belum diuji | Rendah | — / 2 |
| Windows Hello/Howdy | Hello face device | G ownership PAM/config | Existing Howdy | howdy existing | Fresh enrollment/auth/fallback proof terpisah | Tinggi bila PAM berubah | — |
| Background blur/portrait | Studio Effects diamati | U | Model CPU/GPU + virtual camera bila perlu | ai kamera on/off/1 | Backend, routing, FPS/latensi, belum NPU | Sedang | 2 |
| Automatic framing | Studio Effects diamati | U | Face tracking/crop CPU/GPU | ai kamera 2 | Provider, jitter dan kualitas framing | Sedang | 3 |
| Eye contact | Studio Effects diamati | V | Model gaze correction belum dipilih | UNAVAILABLE sementara | Runtime, lisensi, kualitas, performa | Sedang–tinggi | 3 |
| Studio Effects paket Microsoft | Device/driver/VitisAI | X paket tidak terporting | Nilai efek satu per satu | ai menu kapabilitas | Bukan satu switch universal | Sedang | — |
| Privacy shutter | Spesifikasi ASUS | N penutup fisik manual | Tidak dapat digeser software | Info saja | Efek off bukan hardware kamera off | Rendah | — |
| Touchpad dasar | ASUP1415 Precision Touchpad | G tap/accel 0.7 CLOSED | Existing libinput/Xorg | Existing | Jangan dibuat ulang | Rendah | — |
| Touchpad toggle | MyASUS lock/unlock | H | XInput exact physical device | pad on/off | Jangan disable NumberPad virtual yang salah | Sedang | 2 |
| NumberPad | OEM filter/service/hardware | G protocol/UX/reboot CLOSED | Existing driver/custom policy | Existing corner UX | CLI toggle hanya bila interface terbukti | Sedang | — |
| Gestures | Precision Touchpad | G/V 3 jari; 4 jari/replay pending | Existing Touchégg/Openbox | gestur bila perlu | Persistence dan 4-finger proof | Rendah–sedang | 2 |
| Fn Lock | UI MyASUS | V no checked sysfs fnlock | Firmware/interface native bila ada | UNAVAILABLE sementara | Tidak memaksa ACPI | Sedang | 3 |
| Keyboard backlight manual | UI/Fn firmware | G LED 0..3, OSD | Existing LED/brightnessctl | kbd on/off/1..3 | Alias ringkas bila berguna | Rendah | 2 |
| ALS | Sensor ambient untuk keyboard | H IIO als/raw/scale | Pembacaan illuminance | Kebutuhan internal auto | Mapping lux dan ambang | Rendah | 2 |
| Auto keyboard backlight | Gelap terang + AC/baterai | U LED dan ALS tersedia | Hysteresis + manual override | kbd auto on/off | Ambang, resume, AC/baterai | Sedang | 2 |
| Keyboard timeout | UI timeout | U | Native bila ada; idle policy bila tidak | kbd timeout | Keyboard idle berbeda dari mouse idle | Sedang | 3 |
| Hotkeys/media/OSD | ASUS Optimization/OSD | G canonical bindings/watcher | Openbox/playerctl/Dunst | Existing | Tidak perlu service OEM | Rendah | — |
| Wi-Fi/6E | MT7922, tiga band | G driver/network workflow | Existing NetworkManager | wifi existing | Linux 6GHz channel/throughput belum proof | Rendah | — |
| Wi-Fi SmartConnect | Prioritas known router/hotspot | U sebagian native | NM priority/roaming | wifi smart bila perlu | Prioritas != selalu sinyal terkuat | Sedang | 3 |
| TaskFirst | Prioritas workload | U | tc/qdisc/classification | qos on/off/1..N | Bottleneck/use case dan manfaat terukur | Sedang–tinggi | 3 |
| Mobile hotspot | UI tersedia; legacy Hosted Network No | V AP/concurrency Linux | NM hotspot bila didukung | hotspot on/off | AP/uplink/concurrency/DHCP/secrets | Sedang | 3 |
| Cast/Wireless Display | Driver Windows melaporkan supported | V | Miracast userspace candidate | cast on/off | P2P/capture/encoder/receiver nyata | Sedang | 3 |
| Bluetooth | Controller tersedia | G boot daemon, radio manual OFF | Existing BlueZ/rfkill | bt existing | Jangan auto-on | Rendah | — |
| Airplane mode | Quick Settings | U | rfkill snapshot/restore | radio off/on | On mengembalikan state, bukan auto-enable BT | Sedang | 3 |
| USB4 | Host/router Windows, specs ASUS | G host/security=user | Native kernel USB-C/Thunderbolt | usb4 bila diperlukan | Dock/auth/throughput nyata | Sedang | 3 |
| External display | Project UI dan port | H HDMI/DP/eDP | RandR | layar 1..3 | Mode, hotplug, restore saat lepas | Sedang | 2 |
| File/Nearby sharing | UI; ASUS Switch | U cloud existing, peer belum | ds/rclone existing; SFTP/LAN bila perlu | ds existing, kirim opsional | Peer/auth/protokol/arah | Sedang | 3 |
| ScreenXpert window UX | Model mencantumkan app | G/U tiling/switch/desktop existing | Openbox/wmctrl | Existing shortcuts | Subfitur spesifik belum dibuktikan | Rendah | — |
| ScreenPad/Duo | Tidak terbukti pada unit | N NumberPad bukan ScreenPad | Tidak ada | Tidak dibuat | Jangan menyalin fitur model lain | — | — |
| GlideX | Model mencantumkan app | V | Provider berbagi layar sesuai peer | Belum dipilih | Android/iOS/PC, arah kontrol, audio/input | Sedang–tinggi | 3 |
| System Diagnosis | Service/task tertangkap | G/U pc-health terbatas | Existing health probes | pc-health existing | Bukan diagnosis OEM lengkap/stress test | Rendah | — / 3 |
| OEM Live Update | ASUS updater services | G/N package lifecycle Linux | Existing pacman/update pc | update pc existing | Firmware update terpisah | Tinggi untuk firmware | — |
| ASUS Switch/Recovery | Service/cantuman OEM | N Windows workflow | Existing blueprint/private recovery | Existing reconstruction | Jangan membawa service Windows | — | — |
| StoryCube | Model mencantumkan app | N/V kebutuhan AI organizer belum ada | Existing Thunar; AI hanya bila perlu | Tidak ditambah | Tidak mengasumsikan NPU dibutuhkan | Rendah–sedang | 3 |
| GPU video encode/decode | Radeon/codec extensions | V driver/OBS tersedia | Mesa/VA-API per codec | gpu video bila perlu | Workload/kualitas/accelerator proof | Sedang | 3 |
| Streaming DRM | Belum ada layanan spesifik terbukti | V browser tersedia | Provider CDM/browser | Tidak perlu wrapper | Login/lisensi/resolusi layanan | Rendah | 3 |
| Live captions | Quick Settings | U | ASR lokal + audio capture | ai teks on/off | Bahasa/model/privacy/backend | Sedang | 3 |
| Geolocation | Windows location; tanpa GPS teridentifikasi | V | Network provider bila perlu | Belum diperlukan | Bukan proof GNSS | Sedang | 3 |
| Taskbar hide/transparency | OLED Care UI | N setup tanpa taskbar Windows | Tidak perlu dibuat | Tidak ada | Evaluasi jika panel ditambah | — | — |
| Tru2Life/MUX/dGPU mode | Tidak terbukti pada unit | N | Tidak diusulkan | Tidak ada | Jangan wariskan fitur MyASUS umum | — | — |

Referensi upstream: [ASUS UM3406GA specs](https://www.asus.com/ph/laptops/for-home/zenbook/asus-zenbook-14-oled-um3406/techspec/), [ASUS Device Settings](https://www.asus.com/support/faq/1045651/), [kernel UMA](https://www.kernel.org/doc/html/latest/gpu/amdgpu/driver-misc.html#uma-carveout), [AMD EPP](https://cdn.kernel.org/doc/html/latest/admin-guide/pm/amd-pstate.html), [AMD NPU](https://docs.kernel.org/accel/amdxdna/amdnpu.html), [ICC](https://wiki.archlinux.org/title/ICC_profiles), [HDR](https://wiki.archlinux.org/title/HDR), [feh](https://man.finalrewind.org/1/feh/), [EasyEffects](https://github.com/wwmm/easyeffects), [NetworkManager](https://networkmanager.pages.freedesktop.org/NetworkManager/NetworkManager/nmcli.html), [Miracast](https://github.com/GNOME/gnome-network-displays/blob/master/README.md), [OBS virtual camera](https://obsproject.com/kb/virtual-camera-troubleshooting).

## Checklist eksekusi

- [x] Seluruh domain dipetakan dari bukti yang tersedia.
- [x] Keputusan operator: wallpaper satu gambar, on/off saja, media di bin.
- [x] WP: implementasi canonical + materialisasi CLI/media/autostart.
- [x] WP: validasi syntax, failure tanpa false success, dan replay state terisolasi.
- [x] WP A/B: operator melaporkan berhasil untuk wallpaper on/off; tampilan tanpa crop dan hitam diterima.
- [x] WP: auto-on tiap startx dimaterialisasi sebagai `"$HOME/bin/wp" on &`; tidak menyimpan mode runtime lagi.
- [ ] WP C: observasi setelah `wp off` → keluar sesi → `startx`: gambar harus otomatis ON. C lama (remember last choice) diganti oleh keputusan operator terbaru.
- [x] WP: operator mengonfirmasi berhasil; bagian WALLPAPER ditambahkan paling bawah helpme tanpa mengubah output lama.
- [x] Slice berikut: alias manual keyboard backlight, memakai backend existing.
- [x] KBD: kandidat canonical/live sudah tersedia dan isolated checks PASS berdasarkan otorisasi CLI bebas sebelumnya.
- [ ] KBD: operator menetapkan nama dan arti on (level 3 atau ingat level terakhir). Pertanyaan sudah dikirim; keputusan belum diasumsikan.
- [ ] KBD A: off/on bekerja sesuai semantik yang dipilih.
- [ ] KBD B: level 1/2/3 bekerja.
- [ ] KBD C: Fn lampu keyboard tetap bekerja.
- [ ] KBD: operator mengonfirmasi berhasil, baru append helpme.

## Kontrak rekonstruksi dan recovery wallpaper

CLI canonical: `desired/host/zenbook/bin/wp` → `~/bin/wp`.
Media canonical: `desired/host/zenbook/wallpaper/` → `~/bin/.wp/`.
Tidak ada preferensi on/off persisten atau daemon wallpaper. Openbox memanggil `wp on` setiap awal sesi. File mode dari versi awal tidak lagi dibaca. `wp` tanpa argumen menampilkan petunjuk saja; tidak ada subcommand `status` atau preset kedua.

Apply/verify/rollback memakai reconciler wallpaper di repo. Apply mematerialisasi CLI, dua media, Openbox autostart dan helpme yang sudah diterima, tanpa memaksa pergantian wallpaper sesi yang sedang terbuka. Operator menjalankan `wp on` untuk proof pertama. Kegagalan X11/asset mengembalikan UNAVAILABLE/nonzero, bukan sukses. `off` menetapkan root background hitam, tidak mematikan monitor, DPMS, atau aplikasi.

```bash
bash desired/host/zenbook/wallpaper/reconcile.sh apply
bash desired/host/zenbook/wallpaper/reconcile.sh verify
bash desired/host/zenbook/wallpaper/reconcile.sh rollback BACKUP
```

Bukti implementasi 15 Oktober: apply/verify file dan mode PASS; feh membaca JPEG 1920x1080 dan black PPM. Versi awal lolos isolated failure/recovery smoke. Setelah policy auto-on dipilih, smoke diulang untuk uncropped on, black off, no saved state, provider/DISPLAY failure, argumen status ditolak, hook startup on dan output helpme lama tetap prefix utuh. Operator menjawab "berhasil, catat di helpme, usahakan ini auto on pas startx yaa". Runtime A/B GREEN; jangan mengklaim observasi startx berikutnya sudah dilakukan. Suite CLI lama 19/21 PASS: dua kegagalan Bash integration berasal dari file baseline yang tidak berubah; semua tes audio/brightness PASS. Detail checkpoint dan lokasi backup ada di CURRENT_STATE.

Recovery menyimpan autostart dan file yang disentuh sebelum apply. Rollback menolak jika file deployment sudah diubah lagi sesudah apply, sehingga perubahan operator berikutnya tidak tertimpa. Gambar asli hanya dipindahkan sesudah canonical/live hash cocok.

Setiap fitur berikut harus mencatat owner, persistensi boot/session/resume, apply, proof, disable/restore dan recovery sesuai risiko. UMA perlu reboot proof; hibernasi perlu storage/resume recovery; PAM perlu password fallback. Jangan membangun lifecycle global baru.

## Analisis berikutnya

Kandidat keyboard manual sudah dimaterialisasi sebagai alias tipis brightnessctl pada LED `asus::kbd_backlight`. Draft saat ini `kbd on`=3, `off`=0, angka 1/2/3 level absolut. Setelah instruksi operator terbaru, nama/perilaku CLI menunggu keputusan operator sebelum ditetapkan. Tidak ada service, paket, ALS automation atau perubahan Fn. Baca max harus 3; setelah set, get harus sama sebelum melaporkan sukses. Rekonstruksi memakai materialisasi dynamic `~/bin` yang sudah ada. Recovery untuk command baru: setelah memastikan hash masih cocok dengan canonical, hapus hanya command kandidat di `~/bin`; hardware tetap bisa dikendalikan Fn/native. Helpme keyboard belum ditambah.

Analisis mic read-only menemukan primitive yang sudah terpasang: `/usr/share/pipewire/filter-chain/source-rnnoise.conf` dan `/usr/lib/ladspa/librnnoise_ladspa.so`, sehingga ada kandidat filter CPU tanpa paket tambahan. EasyEffects 8.3.0 juga menyediakan service-mode/preset, tetapi bypass global berpotensi menggabungkan toggle input/output; jangan pilih tanpa menilai isolasi fitur. `wpctl status` tidak dapat terhubung ke PipeWire dari namespace ini (bus Operation not permitted); routing actual tetap GAP. Sebelum implementasi, tanyakan CLI dan cakupan routing kepada operator. Tidak ada konfigurasi/filter audio yang diubah, dan tidak ada klaim NPU.
