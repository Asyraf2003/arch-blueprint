# Checklist fitur Zenbook UM3406GA

## Ringkasan untuk operator — 20 Oktober 2026

**Update20Oktober: `pc ai off` kini menggantikan `pc default` untuk perangkat kritikal; tuning speaker OEM tetap ON di kedua mode dan sekarang terbukti ACTIVE. Startup layar/volume50% sekali per boot terpasang;31tes mode/startup,14OEM,12camera-system,6health PASS. Belum proof boot baru; tidak perlu restart paksa atau mengulang tes diterima. Mode kerja kini lengkap dan native OFF->AI PASS: wallpaper/Night Light/sync/Smart Wi-Fi/TaskFirst/backup otomatis OFF +idle1/10; AI mengembalikan harian +idle3/30. Tuning OEM tetapACTIVE, manual backup tetap tersedia.15tes mode kerja tambahan PASS, modeakhirAI; startup nyata baru tetap pending. Tuning ini port DNA speaker OEM yang sudah ada, belum semua algoritme Dolby Windows. Caption candidate tetap OFF/menunggu penerimaan video nyata; bukti offline19Oktober dipakai kembali. Detail operasional di CURRENT_STATE dan prompt [docs/33](33-zenbook-session-handoff.md).**

**Tidak perlu mempertahankan telepon/download. NumberPad, IR, tampilan F8, cleaner dan output pc-health sudah berhasil diuji. Keyring Spotify: pilihan sudah terenkripsi + otomatis via TPM; sudah diterima: Spotify/Brave masuk tanpa form GNOME.**

| Bagian | Status sekarang | Berikutnya |
|---|---|---|
| Smart Wi-Fi | Diterima operator, otomatis aktif | Gunakan seperti biasa; uji hotspot-ON/reboot masih terpisah |
| TaskFirst | Diterima: ON terasa lebih stabil/jelas; otomatis aktif | RTT gain belum terbukti; postboot/route/hotspot tetap observasi terpisah |
| Kontrol harian | wp, bat, epp, malam, kbd, fokus, audio, baca, hotspot dan gestur sudah diterima pada cakupan uji masing-masing | Pertahankan fungsi; observasi startup/resume/perangkat tambahan tetap sesuai gap di matriks |
| Mic dan kamera AI | Mic laptop diterima; kualitas mic headset/BT dan final kamera belum ditutup | Bukan syarat mempertahankan panggilan; final framing/speaker/teks menunggu uji yang ditunda operator |
| Rekonstruksi PC | Canonical desired state dan lifecycle tersedia; seluruh fitur belum masuk main | Review/integrasi PR lalu buktikan rekonstruksi fresh target, bukan hanya menyalin file ke PC sekarang |

### OCR teks dalam gambar — Issue109 / PR110

- [x] File contoh Anda memperlihatkan blok UI dan tulisan miring dalam video. Mode dokumen melewatkan tulisan; kandidat pendeteksi awal memperbaiki pencarian blok, tetapi Anda melaporkan huruf/spasi masih salah. Kualitas belum diterima.
- [x] Refinement kini memakai OpenCV native untuk dua tahap: PP-OCRv3 detector2,4MB → pelurusan baris → Latin PP-OCRv5 recognizer7,9MB. Generic CTC decoding, tidak menebak/mengganti kata memakai aturan khusus gambar. Tesseract existing hanya fallback dokumen. Tidak memasang paket runtime/framework/service/NPU/cloud; dua model, peta karakter, metadata dan fulllicense canonical/live di~/bin/.ocr.
- [x]16kontrak frontend/lifetime/corruptasset +8recovery PASS;6check native scene publik dan7native seleksi/clipboard/Escape PASS. Tiga baris utama pada contoh privat terbaru kini tepat di crop Story dan seluruh file; proses keseluruhan sekitar0,88/1,13detik pada dua input ini. Bukan janji semua gambar sempurna. Source tetap, screenshot/transkrip tidak dipublish. Model Tesseract lebih besar yang tidak membantu tidak dipasang.
- [x] Materialisasi/verify kedua model dan OCR selesai; fullCLI source/live/receipt MATCH. Lifecycle/recovery pada ocr/README.md dan runbook21; asset apply tidak download. Backup privat CLI ocr-scene-proof/deploy.1avf598x dan model ocr/deploy/backup.xd28dzm7. CI kandidat pertama4check PASS; refinement menunggu CI baru.
- [x] Operator menerima hasil terbaru: cukup memuaskan. OCR layar/file dicatat paling bawah helpme, bagian sebelumnya tetap. Teks tertutup/blur/bergaya dan urutan kolom kompleks tetap keterbatasan; bukan janji OCR sempurna.

### Perbaikan hambatan uji OCR — Issue107

- [x] Operator `ocr layar` gagal ENOENT dan kursor seleksi tidak muncul. Script hanya mengecek socket berkas X11; native Xorg ternyata tetap aktif lewat abstract Unix socket. Kesimpulan historis “tidak ada sesi X” dari path yang hilang dikoreksi; penyebab hilangnya path belum diketahui.
- [x] Enam pembaca sesi (OCR/HP/Cast/baca/fokus/captions) kini mencoba abstract socket lalu fallback berkas, mempertahankan local DISPLAY, timeout dan peerPID/start. Tidak membuat ulang socket host, restart X, menambah paket/service atau mengubah pilihan fitur.
- [x]5tes transport native private Xvfb,77tes kontrak terkait dan7check OCR native private PASS, termasuk memilih tulisan publik pada layar uji saat socket berkasnya dihapus. Clipboard/layar pribadi operator tidak diakses. Live keenam pembaca sesi PASS; materialisasi dan fullCLI receipt MATCH, backup privat x11-session-proof/deploy.7qo2j0vz.
- [x] Uji ulang operator: kursor seleksi dan salin teks jelas berhasil (`OCR=COPIED`, hasil ditempel). DraftPR108 seluruh8CI PASS padaa99ca0a. Kegagalan transport awal tertutup.
- [x] Kegagalan akurasi awal kemudian diperbaiki di Issue109 memakai detector+recognizer native. Hasil contoh terbaru diterima operator dan OCR sudah di helpme/G. Catatan alternatif Tesseract yang buruk di bawah tetap sejarah, bukan permintaan ulang contoh atau tuning. File/Escape serta input lain tetap observasi terpisah.
- [x] Hambatan broker kamera yang dahulu dihentikan sudah lewat: metadata terbaru menunjukkan broker baru ON/IDLE dan status tersedia. Jangan memulai ulang broker aktif hanya untuk memenuhi catatan historis.

### Antrean uji aktif — satu fitur setiap giliran

Kebijakan terbaru19Oktober: OCR dan HP USB sudah diterima, pc status/kontrol juga. Tersisa lima kandidat teknis: Live Captions, Speaker AI, bingkai kamera, kontak mata dan Cast ketika receiver tersedia. Prioritas20Oktober sementara dialihkan operator ke kontrol pc ai off dan OEM selalu-ON/startup50-50; uji Live Captions tetap menunggu tanpa menyiapkan panggilan/perangkat lain. Tes teknis/CI bukan pengganti penilaian Anda; `helpme` hanya ditambah setelah fitur diterima. Final kualitas blur/mic headset/BT dan lifecycle tetap gap terpisah.

| Fitur siap | Uji ringkas | Belum terbukti |
|---|---|---|
| Kontak mata | Camera AI +`ai mata on/off`; lirik sedikit, berkedip, berbalik; bandingkan kelancaran dan bersama blur/framing | Bentuk mata/kacamata, kenyamanan, FPS/lag call; bawaan OFF |
| Cast | Saat ada TV Miracast: `cast on`, pilih penerima, cek gambar/suara dan `cast off` | Receiver/P2P nyata, audio manual, kelancaran/sinkronisasi |
| OCR — selesai uji utama | Hasil teks campuran gambar diterima19Oktober, helpme ditambah; tidak perlu mengulang uji Story | File/Escape dan kualitas input lain tetap observasi; bukan jaminan semua gambar terbaca |
| HP USB — selesai uji utama | Redmi12 dan izin Android diterima; bug syarat log lama diperbaiki,13uji PASS. Uji ulang gambar/klik/scroll/ketik/× diterima; native HP=OFF, worker/2child gone. Helpme ditambah; Issue113 | HP lain, cabut-pasang USB, otorisasi PC baru dan latensi/sesi panjang tetap observasi |
| Live Captions | Kandidat perbaikan terpasang OFF,21tes/public offline/replay PASS. Teks pertama pada replay5,58→4,54s, akurasi sedikit lebih baik; model tetap base dan ring6s. mode AI kini teramati; caption tetap OFF | Kualitas/latensi video belum diterima; WER Indonesia masih37% pada6sampel kecil, bukan klaim semua ucapan. Hasil modeAI/restart sudah dilaporkan operator; kualitas caption belum diterima; OFF/× acceptance terpisah; no helpme/G |
| Speaker AI | Bandingkan `ai speaker off/on` pada percakapan; akhiri OFF bila mendengar musik | Kualitas/latensi suara nyata |
| Bingkai kamera | Camera AI +`ai bingkai on`, gerak kecil/lalu cepat; OFF mengembalikan sudut penuh | Respons/jitter/natural; terakhir masih kurang nyaman |
| Kamera AI | Bandingkan `ai kamera on/off`, rambut/bahu/jari dan gerak kamera; nanti satu panggilan singkat | Bokeh akhir, latar lolos sesaat, kualitas/latensi call |
| Mic headset/BT | Nanti bandingkan ON/OFF pada input headset yang benar; lepas headset dan pastikan fallback laptop | Ucapan teredam/dropout/echo dan fallback; mic laptop awal sudah diterima |

Progres **pemetaan: 100% domain daftar sudah dicatat**. Setelah OCR dan HP USB diterima, **38 dari59baris relevan berstatus utama G (~64%)**, lima U terpasang menunggu uji.21baris belum G mencakup lima kandidat itu, cakupan parsial dan kebutuhan hardware/provider/input atau padanan aman yang belum tersedia; bukan21fitur siap dipasang. Pembagi:69baris dikurangi9N dan1N/V; G/U dan G/N tidak dihitung sebagai G utama.36→37 berasal dari koreksi penerimaan OCR yang tertinggal;37→38 dari uji nyata subset USB GlideX. Angka adalah cakupan fungsi, bukan seluruh Windows11 atau38fitur selesai semua lifecycle. Estimasi75% rekonstruksi15Oktober adalah histori; **belum ada uji rekonstruksi lengkap yang lulus dan belum ada persentase kesiapan instan yang terukur**. Integrasi PR ke main dan proof target bersih masih diperlukan: clone main → PC baru sama persis belum dinyatakan siap.

### Kontak mata CPU — Issue105 / draft PR106 / feat/zenbook-eye-contact

- [x] Review terbaru menemukan natural eye warp CPU dari NV Broadcast/doczeus, pinned02adaf9e5a5e7be6ef282879872d0502b7ecf20a/GPL3; hanya modul koreksi diadaptasi, bukan seluruh aplikasi/framework/CUDA. MediaPipeFaceLandmarker478titik model float16/1 SHA64184e229b263107bc2b804c6625db1341ff2bb731874b0bcc2fe6544e0bc9ff,3,758,596byte/Apache2. Source/model/full licenses/metadata canonical dan live~/bin/.ai.
- [x] Native PyPI1.1.1 wheel SHA cbb54f6411d8d254f7151ff92cbfea29413be92f802be46a520cc7316319c3cc diuji private kemudian dibungkus pacman python-mediapipe-blueprint1.1.1-1 via recipe lokal. Dependensi native11paket70.69MiB, provider122.27MiB. Tidak installpip/venv/NVBroadcastapp, tidak mengganti OpenCV/Python/firmware/NPU driver, tidak menambahservice. Audio sounddevice optional guarded upstream, tidak dipasang/dipakai.
- [x] ai mata on/off terpisah dari blur/bingkai; defaultOFF. Satu inference CPU same-frame max640px, warp kecil pada dua mata/guardblink/extremegaze, baru blur/crop. Antrean capturelatest existing dipertahankan; bukan gaze estimation saja, bukan NPU/modelgeneratifMicrosoft.
- [x]14tes warp upstream +5control/asset +32broker +18framing +10system +31mic +6health PASS.5native offline checks PASS pada portraitGoogle publik berhash:478point/actualeyechange/sourceunchanged, noface/no-stalewarp, composeblur/framing, OFFexisting, modelclose. Median~11ms/p95~16ms eye-only, satu combinedsample~42ms; bukan klaim sustained1080p/30fps/call. Userqualitytesttetapditunda.
- [x] Materialisasi ai/zenbook-camera/pc-health dan5asset baru selesai, native ownership/model/IR verifyPASS. CLI source/live/fullreceipt6966c37a61001918525a0329bbfe606039b50ce63d54190b15e9fc2ff3c26d81 MATCH; backup eye-contact-proof/deploy.vofww2u4. BrokerlamaIDLE/blurON/framingOFF dan tidak adaappreader, dihentikan normal. Tidak adaXsocket saatdeploy, jadi tidak memulaiX/broker/capture fisik. Hookstartxexisting akan memulai versi baru/blurON/framingOFF/mataOFF. Tidak mengubah udev/PAM/IR/group/audio/netsetting; bukan statusruntimeON saatini.
- [x] DraftPR106 seluruh8check CI PASS padaa7161b9; tidak merge/reboot.
- [ ] BELUMLOLOSUJI kenyamanan/bentukmata/kacamata/FPS/call/longsession; antrean uji digabung untuk sesi berikutnya. Nohelpme/G. Lifecycle/build/update/recovery: desired/host/zenbook/camera/EYE-CONTACT.md.

### Penutupan persiapan yang tersedia — Issue103 / docs/zenbook-feature-test-handoff

**Terpasang dan lolos tes teknis, belum diterima operator:** Cast, Live Captions, Speaker AI, automatic framing dan eye contact CPU. OCR serta subset HP USB kemudian diterima dan masuk helpme/G. Kamera blur serta mic headset/BT memiliki kandidat perbaikan tetapi acceptance kualitas akhirnya belum ditutup. Tidak menaikkan kandidat tertunda ke G atau memasukkan kontrolnya ke helpme. Fitur lama yang diterima tetap dipertahankan.

**Belum berarti semua Windows11 berhasil dipasang.** Sisa di bawah punya batas mekanisme/input/perangkat yang nyata; tidak dibuat dummy CLI atau diklaim sudah ON. Pemetaan awal tidak diulang. Riset tambahan18Oktober hanya untuk penentu keputusan yang belum tersedia.

| Sisa | Keadaan/keputusan sekarang | Syarat untuk melanjutkan |
|---|---|---|
| Pixel Shift | V, belum diterapkan; native ASUS interface tidak ditemukan, raw Windows ShiftInterval200 tidak cukup menentukan satuan/offset | Bukti runtime OEM tentang pola/cadence/exclusion atau interface native yang aman; jangan geser/crop desktop sembarang |
| Pixel Refresh | X, tidak ada padanan kompensasi panel yang terbukti | Interface/prosedur panel resmi; DPMS existing tetap, screensaver bukan panel compensation |
| Flicker-Free Dimming | X, brightness/gamma tidak membuktikan fungsi OEM | Interface nyata dan pengukuran flicker/brightness; tidak membuat slider palsu |
| Color gamut / Splendid | V, ICC OEM tersedia, CTM/gamma tersedia; global linear-light conversion +komposisi dengan malam/baca belum terbukti | Jalur warna yang benar +uji pemulihan/panel; jangan menumpuk loader ICC atau mengganti compositor fokus demi preset spekulatif |
| HDR | X pada desktop Openbox/Xorg sekarang | Keputusan perubahan display stack +recovery yang terpisah; decoding video10bit bukan bukti layar HDR |
| Eye contact | U, kandidat CPU kini terpasang; teknis native/warp/control PASS, bawaan OFF | Uji naturalness/FPS/kacamata/call sesi berikutnya; bukan NPU/renderer generatif atau acceptance |
| AMD NPU untuk efek yang diminta | H, driver/device ada; efek saat ini CPU, tidak mengklaim NPU | Runtime/model yang cocok dan bukti eksekusi NPU. CVML perlu SDK dari akun AMD dan review ABI/driver/firmware; jangan memasang DKMS/firmware pengganti tanpa proposal konkret. Whisper-NPU resmi masih Windows-only pada dokumen16Oktober |
| Volume enhancement lengkap | V parsial; +3.375dB/6band regulator/limiter OEM sudah di audio yang diterima | Adaptive IEQ/volume-leveler/companion DRC belum terpeta; tidak menambah audio jelas/preset generic atau menaikkan gain fisik. Pertahankan audio on/off satu tuning |
| Monitor eksternal / dock USB4 | H/G-host; primitive RandR/kernel tersedia, perangkat uji tidak ada | Perangkat nyata sebelum memilih layout/auth/hotplug/recovery; tidak perlu dummy CLI |
| GPU video / OBS | Native path tersedia;7fixture codec PASS di bawah, H264 Brave sudah terbukti | OBS/browser percodec/rekaman panjang dan manfaat daya tetap uji workload; tidak mengubah preferensi aplikasi sembarang |
| Streaming DRM | Browser existing, layanan/account/lisensi masing-masing | Bukti layanan spesifik; decoder GPU atau Widevine tersedia bukan jaminan resolusi semua layanan |
| Geolocation | V, belum ada kebutuhan/provider/izin data lokasi yang dipilih | Keputusan kebutuhan dan privasi provider dulu; tidak menambah daemon lokasi/network upload otomatis |
| ScreenXpert / System Diagnosis | Subset relevan sudah lewat Openbox/pc-health; bukan seluruh paket OEM | Hanya buka subfitur konkret yang terbukti pada unit dan belum dilayani; tidak memasang shell OEM/scanner duplikat |
| StoryCube, taskbar Windows, ScreenPad/Duo, MUX/Tru2Life | N atau N/V sesuai matriks | Tidak diwariskan dari MyASUS umum; jangan menambah aplikasi yang tidak dibutuhkan/terbukti |
| Sleep Assistant / touchpad toggle / mode pesawat tambahan | N, sudah dilewatkan operator | Jangan tanya atau implementasikan ulang; bat, NumberPad, wifi/bt existing dipertahankan |

Rujukan penentu: [pipeline warna AMD/kernel](https://docs.kernel.org/gpu/amdgpu/display/display-manager.html) membedakan degamma/CTM/gamma; ketersediaan blok kernel bukan proof kontrol Xorg yang tersusun benar. [AMD Linux1.8](https://ryzenai.docs.amd.com/en/latest/linux.html) mencakup STX/KRK/1022:17f0; jadi NPU **tidak** dinyatakan tidak didukung Linux secara umum. [CVML](https://ryzenai.docs.amd.com/en/latest/ryzen_ai_libraries.html) membutuhkan paket akun AMD, library Linux/ABI dan dapat fallbackGPU; keberhasilan aplikasi belum cukup sebagai proof NPU. [Whisper-NPU](https://ryzenai.docs.amd.com/en/latest/whisper_cpp.html) masih Windows-only, berbeda dari whisper.cpp CPU existing. [STED-gaze resmi](https://github.com/zhengyuf/STED-gaze) menyediakan model riset full-face128px/PyTorch lama dan pengecualian lisensi perfile; bukan provider webcam Arch yang siap dipasang. Kandidat riset lain yang hanya menyuruh train/download weights tanpa artefak yang cocok bukan fitur terpasang. Review19Oktober kemudian menemukan jalur CPU geometric warp NV Broadcast yang cocok; kandidat itu kini terpasang sesuai checkpoint baru di bawah, berbeda dari model riset STED.

### GPU codec native tambahan — Issue103, tidak ada paket/CLI/setting baru

- [x] Query langsung libva/radeonsi (tanpa memasang vainfo): H264Baseline/Main/High, HEVCMain/Main10, AV1Profile0 menawarkan decode+encode; VP9Profile0/2 decode saja. Advertised capability dibedakan dari eksekusi nyata.
- [x]7fixture publik sintetis FFmpeg testsrc2 1280×720@30,30frame masing-masing: H264High, HEVCMain8bit/Main10, AV1Main8/10bit, VP9Profile0/2. Setiap decode eksplisit output vaapi hardware-surface,30decoded/0error/exit0. H264/HEVC/AV1 dihasilkan encoder VAAPI native; VP9 sengaja software-encoded dengan2thread untuk menguji hardwaredecode, bukan klaim hardwareencodeVP9.
- [x] Profil dan format8/10bit stream dikonfirmasi ffprobe. Metadata/logs/fixture sintetis privat video-codec-proof/{native-capabilities,summary}.json; tanpa kamera/screen/audio/private media, paket/flagsbrowser/OBS diubah atau frame hasil tersimpan. Decoder H264FullHD60 dan Brave dari proof sebelumnya tetap, tidak perlu diulang.
- [ ] Bukan proof kualitas visual, sustainedfps, semua browser/DRM, OBS configuration atau penghematan daya; tidak menaikkan status utamaG dari fixture teknis saja.10bit tidak berarti outputHDR. [FFmpeg VAAPI](https://ffmpeg.org/ffmpeg-codecs.html#VAAPI-encoders) adalah referensi mekanisme, proof host berasal dari eksekusi di atas.

### Helpme fitur otomatis yang sudah diterima — Issue103

- [x] Permintaan operator agar fitur otomatis punya keterangan diterapkan di bagian PALING BAWAH helpme: startx wp/malam/kbd, SmartWi-Fi, TaskFirst dan keyring. Tidak menambah CLI untuk otomasi existing dan tidak memasukkan kandidat yang belum diterima.
- [x] Format judul lalu nama : fungsi, seluruh bagian sebelumnya dipertahankan byte-for-byte. Native render/syntax dan source/live/full CLI receipt4665f446533135540a42a5b7d70250453edfe4de32f35b29ee1e959846dfb747 MATCH. Backup privat helpme-automation-proof/deploy.0qgdhy25; tidak mengubah runtime/startx/boot policy.
- [ ] Observasi startx/resume/postboot yang belum dilaporkan tetap terbuka; dokumentasi kebijakan otomatis bukan proof boot baru.

### TaskFirst regresi timeout — Issue101 / fix/zenbook-taskfirst-probe-timeout

- [x] Dashboard menemukan service sudah failed16.00 akibat ping2detik timeout; recovery native sukses melepas queue. Bukan akibat Cast/deploy dan tidak ada call/download yang perlu dipertahankan.
- [x] Regresi direproduksi FAIL pada parser/loop asli dengan clock/command palsu; perbaikan mengembalikan None ke feedback existing, cap dilepas/bypass dan observer tetap hidup/later probes berjalan. Tidak mengubah cap, retry/idle/context/timeout/startup policy atau menambah restart-loop/CLI/service.
- [x]4worker +14feedback +6private deploy tests PASS. Existing bounded apply/enable/verify-auto native PASS, enabled/active kembali. Backup taskfirst/deploy/backup.gwzfe7mw dan summary privat taskfirst-timeout-proof/summary.json. Tidak membutuhkan tes panggilan baru untuk fix kehilangan measurement ini.

### Cast/layar nirkabel — Issue99 / draft PR100 / feat/zenbook-wireless-display

- [x] Instalasi provider native gnome-network-displays-blueprint0.99.0-2; recipe lokal plus backport resmi upstream9512cac. Stock0.99.0 abort/double-free saat normal close dibuktikan di namespace/GDB; patch scope variabel memperbaiki native close exit0. Tidak membuat streaming framework baru.
- [x] CLI cast on/off, default OFF, tanpa autostart. ON membuka native picker; PILIH_PENERIMA bukan tersambung. Audio tidak dialihkan otomatis; worker/child/session dan exact PipeWire module ownership menjaga cleanup/refusal. Native NM/wpa_supplicant P2P sudah tersedia; tidak mengganti backend. Firewalld running/activatable ditolak agar native tidak add/reload zona diam-diam.
- [x]9contract tests,6native private-Xvfb/D-Bus/PipeWire checks PASS: idempotent ON, normal WM close, provider/worker SIGKILL recovery dan OFF; defaults tetap dan module dibersihkan. Tidak mengakses desktop/bus/network host; bukan proof stream/TV nyata.
- [x] Materialisasi cast/pc-health OFF: source/live/full CLI receipt7b292205a716a63026909de4f3f39e553e015af74870cb0987ede6dc051ced42 MATCH; default/gain/mute audio, owner clipboard dan proses host GND tetap. Backup wireless-display-proof/deploy.mw5hrytd. Health Cast MANUAL/OFF; full dashboard exit1 secara jujur karena sesi X tidak aktif (baca/fokus) dan TaskFirst failed akibat timeout ping16.00, sebelum deploy Cast. Native TaskFirst recovery sudah menghapus queue; timeout ditangani pada slice berikut, jangan klaim full health PASS.
- [x] Seluruh5check CI PASS pada53afe88, draftPR100; tidak merge.
- [ ] Receiver/TV tidak tersedia, operator tests ditunda ke sesi lain; no helpme/G. Lifecycle/build/update/recovery dan uji ringkas: desired/host/zenbook/cast/README.md.

### Sleep Assistant — telaah read-only18Oktober

- [x] Journal boot saat ini menunjukkan suspend/resume nyata termasuk00.04–05.21 (~5jam18menit) dan06.14–11.18 (~5jam3menit). s2idle tetap satu-satunya mem_sleep; tidak ada swap aktif dan resume0:0. Tidak menjalankan suspend/hibernate atau mengubah boot/storage.
- [x] Riwayat UPower existing pada jendela pertama:59% discharging333detik sebelum sleep,54% discharging190detik sesudah resume. Penurunan5poin pada jendela sekitar5jam26menit termasuk margin bangun523detik, bukan konsumsi suspend murni/ukuran watt atau jaminan tanpa AC di tengah. Jendela kedua charging→discharging, tidak dipakai sebagai bukti battery-only drain. Summary privat sleep-assistant-review/battery-boundary-summary.json, raw history tidak dipublikasikan.
- [x] Operator18Oktober: tidak perlu Sleep Assistant; suspend sekarang sudah cukup. Lewatkan pengukuran/tambahan CLI/hibernasi, pertahankan bat/suspend existing. Tidak ada perubahan swap/resume/policy. Hibernasi tidak boleh diklaim aman dari kernel `disk` saja. Gunakan primitive systemd setelah prasyarat terbukti, bukan daemon baru.

### OCR tulisan layar/gambar — Issue97 / draft PR98 / feat/zenbook-local-ocr

- [x] Operator menyetujui `ocr layar` dan `ocr <file>`, hasil disalin ke clipboard. Fitur Windows umum Text Actions/Snipping Tool, bukan MyASUS khusus/NPU.
- [x] Provider Tesseract5.5.3-1 +data eng/ind/osd dan Leptonica terpasang lewat pacman,48.72MiB; screenshot/xclip existing. Manual saja, tanpa daemon/autostart/cloud/riwayat teks; source tidak diubah.
- [x]13contract tests PASS;6native private-Xvfb/public-fixture checks PASS termasuk teks bilingual tepat dari TIFF dan area layar yang dipilih, gambar kosong/rusak tidak mengubah clipboard, Escape cancel/cleanup, query tidak capture. Public sample~0.348s bukan jaminan akurasi dokumen nyata. Masalah harness GVFS/ukuran fixture telah diperbaiki, bukan kegagalan operator.
- [x] Materialisasi/query PASS: canonical/live/full CLI receiptb0a2bc8bc4051c2ffbe5948b8d0e315a5cf249408bf233160e27d8342fcc2054 MATCH, health exit0. Tidak capture layar/baca isi atau menulis clipboard; owner clipboard, audio/default/gain/mute dan proses ADB/scrcpy tetap. Backup privat local-ocr-proof/deploy.by6eyg8d; seluruh5CI check PASS pada sourceca664b5.
- [ ] Uji operator ditunda sampai ada waktu; tidak menambah helpme/G dahulu. Lifecycle/recovery di desired/host/zenbook/ocr/README.md.

### Layar/kontrol Android USB — Issue95 / draft PR96 / feat/zenbook-android-mirror

- [x] Operator menyetujui `hp on/off`, default OFF; layar dan kontrol USB adalah subset GlideX, bukan seluruh paket/protokol ASUS. Audio tetap di HP, tidak ada autostart/rekaman/wireless debugging.
- [x] Native scrcpy5.0.1-1 +android-tools37.0.0.p1-1 terpasang (9.71MiB). Server ADB pribadi foreground/loopback; tidak menyentuh server shared. ON memerlukan USB unik yang diizinkan +jendela/frame; query tanpa akses HP.
- [x]11tes lifecycle Xvfb/private fake provider PASS;5pemeriksaan provider native dalam mount/net/PID namespace dengan USB disembunyikan PASS. Proof tidak membuka USB fisik dan bukan bukti kualitas HP. Tes awal namespace gagal karena /proc masih melihat PID host; fixture diperbaiki dengan mount proc private sebelum drop UID, lalu PASS.
- [x] Materialisasi OFF selesai: canonical/live/full CLI receipt4d2713e827351b919aa01afdc585c3533fff4373e533622046d1ba744c697844 MATCH, pc-health Layar HP MANUAL/OFF dan exit0; tidak membuat runtime/akses HP, audio/default/gain/mute dan proses ADB/scrcpy host tetap. Backup privat android-mirror-proof/deploy.z_wbox1o. CI awal:4checks lain PASS, foreign-owner fixture gagal hanya di runner; provider asing kini menunggu readiness eksplisit sebelum receipt, guard tetap ketat, sebab awal belum terbukti. hp live tidak berubah; seluruh5check CI PASS pada8a41a06 sesudah handshake readiness fixture. Sebab awal tetap tidak diklaim terbukti. Lifecycle/recovery di desired/host/zenbook/mirror/README.md.
- [ ] **UJI HP DITUNDA OPERATOR:** nanti kabel data, izinkan USB debugging, `hp on`, uji klik/ketik/scroll, `hp off`, ON lagi lalu ×. Izin udev/perangkat/kontrol/latensi belum terbukti. Tidak menambah helpme/G sebelum diterima. Live Captions, ai speaker dan kualitas framing juga tetap tertunda, tidak dianggap gagal atau berhasil dari waktu tunggu.

### Live Captions — Issue93 / draft PR94 / feat/zenbook-live-captions

- [x] Operator memilih `ai teks on/off`, lokal, awal OFF; tidak meminta grup work/idle atau mic-auto. Contoh grup ditunda, bukan scope implementasi.
- [x] Provider native whisper-cpp1.9.5-1/ggml0.26.0-1 terpasang via pacman; model multilingual base-q5_1 pinned sekitar57MiB, CPU2thread, bukan NPU. GTK/PipeWire existing; tidak ada daemon/autostart/cloud API baru.
- [x] Kandidat membatasi audio ke6detik terakhir di RAM, satu inference, output aplikasi lewat native sink monitor, bukan mic. Popup bawah layar tanpa mengambil fokus; OFF/× menghentikan semuanya. Teks bahasa asli/auto, bukan terjemahan; ada jeda beberapa detik.
- [x]18caption+31mic+7speaker+6health+6package tests PASS; native10skenario Xvfb/private PipeWire/null sinks PASS, termasuk no-mic/outputfollow/senyap/ON/OFF/×/workercrash/sessionexit. Popup publik diperiksa visual. Deploy OFF selesai tanpa capture; native asset dan CLI receipt41efe458d8014b5e688d495707d8aa0a8155d108f901195404a02bc171ab2c2c MATCH, default/gain/mute audio tetap.
- [x]PR94 seluruh7check CI PASS pada6956699.
- [ ] **DITUNDA OPERATOR:** sedang ada urusan; tes A/B/C boleh belakangan sambil fitur lain dilanjutkan. Jangan minta ulang sekarang; belum helpme/G. Kualitas Indonesia/perangkat/long-session belum dibuktikan. Lifecycle/recovery di desired/host/zenbook/captions/README.md.

### Automatic framing — Issue90 / draft PR91 / feat/zenbook-camera-framing

- [x] Operator memilih perlu, ai bingkai on/off. Kontrol terpisah dari blur ai kamera; input Camera AI existing, default OFF.
- [x] Kandidat terbaru CPU YuNet per frame menggantikan Haar/optical flow setelah pemeriksaan rekaman membuktikan kelemahan deteksi wajah miring. Model/hash/lisensi MIT canonical. Adaptive crop tanpa distance gate/zoom maksimal1,5×; kehilangan wajah memperlebar gambar. Tidak ada queue/capture/package/service baru, bukan NPU/face identity/privacy filter.
- [x]13 framing +32 broker +10 camera-system +31 mic/dispatch +6 health PASS. Dua rekaman lama90frame per file diproses in-memory; combined median18–24ms/p9529–36ms, bukan latensi call. Tidak menyimpan/mengunggah media.
- [x] Deploy hanya saat IDLE dan tanpa app reader, pertahankan blurON; framingakhirOFF. Toggle/readback tanpa kamera fisik, native ownership/model/IR dan full CLI receipt1efb14e345824e53866743acfde77b6c8e999bbe9d3f95efc670b7877bdf4d82 MATCH. Proof privat camera-framing-proof.gn5wtaby.
- [ ] **BELUM DITERIMA: kualitas naturalness belum ditutup.** Rekaman terbaru20,3detik diperiksa lokal; frame pribadi tidak diunggah. Wajah miring terlewat Haar,15° koreksi pada frame sama memulihkan deteksi.203sampel identik:103temuan lama vs195YuNet; median deteksi9,4ms vs2,7ms. Kandidat sekarang membaca setiap frame baru, bukan deteksi berantai pada frame sama.18framing+32broker+10system PASS. Paired90frame/klip: median full pipeline naik sekitar1–1,3ms, p95turun pada sampel; bukan jaminan30fps/latensi call. Native5dan CI4.13PASS; seluruh6check pada b15cfeePASS. Deploy IDLE/no-reader sudah selesai, blurON/framingON dipertahankan, tanpa physical capture. Native ownership/model/IR dan CLI receipt aed33f8a648da474a47d6a59d7856d0f8849c9c8d1b9bcbd36969f64c49a038d MATCH. Proof/backups privat framing-review-ne4j8dnc. Uji ulang30detik sudah diminta; helpme/G menunggu penerimaan.


- [x] Rekaman uji ulang29,43detik ditinjau18Oktober:860/883sampel wajah ditemukan (97,4% cakupan sampel output), jeda deteksi terpanjang sekitar0,6detik ketika wajah terlalu dekat/sebagian keluar gambar. Crop masih terlihat berubah saat gerak cepat; seluruh gambar juga miring, sedangkan renderer hanya scale/translation. Ini bukan bukti latensi pasti atau penyebab gerakan sumber. Tidak ada perubahan live dari review ini; kandidat dipertahankan, penerimaan kenyamanan masih menunggu. Proof privat framing-review2.h2SoCxbS; media tidak diunggah.


Lifecycle/recovery/reconstruction: desired/host/zenbook/camera/FRAMING.md.

### Fn Lock — Issue88 / ready PR89 / docs/zenbook-fn-lock

- [x] Operator mengonfirmasi Fn+Esc sudah bekerja sejak awal; setiap startx digunakan agar fungsi volume/kecerahan langsung tanpa Fn.
- [x] Satu baris Fn + Esc : fungsi ditambahkan pada INPUT DAN MEDIA di atas helpme. Seluruh baris lainnya dipertahankan; tanpa CLI/paket/service/ACPI write atau remap baru.
- [x] Status G hanya shortcut fisik runtime yang diterima; progres36/59 (~61%). Default startup/persistence firmware tidak diubah atau diklaim.
- [x] Automatic framing disetujui, kandidat terpasang/siap uji pada checkpoint di atas. AI speaker tetap OFF/belum lolos uji dengar.

[Dokumentasi ASUS](https://www.asus.com/support/faq/1038312/) menerangkan Fn+Esc dan memperingatkan dukungan berbeda antar model. Proof unit ini adalah laporan operator, bukan asumsi fitur MyASUS umum.

### Audio diterima AI — Issue86 / draft PR87 / feat/zenbook-ai-speaker

- [x] CLI pilihan operator ai speaker on/off terpasang; efek tetap OFF. RNNoise CPU existing, tanpa paket/service/autostart baru, bukan AMD NPU.
- [x] 7 tes speaker,30 mic/dispatch,14 OEM,6 health query-only PASS. Graph PipeWire/WirePlumber privat membuktikan urutan RNNoise -> OEM untuk kedua urutan ON, default-output switch, masing-masing OFF, filter death/worker SIGKILL dan native fallback. Gain/mute/default/perangkat mic tidak diubah. Stream senyap sintetis; tidak merekam panggilan.
- [x] PR87 CI speaker, mic/routing, OEM ownership, health, wallpaper and GitGuardian PASS on ac7f723.
- [x] Source/live/full CLI receipt 920da3695d23bec5f4bf7a4fbca824f287da6ec7e43a608145e74ea98e33a48e MATCH; proof privat ai-speaker-deploy.mo9yx2gj, native /tmp/audio-native-policy-2layixgl; lifecycle/recovery di audio/SPEAKER-AI.md.
- [ ] **BELUM LOLOS UJI DENGAR — DITUNDA atas permintaan operator.** Jangan mengaktifkan otomatis, meminta setup sekarang, menaikkan G atau menambah helpme. Speech/music/headset/latensi panggilan belum terbukti.

Fn Lock: operator mengonfirmasi sudah memakai Fn+Esc setelah setiap startx agar volume/kecerahan dapat dipakai langsung. Dokumentasi shortcut menyusul; tidak perlu wrapper/ACPI write. Persistence lintas startx tidak diklaim.

### Android berbagi file — Issue84 / PR85 / feat/zenbook-android-transfer

- [x] Operator memilih Android QR/browser tanpa aplikasi HP; kirim FILE / terima FOLDER, noargs help. Jaringan pribadi sama/hotspot existing.
- [x] Kegagalan operator pertama: klik Transfer mereset pemilih file, server tetap menunggu. Stock HTML kehilangan method/action/enctype; regression native menunjukkan defaultGET gagal, patch satu baris POST/multipart lolos. Penyebab JS di HP belum dibuktikan, tidak diklaim pasti.
- [x] Native provider qrcp-blueprint0.11.7-2 dari canonical transfer/package/PKGBUILD +patch, source/hash diverifikasi, dipasang pacman mengganti qrcp-bin. Nama khusus menjaga patch dari update AUR qrcp; rekonstruksi membangun recipe lokal, bukan mencari nama itu di AUR. Go/OpenCV existing, tanpa service/library/framework baru.
- [x]13 tes patched native loopback PASS: byte send/receive, form native tanpa JS, nama kembar/traversal, QR decode, /qr404, empty/truncated upload, cancel/timeout/browser failure, killed-parent cleanup. Enam tes exclusion PASS; jumlah foreign lama6 bukan lagi kontrak paket tak terkait.
- [x] Operator retry terima selesai; native1file2681636byte,subfolder0700,tanpa marker parsial. Operator send/download/open dan Ctrl+C mengonfirmasi keduanya berhasil. Isi file tidak dibaca; server runtime sudah tidak ada.
- [x] Bantuan kirim/terima append PALING BAWAH helpme sesudah acceptance. Full CLI receipt f20e978d2fdfd9137acdcbee9b336e3a7112c6c64d84b0a8a8179708641d9a6f MATCH; proof/backups privat transfer-deploy.1724xmnq. PR85 ready/belum merge; native-loopback-transfer, contracts dan GitGuardian PASS pada f58a409.
- [ ] Pengamatan jaringan lain/large files/provider update/fresh target terpisah; runtime diterima bukan semua lifecycle. HTTP lokal/bearer link bukan TLS/pairing. Tidak mengubah firewall/NM/QoS; partial ditandai dan dipertahankan. ds/rclone cloud tetap existing.

Lifecycle/build/update/recovery: desired/host/zenbook/transfer/README.md. AI speaker sudah terpasang OFF; uji dengar ditunda operator, lihat checkpoint di atas.

### GPU video HD — Issue82 / ready PR83 / feat/zenbook-video-proof

- [x] Native Mesa/libva/radeonsi sudah tersedia; tidak memasang paket atau menambah CLI/flags browser. Provider tetap dependency pacman melalui manifest existing, bukan state baru di luar blueprint.
- [x] FFmpeg VA-API eksplisit mendekode H.264 1920×1080@60:300 frame output,304 decoded,0 error dekode,exit0; surface vaapi dan per-process engine time bertambah. Tidak menyimpan frame/audio. Proof privat gpu-video-proof.k5tm6rxo.
- [x] Operator menyiapkan video Brave; uji10detik diumumkan mulai/selesai. Proses GPU Brave/DRM client7: delta engine enc194610574ns; FD duplikat tidak dijumlahkan. Proof privat brave-video-proof.cd8h4jht. Label enc bukan bukti encoding; decode lokal juga memakai counter ini.
- [x] Pembacaan proses awal salah menganggap semua browser-type karena process title menggabungkan argv dengan spasi; marker --type=gpu-process mengonfirmasi identitas. Tidak ada pengaturan yang diubah.
- [x] Operator media-internals: kVideoDecoderName=VaapiVideoDecoder, kIsPlatformVideoDecoder=true, H264 High864×368, kPlaying. Browser benar memakai decoder GPU; resolusi stream ini bukan FullHD. Pertahankan bawaan, tidak perlu tuning/CLI baru. Metadata keputusan disanitasi lokal tanpa URL/judul tontonan. Uji sudah selesai.
- [ ] Codec lain, encode/OBS, kualitas visual jangka panjang dan manfaat daya belum dibuktikan. Baris video tetap V, tidak dinaikkan dari decode H264 saja; progres35/59 saat ini bertambah dari penerimaan transfer Android.

Rujukan perilaku: [FFmpeg hardware acceleration](https://ffmpeg.org/ffmpeg.html#Advanced-Video-options), [Chromium verification](https://chromium.googlesource.com/chromium/src/+/HEAD/docs/gpu/vaapi.md), [field hardware decoder upstream](https://chromium.googlesource.com/chromium/src/media/+/refs/heads/main/base/media_log_properties.h), [kernel DRM accounting/deduplication](https://docs.kernel.org/gpu/drm-usage-stats.html). Bukti penggunaan host berasal dari proof native di atas, bukan dokumentasi upstream.

### Pembacaan wallpaper — Issue80 / ready PR81 / feat/zenbook-wallpaper-health

- [x] Operator mengonfirmasi ON/OFF cocok di pc-health, gambar tetap benar/tanpa crop.
- [x] Tetap hanya wp on/off dan help tanpa argumen; tidak ada public wp status, preferensi persisten, daemon, atau entri helpme baru.
- [x] Receipt runtime0600 terikat boot/proses X/pixmap native, setter diserialisasi. Pembaca query-only menolak state hilang/usang/asing; bukan pemeriksaan isi piksel.
- [x] Sembilan tes wallpaper +enam tes health PASS, files verify PASS; snapshot native terbaru WallpaperON, FEATURE_UNAVAILABLE_COUNT0, exit0. Tidak mengubah wallpaper saat deployment/query.
- [x] Source/live/CLI receipt f3a8edfe7dff1d282f4c8725e755267b408cdf8835fc653f3ea75d3d4e06076c MATCH; proof privat wallpaper-state-deploy.re8_rnne. xorg-xprop existing dicatat untuk rekonstruksi, tanpa install.
- [x] PR81 commit de98243: contracts, feature-query-contracts, private-wallpaper-state dan GitGuardian PASS. Tidak merge otomatis.
- [ ] Observasi startx berikutnya tetap terpisah; receipt runtime tidak disalin sebagai recovery input. Detail lifecycle: desired/host/zenbook/wallpaper/README.md.

### Penutupan koreksi harian —16Oktober, Issue70/73/75 / ready PR79

- [x] Video operator membuktikan baris terakhir geser8px, bukan sekadar glyph/tinggi. Source Rofi2.0 horizontal flow menambahkan sisa pembagian kolom ke baris terakhir.
- [x] Width672 memberi lebar konten634=10×58+9×6 tanpa sisa. Search entry-only dengan border, lebar sejajar grid. Native real-provider image100ubin, semua10baris x19..653 PASS; sebelumnya baris terakhir x27..661.
- [x] Canonical/live theme dan native input verify PASS; operator F8/search/hapus menyatakan sudah rapi dan nyaman. Tidak ada library/package patch atau shortcut/clipboard baru.
- [x] Operator clean system konfirmasi y: thumbnail15,8KiB dan Mesa2,1MiB dibersihkan, pacman tidak punya kandidat, CLEAN=PASS. Dokumen/Downloads/browser profiles/paket terpasang tetap di luar scope.
- [x] Operator full pc-health: hardware FAILURE_COUNT0, FEATURE_UNAVAILABLE_COUNT1 hanya reader wallpaper. Mic OFF normal, keyringUNLOCKED, TaskFirstAUTO/ON.
- [x] Bantuan clean, clean system, pc-health --features ditambahkan PALING BAWAH helpme sesuai format, bagian lama dipertahankan. Proof/backup emoji-align.7mgnth3o; CLI receipt ebad6c4c5eed52f7091c81bbcde6fa4d6cd27ee232f841c93e146879a1a4a56f MATCH.

### Keyring otomatis terenkripsi — Issue #72 / draft PR #77

- [x] Penyebab nyata: Spotify meminta membuat Default Keyring karena vault permanen belum ada; bukan kegagalan wajah. Browser-only flag workaround dibatalkan.
- [x] Operator menolak passwordless; gunakan TPM native seperti SSH existing, dengan password vault baru independen.
- [x] Helper di ~/bin/.keyring, drop-in pada service GNOME existing; stdin langsung ke daemon, tanpa service resident/paket baru/PAM rewrite. age sudah tersedia dan dicatat pada native manifest untuk recovery.
- [x] Sembilan fault/regression tests PASS; native private helper restart/dummy item/encrypted vault/age recovery PASS; systemd syntax PASS.
- [x] Pemasangan native: defaultUNLOCKED, TPMPASS, encrypted binary vaultPASS, canonical/mode/unit-ownerPASS. Apply pertama gagal mode karena umask; sudah diperbaiki dan SAME vault/credential dipakai ulang, bukan reset data.
- [x] Operator mengonfirmasi A/B berhasil: SUPER+S Spotify dan SUPER+B Brave tanpa form GNOME kedua; auth wajah/password tetap berfungsi.
- [x] pc-health menampilkan AUTO/MANUAL dan vaultUNLOCKED/LOCKED dari D-Bus query-only --auto-start=no, tanpa decrypt/baca secret/unlock. Enam tes status PASS; native AUTO|UNLOCKED PASS.
- [ ] Startup/login/reboot nyata dan external backup recovery.age + native keyrings; jangan reboot otomatis atau menganggap private copy sudah diamankan di luar disk.

Recovery/lifecycle: desired/host/zenbook/keyring/README.md, docs19/21. Proof privat keyring-deploy.wj20zy6d. Fitur otomatis ini tidak menambah CLI/helpme.

### TaskFirst — regresi burst/idle, Issue #63 / ready PR #78

Histori sebelum uji nyata: TaskFirst OFF. Setelah keyring diterima, regresi offline dilanjutkan tanpa
meminta operator menahan panggilan/download. Kegagalan lama direproduksi tepat:
load0,76Mbps menghasilkan probe0,456Mbps, lalu dianggap idle oleh ambang0,5Mbps
dan baseline salah menjadi100ms. Bukan bukti bahwa jaringan cafe benar-benar idle.

- [x] Activity gate worker dan feedback kini menghitung ambang sesuai cap yang
  sedang diterapkan; arah RX/TX dan pengurangan cap berikutnya tercakup.
- [x] Jeda singkat ditahan sampai3detik low-load, tanpa ping saat jeda; setelah
  trafik berhenti pembatas dilepas dan RTT probe berhenti.
- [x] Baseline yang sudah dipelajari dipertahankan melewati idle; measurement
  failure, route/context baru dan no-relief tetap melepas/reset dengan bypass.
- [x] Empat belas feedback tests + dua real-worker fake-clock tests + empat
  private files-only deployment/rollback tests PASS. Tidak ada network I/O pada
  fake-worker tests, tidak ada perubahan qdisc/Wi-Fi host pada unit tests.
- [x] Fixture native adaptive/busy-start PASS di namespace terisolasi: masing-masing
 3350/3350 UDP/no loss. Normal15,512Mbps RTTavg8,722/p9535,893/max98,986ms;
 busy-start13,760Mbps RTTavg5,009/p9529,253/max44,047ms. Kapasitas20→8→28Mbps,
 hasil sintetis; semua namespace dibersihkan dan Wi-Fi host tidak berubah.
- [x] PR78 didorong, feedback-counterexamples + GitGuardian PASS pada46bdc9c.
- [x] Tahap sebelum acceptance: files-only apply PASS, native TaskFirst inactive/disabled. Backup
 taskfirst/deploy/backup.5kwhyv4x; proof taskfirst-burst-proof.0v0m7mbc.
- [x] Operator menyiapkan lalu menyatakan siap uji; OFF45/ON90/OFF45 selesai,
 tanda MULAI/SELESAI diberikan, OFF/qdisc/konteks asli pulih persis. RTTavg
 51,643/52,081/59,341ms, p9592,987/102,794/104,099ms;45/90/45 replies tanpa loss.
 RXavg42,351/42,302/50,628Mbps. Tidak ada RTT gain yang terbukti.
- [x] Operator menilai ON lebih stabil/jelas. Ini acceptance perilaku panggilan
 pada uji tersebut; bukan bukti DSCP tiap app atau semua jaringan. Dua probe
 ON tidak menemukan baseline lebih bersih sehingga bypass; tidak ada idle-loop lama.
- [x] Sesudah acceptance, otomatis ON/enabled sesuai pilihan awal. Reconstruct
 mempertahankan PID worker saat files sudah cocok; verify-auto + native startup
 enabled/active PASS. Enam tes deployment/replay (total14+2+6) PASS.
- [x] Komposisi host native ditambah reconstruct/verify-auto; full host apply tidak
 dijalankan ulang atas GREEN lain. Tidak ada CLI/helpme baru untuk fitur otomatis.
- [ ] Postboot, hotspot/route/VPN/ICMP-failure dan keuntungan terukur di skenario
 lain belum ditutup. Proof taskfirst-live-v2.4nzemcc4; guard runtime sementara sudah dihapus.

Status Mic AI terbaru setelah panggilan: `AI_MIC=OFF` normal, default mic laptop,
receipt lama tidak ada. Agen hanya membaca status, tidak menjalankan recovery atau
mengubah mute/gain/default. Snapshot UNAVAILABLE sebelumnya adalah histori;
kualitas headset/BT dan lifecycle restart tetap gap terpisah.

### Alur komunikasi dan uji berikutnya

- Setiap pembaruan menyebut **status**, **tindakan operator** (termasuk “tidak perlu apa-apa”), dan **langkah agen berikutnya**. Bedakan terpasang, aktif, teruji, dan diterima.
- Agen tidak meminta operator memilih detail teknis yang sudah ditentukan bukti. Tanya hanya keputusan kenyamanan/policy yang benar-benar baru.
- Sebelum uji operator: sebut fitur, kondisi awal, langkah A/B/C seperlunya, perkiraan durasi, dan apa yang harus dilaporkan. Untuk uji langsung oleh agen, tandai MULAI dan SELESAI secara eksplisit; jangan meninggalkan telepon/download menggantung.
- Saat gagal: jelaskan hasilnya, keadaan pemulihan, dan apakah operator perlu bertindak. Agen memperbaiki secara lokal; jangan berulang meminta setup pengujian yang belum siap.
- Sampai ada pemberitahuan **SIAP UJI** baru, operator tidak perlu menyiapkan panggilan/download untuk TaskFirst. Uji terakhir sudah SELESAI; TaskFirst sekarang otomatis ON sesuai acceptance. Tidak ada sesi uji panggilan/download yang perlu dipertahankan.
- `helpme` mengikuti bentuk yang dipilih operator: judul kelompok, lalu `perintah : fungsi` satu baris; toggle ditulis `perintah on/off : fungsi`. Semua shortcut/perintah lama dipertahankan. Perapian struktur kali ini diizinkan oleh koreksi operator; tambahan kontrol yang selesai berikutnya tetap di bawah. Fitur otomatis yang sudah diterima diberi keterangan sesuai permintaan operator; tidak perlu CLI baru. Kandidat belum diterima tetap tidak dimasukkan.

### Pegangan jika pindah sesi

Pindah sesi tidak wajib. Jika memilih sesi baru, gunakan instruksi ini agar tidak mengandalkan riwayat chat lain:

```text
Lanjutkan proyek di /home/asyraf/projects/arch-blueprint-features.
Baca AGENTS.md, PROJECT_DOCTRINE.md, CURRENT_STATE.md terutama OPERATOR CHECKPOINT,
dan Ringkasan untuk operator / antrean uji / sisa belum terpasang pada docs/32-zenbook-feature-checklist.md.
Gunakan branch aktif dari CURRENT_STATE, checkpoint terakhir feat/zenbook-eye-contact / draft PR106, Issue105,
parent docs/zenbook-feature-test-handoff / PR104, TaskFirst PR102, Cast PR100, OCR PR98,
HP USB PR96, captions PR94, framing PR91. Semua masih stack, belum otomatis merge/main.
Kebijakan terbaru: pemasangan/persiapan yang layak diteruskan; pengujian operator di sesi baru.
Cast/OCR/HP/captions/speaker/framing/eye-contact terpasang dan teknis lulus, BELUM diterima operator;
blur final/mic headset juga belum ditutup. Gunakan satu antrean uji, jangan ulang discovery.
Cast OFF, belum ada TV, tidak auto merutekan audio. Jangan meminta perangkat TV yang tidak tersedia.
TaskFirst otomatis diterima sebelumnya; timeout ping18Oktober sudah diperbaiki dan native enabled/active lagi.
Smart Wi-Fi, keyring, transfer, input, wallpaper dan CLI GREEN lain dipertahankan.
helpme sudah mencatat perilaku otomatis yang diterima; kandidat baru hanya ditambah setelah acceptance.
Sleep Assistant/touchpad toggle/airplane wrapper dilewatkan; work/idle hanya contoh, bukan tugas.
HDR/gamut/OLED/eye-contact/NPU masih batas mekanisme/SDK/model/stack, bukan fitur sukses atau hilang dari backlog.
Eye contact CPU ai mata on/off sudah terpasang OFF, default blurON/framingOFF; tidak adaX saatdeploy, brokerIDLElama dihentikan normal tanpaappreader, startxexisting akan memulai versi baru.
NPU Linux didukung secara umum; caption NPU resmi masih Windows-only, CVML perlu SDK akun AMD.
Tidak ada call/download yang perlu ditahan. Jangan reboot/merge atau reload kamera aktif otomatis.
Main→fresh clone reconstruction belum terbukti; tetap bedakan runtime/teknis/acceptance/reconstruction.
```

Kamera AI: [Issue #46](https://github.com/Asyraf2003/arch-blueprint/issues/46) / draft [PR #47](https://github.com/Asyraf2003/arch-blueprint/pull/47). Kandidat selfie CPU + antrean frame terbaru sudah live; uji operator latensi/kualitas belum selesai. Mic [Issue #40](https://github.com/Asyraf2003/arch-blueprint/issues/40) dibuka kembali untuk kualitas WhatsApp/latensi serta perbedaan headset. Detail terbaru di bawah; proof model sebelumnya adalah histori.

Keyboard auto: [Issue #43](https://github.com/Asyraf2003/arch-blueprint/issues/43) / [PR #45](https://github.com/Asyraf2003/arch-blueprint/pull/45). Gestur: [Issue #42](https://github.com/Asyraf2003/arch-blueprint/issues/42) / [PR #44](https://github.com/Asyraf2003/arch-blueprint/pull/44).

AI mic: [Issue #40](https://github.com/Asyraf2003/arch-blueprint/issues/40) / [PR #41](https://github.com/Asyraf2003/arch-blueprint/pull/41). NumberPad docs: [Issue #38](https://github.com/Asyraf2003/arch-blueprint/issues/38) / [PR #39](https://github.com/Asyraf2003/arch-blueprint/pull/39).

Night Light: [Issue #36](https://github.com/Asyraf2003/arch-blueprint/issues/36) / [PR #37](https://github.com/Asyraf2003/arch-blueprint/pull/37).

BAT: [Issue #32](https://github.com/Asyraf2003/arch-blueprint/issues/32) / [PR #33](https://github.com/Asyraf2003/arch-blueprint/pull/33). EPP: [Issue #34](https://github.com/Asyraf2003/arch-blueprint/issues/34) / [PR #35](https://github.com/Asyraf2003/arch-blueprint/pull/35).

Issue utama: [#27](https://github.com/Asyraf2003/arch-blueprint/issues/27). Wallpaper: [PR #28](https://github.com/Asyraf2003/arch-blueprint/pull/28). Kandidat keyboard [Issue #29](https://github.com/Asyraf2003/arch-blueprint/issues/29) / PR #30 dibatalkan atas keputusan operator: shortcut existing sudah cukup.

## Koreksi operator setelah perapian helpme — Issue #66

- NumberPad: klaim lama G ditantang operator. Driver live belum memuat patch canonical, bukan sekadar belum diuji. Forward patch dry-run PASS; patch existing dipasang dengan backup dan service existing dimuat ulang. Native input verify PASS. Sudut kanan tap-OFF dan kiri tap-min/max sekarang ada di kode yang berjalan; menunggu uji fisik operator, tidak diklaim GREEN dari service saja.
- Emoji: rofimoji/rofi/xclip tersedia, tetapi binding merujuk tema emoji-grid.rasi yang tidak ada. Binding F8 dan W-period sekarang memakai tema rofi native tanpa dependency baru; XML parse/Openbox reconfigure PASS. Menunggu uji fisik/paste operator.
- Help: tombol media playback fiktif pada keyboard bawaan dihapus atas koreksi operator; mapping XF86 existing tidak dihapus. Perbedaan bat profile versus EPP diperjelas. Format tetap judul + perintah : fungsi.
- Drift Openbox terbatas: live memiliki SUPER+A → ~/.local/bin/AppFlowy.AppImage yang tidak ada di canonical; perubahan emoji menyentuh anchor yang sama secara terpisah dan mempertahankan binding tambahan ini. Jangan menimpa rc.xml live dengan file canonical seluruhnya tanpa review drift.
- Backup lokal ~/.local/state/arch-blueprint/input-corrections.y944xgey menyimpan numberpad.py, numberpad_dev, rc.xml, dan helpme sebelum koreksi. Runtime source patch dapat dipulihkan dari backup setelah identity/drift review, lalu restart unit existing; tidak perlu mengubah grup/paket/hardware. CLI full receipt5b7d67edb9e51bf598e9afac2c4307311728aa9ec2740505ccc2c61a5099e8aa MATCH. Tidak ada perubahan jaringan.
- IR/Howdy dilaporkan gagal saat membuka Brave. Jalur secure-launch masih face-first nonroot pamtester; policy kamera AI membuat IR root-only. Batas privilege perlu diperbaiki tanpa menjalankan browser sebagai root, tanpa membuat RGB mentah publik, dan tetap menjaga password fallback. Belum ada proof autentikasi baru.
- Operator meminta pc-health menampilkan status native fitur auto/manual/on/off, tetap read-only. Operator menyetujui cleaner terpisah `clean system`, rincian cache/ukuran + konfirmasi sebelum menghapus; tidak menyentuh dokumen/Downloads/profil browser/paket terpasang. Belum diimplementasikan.

## IR/Howdy saat membuka aplikasi — Issue #68

Kandidat perbaikan sudah dimaterialisasi: hanya autentikasi face-first `pamtester browser-auth` yang berjalan melalui `sudo -n`, memakai izin sudo canonical existing. Aplikasi tetap berjalan sebagai operator. Password fallback, PAM, model wajah, ambang pengenalan dan privasi kamera tidak diubah. Lima tes alur terisolasi PASS, source/live/special receipt MATCH. Backup ~/.local/state/arch-blueprint/ir-auth.vt94va35. Belum ada konfirmasi autentikasi fisik; minta uji SUPER+B dengan wajah terlihat, kemudian fallback saat kamera ditutup. Menutup kamera di sini uji penolakan face, bukan perubahan enrollment. Jangan mengklaim penyebab lain telah tertutup sebelum hasil operator.

## Emoji grid dan hasil koreksi harian —16Oktober

Feedback baris bawah/search ditindaklanjuti: native popup Rofimoji asli diperiksa, prompt eksplisit Emoji, padding/align search disamakan dan tinggi window tidak dipaksa.10×10ubin lengkap kini masuk border; screenshot lokal /tmp/zenbook-emoji-native-rofimoji.png. Visual acceptance masih pending.

Koreksi visual: grid pertama ditolak karena glyph terpotong. Native preview menemukan font metric Noto Color Emoji menghasilkan baris terlalu pendek; memakai Noto Sans22 dengan fallback emoji berwarna memperbaiki tinggi aktual. Kandidat sekarang panel hitam680×720, search di atas dan10×10ubin gelap dengan jarak; scoped popup image sudah diperiksa langsung. Menunggu penerimaan operator untuk kandidat ini, bukan mengulang klaim parser saja cukup.

Issue#70, branch feat/zenbook-emoji-grid. Backup ~/.local/state/arch-blueprint/emoji-grid.vquwtckj; theme sebelumnya tidak ada. Recovery setelah review drift: pulihkan hanya kedua binding dari backup rc.xml, hapus theme hanya bila hash masih deployment; jangan menimpa SUPER+A atau perubahan lain. Rekonstruksi memakai input/reconcile.sh existing untuk theme, workflow Openbox existing untuk keybind; tidak ada service baru.

- Operator mengonfirmasi NumberPad dan fungsi emoji berhasil; gaya emoji default ditolak. Rofimoji mendukung theme grid secara upstream; canonical `rofi/emoji-grid.rasi` kini memberi kotak tengah720px, pencarian dan grid10kolom×10baris dengan Noto Color Emoji existing. F8 dan SUPER+Period memakai theme itu; arrow kiri/kanan menavigasi grid. Theme masuk apply/verify input existing agar tidak hilang pada rekonstruksi. Native parser, XML, Openbox reconfigure dan input verify PASS; menunggu penilaian visual.
- Operator mengonfirmasi IR face/fallback berhasil. Perubahan root hanya auth, browser tetap user. PR#69 tests/GitGuardian PASS; tidak ada enrollment/PAM/threshold change.
- Ada prompt unlock GNOME keyring pada beberapa aplikasi; operator meminta hilang permanen. Ini cabang baru yang perlu bukti login/unlock; jangan menghapus vault atau mengganti backend ke plaintext diam-diam.

## Dialog GNOME setelah Spotify — analisis Issue #72

SUPER+S menjalankan spotify-launcher langsung. Pemicu nyata direproduksi: proses gcr-prompter menampilkan **Choose password for new keyring**, membuat **Default Keyring** baru. Ini tahap penyimpanan rahasia aplikasi, bukan kegagalan scan wajah/password dan bukan permintaan unlock keyring login existing. D-Bus default alias kosong dan hanya session collection; direktori persistent kosong. Esc membatalkan pembuatan vault dan Spotify tetap berjalan.

Perubahan browser-only yang sempat melepas forced libsecret telah dikembalikan; itu tidak menjelaskan Spotify. Auth IR yang diterima tetap ada. Belum ada mutasi keyring/backend/credentials. Keputusan konkret pending: buat native keyring tanpa password untuk no-prompt (tanpa enkripsi keyring), atau pertahankan perlindungan dan tunda. Jangan hilangkan UI dengan diam-diam menghapus vault atau mengganti backend. Ketika keputusan tiba, kerjakan hanya cabang terpilih dan verifikasi next-launch/next-session terpisah.

## pc-health: kesehatan dan status fitur — Issue #73

Canonical/live pc-health sekarang menampilkan RAM, root/NVMe seperti sebelumnya, ditambah mode/status fitur. `pc-health --features` hanya bagian fitur. Membaca bat/sysfs langsung agar tidak memicu default boot dari bat. Query provider existing tidak mengaktifkan/menghentikan efek, tidak merekam/scan jaringan, dan tidak menjalankan pembersihan. Query bisa memakai lock generated normal milik provider; tidak mengubah pengaturan. Native readback threshold/platform/EPP/gain+mute sebelum/sesudah sama.

AUTO/MANUAL keyboard mengikuti provider serta LED/lux/idle; audio membedakan ON/ACTIVE/BYPASS; kamera melaporkan ON dengan ACTIVE/IDLE, bukan menyamakan broker terpasang dengan capture. Smart gate ARMЕD berarti otomasi disiapkan; timer boleh OFF ketika di luar grup. TaskFirst OFF/disabled ditampilkan jujur. VRAM setting/aktif/effective berasal dari satu query. Wallpaper current mode UNAVAILABLE karena tidak punya pembaca native; tidak menambahkan wp status yang ditolak operator.

Lima tes query-only, provider stale, malformed output, tidak memanggil bat/sudo dan tidak mengarang wallpaper PASS. Native hardware PASS (FAILURE_COUNT0). Ada dua gap status sehingga exit1 dan FEATURE_UNAVAILABLE_COUNT2: wallpaper reader, serta Mic AI stale owner/filter. Tidak melakukan recovery mic atau mengubah default input. Ini penemuan nyata untuk iterasi recovery tersendiri, bukan ditutupi sebagai OFF/berhasil. Backup/proof ~/.local/state/arch-blueprint/pc-health.yngt16dl; materialisasi dan rekonstruksi memakai workflow CLI existing, tanpa service/paket/framework baru. Operator readability belum dikonfirmasi; helpme belum ditambah usage baru sebelum diterima.

## Cleaner `clean system` — Issue #75

CLI sudah dimaterialisasi. Tanpa argumen preview/petunjuk saja; `clean system` memperlihatkan ukuran dua cache pengguna dan native paccache preview lalu menunggu y/ya di TTY. Scope sama dengan update-pc existing: thumbnail, shader Mesa klasik, dan seluruh salinan cache paket (keep0 existing). Tidak menghapus paket terpasang, dokumen, Downloads atau profil browser; tidak melakukan update, orphan removal atau vacuum journal. Cache dibentuk/diunduh lagi; salinan paket rollback tidak dipertahankan sesuai policy yang sudah ada.

Refuse root, symlink/owner/target replacement, XDG cache di luar baseline, pacman lock dan maintenance existing yang bersamaan. Preflight lock bukan klaim mutual exclusion terhadap semua package manager pihak lain; native paccache tetap owner penghapusan cache paket. Kegagalan paccache tidak menghapus cache pengguna; partial cache-package failure dilaporkan, tidak disebut rollback. Tidak ada native live deletion untuk proof:9tes disposable deletion/failure PASS; preview aktual dan jawaban n PASS. Angka snapshot: thumbnail672.6KiB, shader8.4MiB,29paket219.06MiB. Operator actual-delete test masih pending.

Rekonstruksi memakai CLI pilot existing; ditemukan dan diperbaiki unconditional bash -n saat staging/post-apply untuk script Python. validate_payload kini dipakai konsisten dan Python diperiksa AST tanpa dieksekusi.3tes isolated mixed-payload native apply/receipt dan invalid syntax PASS. Tidak melakukan apply semua CLI live. Backup source/proof clean-system.2a4im2ci; cleanup data cache sendiri tidak dibackup karena generated. Disable/uninstall CLI: hapus hanya file yang identik deployment, kembalikan canonical dan refresh receipt. Tidak ada timer/preference/service untuk dinonaktifkan. Helpme baru ditambah sesudah operator menerima fitur.

## Arah keyring setelah koreksi operator

Operator menolak jalan pintas keyring tanpa password dan meminta kombinasi Linux yang tetap otomatis. Reuse pola TPM-backed SSH yang sudah GREEN pada mesin ini (docs/24), bukan mengulang pencarian primitive. systemd262+TPM2 tersedia; credential harus system-scoped, terpisah dari secret SSH dan bukan payload Git. Native GNOME daemon mendukung unlock dari stdin. Sebelum live: buktikan create/lock/unlock pada D-Bus/HOME terisolasi dan rancang recovery credential/keyring agar clone/reinstall tidak kehilangan akses. Tidak ada enrollment/PAM/keyring change pada checkpoint ini. Form awal Spotify memang pembuatan vault, bukan kegagalan root/face auth.

## Cara kerja yang disepakati

- Sebelum mengimplementasikan fitur baru, jelaskan fungsinya dan tanyakan CLI/perilaku yang diinginkan operator. Nama, on/off/start/preset dan arti tiap perintah ditentukan operator; jangan membuat keputusan UX itu sendiri.
- Jika fungsi sudah tersedia di Fn/Fx atau rc.xml, cukup dokumentasikan shortcut dan fungsinya di bagian atas helpme. Jangan tambah wrapper untuk menyeragamkan arsitektur; CLI lama yang sudah GREEN tetap dipertahankan.
- Jalankan checklist terus, bukan hanya satu contoh domain. Contoh audio/Dolby dari operator bukan keputusan untuk memprioritaskan audio. Saat satu keputusan menunggu jawaban, lanjutkan analisis/proof independen lain; hentikan hanya cabang yang bergantung padanya. Buat handoff ketika kapasitas sesi menipis.
- Satu fitur diimplementasikan dalam satu iterasi yang bisa diuji.
- Sesudah implementasi, berikan langkah uji A/B/C dan tunggu hasil operator.
- Sambil menunggu, analisis fitur independen berikutnya boleh berjalan.
- Bila gagal, kembali ke fitur yang gagal dan perbaiki sebelum melanjutkan implementasi.
- GREEN memerlukan proof sesuai risiko, termasuk konfirmasi operator untuk perilaku visual/audio.
- `helpme` hanya untuk perintah/shortcut yang dipakai operator. Tambahkan kontrol baru ke bagian paling bawah sesudah dikonfirmasi berhasil; pertahankan bagian lama. Fitur murni otomatis tanpa kontrol baru (TaskFirst, Smart Wi-Fi, startup Wi-Fi/vault) cukup dicatat di checklist/dokumentasi rekonstruksi, tanpa entri `helpme` atau CLI buatan. Ini memperjelas instruksi awal “setiap fitur”; bagian SmartConnect yang sempat ditambahkan dihapus atas koreksi operator, bukan menghapus bantuan CLI lama.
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
- Status hardware yang sudah tersimpan tidak ditemukan ulang tanpa alasan. Saat pemetaan awal namespace belum dapat membuka X11/device nodes. Sesi implementasi kemudian mendapat akses native; proof terbaru mengalahkan batas namespace historis ini.
- Pada pemetaan awal, idle actual adalah 10/30 dan checkpoint historis 3/10. Operator kemudian menetapkan default boot 3/30, dengan limit 100% dan balanced. Implementasi/proof terbaru dicatat pada Issue #32; snapshot lama tidak mengalahkan pilihan operator ini.
- Threshold terbaca 100%, platform profile balanced, kernel `7.2.9-arch1-1` saat pemetaan. Setter `bat` tidak dengan sendirinya membuktikan replay threshold/profile setelah reboot.
- Raw OLED menyimpan `ShiftInterval=200`; satuan, urutan offset dan perilaku runtime belum terbukti. Jangan mengeklaim interval 200 detik/ms.
- ICC `UM3406GA_1002_834C420D_CMDEF.icm` dan `ASUS_DisplayP3.icm` cocok dengan identitas panel tersimpan. Tag P3 memuat `MHC2`; pemeriksaan tidak menemukan `vcgt`. File profil saja tidak membuktikan gamut clamp desktop atau Splendid.
- UMA live tersedia di `card1/device/uma`: indeks 0=512 MB, 1=1 GB, 2=2 GB, 3=4 GB, 4=6 GB; baseline awal current=0 dan VRAM=536870912 byte. Operator memperjelas pilihan final1GB (`vram 2`); native proof setelah boot kemudian MATCH/VERIFIED_AFTER_BOOT. Riwayat request-belum-efektif di bawah tidak mengalahkan proof terbaru pada baris matriks dan CURRENT_STATE.
- Beberapa bagian capture Windows berisi error pencarian service/task. Tidak adanya hasil pada bagian error tidak membuktikan fitur tidak ada.

## Matriks lengkap

Status: **G** sudah bekerja dengan proof tersimpan; **H** hardware/interface tersedia, fitur belum diterapkan; **U** bisa dibuat di userspace; **V** butuh verifikasi yang menentukan keputusan; **X** belum ada padanan aman pada stack ini; **N** tidak relevan. Status gabungan berarti cakupan proof berbeda. Prioritas 1=awal, 2=berikut, 3=sesuai kebutuhan, —=pertahankan/tidak dibuat.

| FITUR WINDOWS | BUKTI WINDOWS | KONDISI ARCH | MEKANISME LINUX | CLI USULAN | GAP | RISIKO | PRIORITAS |
|---|---|---|---|---|---|---|---|
| Battery Care | UI limit 80% | G threshold dan bat | BAT0 charge_control_end_threshold | bat desk/mobile/full/40..100 existing | Replay boot belum terbukti dari setter | Rendah | — |
| Instant Full-Charge 24 jam | UI kembali ke Care setelah 24 jam | N untuk workflow operator saat ini | Manual threshold bat existing | Tidak dibuat CLI/timer baru | Operator memilih sintaks bat existing dan reset default saat boot | Rendah | — |
| Fan/power profile | Whisper/Standard/Performance | G quiet/balanced/performance | platform_profile | bat 1/2/3 existing | Tidak membuktikan kurva manual/sync EPP | Rendah | — |
| AMD EPP | Windows power policy, AMD PMF | G native readback + operator berhasil | cpufreq EPP runtime, 12 policy | epp 1/2/3 | Tidak menyimpan preset boot; bukan benchmark efisiensi | Rendah–sedang | 2 selesai |
| Idle display/suspend | Windows power settings | G bat runtime; default boot 3/30 | DPMS/xprintidle/systemctl | Sintaks titik bat existing | Reboot nyata dan behavioral wait/resume pending | Sedang | — |
| Sleep Assistant | Modern Standby ke hibernate | N operator tidak membutuhkan tambahan | Pertahankan bat/suspend existing | Tidak dibuat | Operator18Oktober memilih suspend saat ini; tidak menambah pemantauan/hibernasi | Tinggi bila dibuka kembali | — |
| GPU memory allocation | UI alokasi shared GPU diamati | G native1GB MATCH + VERIFIED_AFTER_BOOT | amdgpu uma/carveout + effective VRAM accounting | vram 1/2/3/4/5 | Operator memilih1GB; postboot native PASS, helpme acceptance terpisah | Tinggi | 3 aktif |
| AMD NPU | 1022:17f0, VitisAI, Studio Effects | H amdxdna/accel exposed | Runtime/model XDNA yang cocok | npu bila ada workload | Hasil benar + bukti accelerator dipakai | Sedang–tinggi | 3 |
| Brightness | Kontrol Windows | G light/OSD | brightnessctl amdgpu_bl1 | light existing | Persen driver bukan nits/flicker | Rendah | — |
| OLED display-off | OLED Care | G DPMS baseline | Owner bat existing | bat existing | Proof sesi aktual | Rendah | — |
| Pixel Shift | Signed helper/timer/window APIs; raw config | V native interface tidak ditemukan | Belum dipilih | UNAVAILABLE sementara | Cadence, offset, exclusions, resume | Sedang | 3 |
| Pixel Refresh | UI >30 menit; SCR/INF | X padanan aman belum terbukti | Pertahankan DPMS | UNAVAILABLE | Screensaver bukan proof kompensasi panel | Sedang | — |
| Flicker-Free Dimming | Slider MyASUS tersendiri | X | Brightness/gamma bukan proof ekuivalen | UNAVAILABLE | Interface dan pengukuran panel | Sedang | — |
| Color gamut | Selector + ICC tersimpan | V | ICC-aware apps/pipeline warna | warna 1..N | ICC bukan otomatis global gamut clamp | Sedang | 3 |
| Splendid Normal/Vivid | UI dan MyASUS_Splendid | V | Transform warna tervalidasi | warna 1/2 | Tuning ASUS belum diketahui | Sedang | 3 |
| Eye Care/manual temperature | UI diamati | G filter hangat Linux diterima operator | Redshift/RandR display gamma LUT | malam on/off | Bukan tuning Splendid OEM; jangan tumpuk owner ICC | Rendah–sedang | 2 selesai |
| E-Reading | UI grayscale | G native CTM/gamma/operator “berhasil, nyaman” | RandR native CTM, no compositor change | baca on/off | Next-startx/resume belum diklaim; custom CTM/clone refused | Sedang | 3 selesai runtime |
| Target Mode | Window aktif normal, area lain redup | G native + operator A/B/C berhasil | X11 XShape overlay + Picom on-demand | fokus on/off | Default OFF; extended session/suspend belum diuji | Sedang | 3 selesai runtime |
| HDR | Spesifikasi panel UM3406GA | X desktop Openbox/Xorg sekarang | Jalur display HDR berbeda | UNAVAILABLE pada sesi ini | Perubahan stack perlu keputusan terpisah | Tinggi | — |
| Refresh rate/resolusi | 1920x1200 60Hz capture | G active eDP-1 1920x1200 60.00Hz | RandR/EDID existing | Tidak perlu wrapper untuk mode yang sudah benar | Tidak ada 120Hz yang ditawarkan; monitor eksternal tetap terpisah | Rendah–sedang | — |
| Night Light | Quick Settings | G runtime diterima; V startup/jam/resume nyata | Native Redshift clock + RandR | malam on/off/auto | Startup, pergantian jam nyata dan resume pending | Rendah–sedang | 2 selesai runtime |
| Wallpaper | Wallpaper/raw path tersimpan | G runtime dikonfirmasi operator | feh existing | wp on/off | Auto-on dikonfigurasi; observasi startx berikutnya belum dilaporkan | Rendah | 1 selesai |
| Speaker/mic dasar | ALC294, Cirrus, array mic | G playback + record/playback | PipeWire/WirePlumber/firmware | vol/mic existing | Bukan Dolby/AI PASS | Rendah | — |
| AI mic noise cancellation | MyASUS/intelliGo | G awal OBS; G native BT follow; V kualitas WhatsApp terbaru | RNNoise/PipeWire CPU + native WP smart filter | ai mic on/off | Mono AZ15/demand/release/idle hotplug PASS; kualitas call/reboot masih perlu uji | Sedang | 2 aktif regresi |
| AI speaker cancellation | UI MyASUS | U terpasang; tes teknis PASS, uji dengar DITUNDA | RNNoise CPU + native smart filters, default-output event follow | ai speaker on/off | BELUM lolos operator; speech/music/headset/latensi; tetap OFF/no helpme | Sedang | 3 terpasang #86 |
| Dolby Atmos OEM | XML DAX3 exact ALC294/subsys10431584 | G tuning speaker diterima; X renderer Atmos OEM | Port parameter ke PipeWire, bukan renderer Atmos | audio on/off | Physical jack C dan lifecycle lanjut terpisah | Sedang | 2 selesai runtime |
| Tuning speaker OEM | XML Dolby unit ini, bukan preset generik | G native + operator speaker A/B accepted | PipeWire/LSP port OEM correction/dynamics | audio on/off | Physical jack C masih menyusul; bukan Atmos renderer | Sedang | 2 selesai runtime |
| Volume enhancement | DSP Windows; mode spesifik belum pasti | V parsial di tuning existing | OEM volmax/regulator/limiter sudah di audio; full leveler/DRC belum | audio on/off existing saja | Tidak membuat preset/CLI tambahan; parameter adaptif/DRC belum terpeta | Sedang | 3 / pertahankan |
| RGB/IR camera | Dua fungsi UVC | G RGB FullHD; V Howdy setelah policy | UVC/private RGB broker; IR root | ai kamera on/off untuk efek RGB | Kamera fisik privat; autentikasi IR perlu proof terpisah | Sedang | 2 aktif |
| Windows Hello/Howdy | Hello face device | G ownership PAM/config | Existing Howdy | howdy existing | Fresh enrollment/auth/fallback proof terpisah | Tinggi bila PAM berubah | — |
| Background blur/portrait | Studio Effects diamati | G single-app native awal; V kandidat latensi/visual baru | OpenCV CPU/MediaPipe Selfie landscape + v4l2loopback | ai kamera on/off | Model lebih cepat + frame terbaru deployed; uji call/visual/konkurensi belum GREEN; bukan NPU | Sedang | 2 aktif |
| Automatic framing | Studio Effects diamati | U terpasang, tes teknis PASS; operator pending | Native OpenCV YuNet CPU + adaptive subpixel crop di broker latest-frame existing | ai bingkai on/off | Gerak/jitter/kualitas/latensi operator; default OFF/no helpme; bukan NPU | Sedang | 3 siap uji #90 |
| Eye contact | Studio Effects diamati | U terpasang OFF; teknis native PASS/operator pending | MediaPipe478landmarks CPU +pinned natural eye warp OpenCV pada broker existing | ai mata on/off | Naturalness/glasses/FPS/call; bukan NPU atau renderer Microsoft; no helpme/G | Sedang | 3 terpasang #105 |
| Studio Effects paket Microsoft | Device/driver/VitisAI | X paket tidak terporting | Nilai efek satu per satu | ai menu kapabilitas | Bukan satu switch universal | Sedang | — |
| Privacy shutter | Spesifikasi ASUS | N penutup fisik manual | Tidak dapat digeser software | Info saja | Efek off bukan hardware kamera off | Rendah | — |
| Touchpad dasar | ASUP1415 Precision Touchpad | G tap/accel 0.7 CLOSED | Existing libinput/Xorg | Existing | Jangan dibuat ulang | Rendah | — |
| Touchpad toggle | MyASUS lock/unlock | N operator tidak membutuhkan | Existing touchpad/NumberPad dipertahankan | Tidak dibuat | Operator memilih lewatkan | Rendah | — |
| NumberPad | OEM filter/service/hardware | G patch live dipulihkan + operator berhasil | Existing driver/custom policy | Existing corner UX | CLI toggle hanya bila interface terbukti | Sedang | — |
| Gestures | Precision Touchpad | G runtime3/4jari diterima; V restart sesi | Existing Touchégg/Openbox | Tanpa CLI baru; shortcut helpme | Observasi next-startx persistence terpisah | Rendah–sedang | 2 selesai runtime |
| Fn Lock | UI MyASUS shortcut-first / F1-F12-first | G operator Fn+Esc bekerja sejak awal | Shortcut bawaan/firmware; tanpa sysfs write | Fn+Esc existing; dicatat helpme atas | Operator memakai setelah startx; default lintas sesi tidak diubah/diklaim | Rendah | 3 selesai runtime #88 |
| Keyboard backlight manual | UI/Fn firmware | G F4 + LED 0..3 + OSD | Firmware dan watcher existing | Tidak ada wrapper baru; dokumentasi F4 | Operator menolak kbd karena redundan; kandidat dihapus | Rendah | — |
| ALS | Sensor ambient untuk keyboard | G pembacaan/scaling native; V respons lingkungan | IIO (raw+offset)×scale | Internal kbd | Ambang10/30lux perlu uji kenyamanan | Rendah | 2 |
| Auto keyboard backlight | Gelap terang + AC/baterai | G runtime diterima; V startx/resume | IIO/LED + hysteresis + F4 override | kbd on/off | Startx/resume nyata; tidak menyalin timeout/AC OEM | Sedang | 2 selesai runtime |
| Keyboard timeout | UI sleep timeout | G fixtures/native/operator “ok bisa” | Existing kbd + native XInput2 typing-only idle | kbd on/off existing | Reboot/resume extended observation belum diklaim | Sedang | 3 selesai runtime |
| Hotkeys/media/OSD | ASUS Optimization/OSD | G canonical bindings/watcher | Openbox/playerctl/Dunst | Existing | Tidak perlu service OEM | Rendah | — |
| Wi-Fi/6E | MT7922, tiga band | G driver/network workflow | Existing NetworkManager | wifi existing | Linux 6GHz channel/throughput belum proof | Rendah | — |
| Wi-Fi SmartConnect | Prioritas known router/hotspot | G runtime lokasi/Internet diterima; V lifecycle lanjut | libnm scan/activate/connectivity + bounded timer | Tanpa CLI baru; otomatis | Actual failure/hotspot-ON/reboot tetap terpisah | Sedang | 3 selesai runtime |
| TaskFirst | Prioritas workload tercatat di capability map | G native AUTO ON; operator ON lebih stabil/jelas | CAKE/IFB + bounded RTT/load worker native, bypass saat baseline tidak terbukti | Otomatis, tanpa CLI/per-app/per-Wi-Fi setup | RTT gain/postboot/route/hotspot belum terbukti; bukan marking semua app | Sedang–tinggi | 3 diterima #63 |
| Mobile hotspot | UI tersedia; legacy Hosted Network No | G AP/DHCP/internet diterima; V OFF-ON C | NM shared + owned AP + scoped Docker USER rules | hotspot on/off | Internet fix diterima; OFF-ON C/5GHz/Ethernet/resume terpisah | Sedang | 3 aktif |
| Cast/Wireless Display | Driver Windows melaporkan supported | U terpasang OFF; teknis lifecycle PASS | Native GNOME Network Displays/pinned shutdown fix +NM/wpa_supplicant | cast on/off | BELUM proof P2P/receiver/stream nyata; audio native manual; no helpme/G | Sedang | 3 terpasang #99 |
| Bluetooth | Controller tersedia | G boot daemon, radio manual OFF | Existing BlueZ/rfkill | bt existing | Jangan auto-on | Rendah | — |
| Airplane mode | Quick Settings | N operator tidak perlu wrapper | wifi/bt existing | Tidak dibuat | Operator memilih wifi/bt sudah cukup | Rendah | — |
| USB4 | Host/router Windows, specs ASUS | G host/security=user | Native kernel USB-C/Thunderbolt | usb4 bila diperlukan | Dock/auth/throughput nyata | Sedang | 3 |
| External display | Project UI dan port | H HDMI/DP/eDP | RandR | Belum dibuat | Operator tidak punya monitor/TV saat ini; mode/hotplug/restore belum diuji | Sedang | 2 menunggu perangkat |
| File/Nearby sharing | UI; ASUS Switch | G runtime Android kirim/terima/cancel diterima | qrcp HTTP private-LAN + local OpenCV QR; ds cloud tetap | kirim FILE / terima FOLDER | Jaringan lain/large files/lifecycle lanjut; bukan Quick Share protocol | Sedang | 3 selesai runtime #84 |
| ScreenXpert window UX | Model mencantumkan app | G/U tiling/switch/desktop existing | Openbox/wmctrl | Existing shortcuts | Subfitur spesifik belum dibuktikan | Rendah | — |
| ScreenPad/Duo | Tidak terbukti pada unit | N NumberPad bukan ScreenPad | Tidak ada | Tidak dibuat | Jangan menyalin fitur model lain | — | — |
| GlideX | Model mencantumkan app | G subset USB Android diterima19Oktober; V lainnya | Native scrcpy + ADB private loopback, visible owned first-frame readiness | hp on/off | Redmi12 view/kontrol/OFF/× PASS; audio tetap HP; HP lain/latensi/unplug/lifecycle lanjut belum proof; bukan semua GlideX | Sedang | 3 selesai runtime #95/#113 |
| System Diagnosis | Service/task tertangkap | G/U pc-health terbatas | Existing health probes | pc-health existing | Bukan diagnosis OEM lengkap/stress test | Rendah | — / 3 |
| OEM Live Update | ASUS updater services | G/N package lifecycle Linux | Existing pacman/update pc | update pc existing | Firmware update terpisah | Tinggi untuk firmware | — |
| ASUS Switch/Recovery | Service/cantuman OEM | N Windows workflow | Existing blueprint/private recovery | Existing reconstruction | Jangan membawa service Windows | — | — |
| StoryCube | Model mencantumkan app | N/V kebutuhan AI organizer belum ada | Existing Thunar; AI hanya bila perlu | Tidak ditambah | Tidak mengasumsikan NPU dibutuhkan | Rendah–sedang | 3 |
| GPU video encode/decode | Radeon/codec extensions | V; H264FullHD60/Brave +7codec fixture native PASS | Mesa/VA-API decode H264/HEVC/VP9/AV1; encode H264/HEVC/AV1,8/10bit sesuai profil | Native existing; tidak perlu CLI | Workload/browser/OBS percodec, visual/longrun/daya belum diterima; bukan HDR | Sedang | 3 proof parsial #82/#103 |
| Streaming DRM | Belum ada layanan spesifik terbukti | V browser tersedia | Provider CDM/browser | Tidak perlu wrapper | Login/lisensi/resolusi layanan | Rendah | 3 |
| Live captions | Quick Settings | U terpasang OFF; teknis PASS, operator pending | whisper.cpp CPU + native PipeWire sink monitor + GTK | ai teks on/off | Akurasi/tampilan operator; awal OFF/no helpme | Sedang | 3 aktif #93 |
| OCR / Text Actions | [Windows Snipping Tool, lokal](https://support.microsoft.com/en-au/windows/apps/use-snipping-tool-to-capture-screenshots); bukan bukti OEM unit | G seleksi/salin dan hasil teks campuran gambar diterima19Oktober | PP-OCRv3 detector + Latin PP-OCRv5 recognizer/OpenCV CPU; Tesseract fallback, screenshot/xclip existing | ocr layar / ocr FILE | Manual; file/Escape/input lain observasi terpisah, tidak menjamin semua gambar; helpme ditambah | Rendah–sedang | 3 selesai runtime #109 |
| Geolocation | Windows location; tanpa GPS teridentifikasi | V | Network provider bila perlu | Belum diperlukan | Bukan proof GNSS | Sedang | 3 |
| Taskbar hide/transparency | OLED Care UI | N setup tanpa taskbar Windows | Tidak perlu dibuat | Tidak ada | Evaluasi jika panel ditambah | — | — |
| Tru2Life/MUX/dGPU mode | Tidak terbukti pada unit | N | Tidak diusulkan | Tidak ada | Jangan wariskan fitur MyASUS umum | — | — |

Referensi upstream: [ASUS UM3406GA specs](https://www.asus.com/ph/laptops/for-home/zenbook/asus-zenbook-14-oled-um3406/techspec/), [ASUS Device Settings](https://www.asus.com/support/faq/1045651/), [kernel UMA](https://www.kernel.org/doc/html/latest/gpu/amdgpu/driver-misc.html#uma-carveout), [AMD EPP](https://docs.kernel.org/admin-guide/pm/amd-pstate.html), [AMD NPU](https://docs.kernel.org/accel/amdxdna/amdnpu.html), [ICC](https://wiki.archlinux.org/title/ICC_profiles), [HDR](https://wiki.archlinux.org/title/HDR), [feh](https://man.finalrewind.org/1/feh/), [EasyEffects](https://github.com/wwmm/easyeffects), [NetworkManager](https://networkmanager.pages.freedesktop.org/NetworkManager/NetworkManager/nmcli.html), [Miracast](https://github.com/GNOME/gnome-network-displays/blob/master/README.md), [OBS virtual camera](https://obsproject.com/kb/virtual-camera-troubleshooting).

## Checklist eksekusi

- [x] Seluruh domain dipetakan dari bukti yang tersedia.
- [x] Keputusan operator: wallpaper satu gambar, on/off saja, media di bin.
- [x] WP: implementasi canonical + materialisasi CLI/media/autostart.
- [x] WP: validasi syntax, failure tanpa false success, dan replay state terisolasi.
- [x] WP A/B: operator melaporkan berhasil untuk wallpaper on/off; tampilan tanpa crop dan hitam diterima.
- [x] WP: auto-on tiap startx dimaterialisasi sebagai `"$HOME/bin/wp" on &`; tidak menyimpan mode runtime lagi.
- [ ] WP C: observasi setelah `wp off` → keluar sesi → `startx`: gambar harus otomatis ON. C lama (remember last choice) diganti oleh keputusan operator terbaru.
- [x] WP: operator mengonfirmasi berhasil; bagian WALLPAPER ditambahkan paling bawah helpme tanpa mengubah output lama.
- [x] Keyboard/media: gunakan F1 mute, F2/F3 volume, F4 lampu keyboard; operator mengonfirmasi kontrol sudah ada.
- [x] Kandidat kbd dibatalkan; canonical/live command dihapus setelah identitas file cocok. Tidak ada perubahan Fn/rc.xml/OSD existing.
- [x] F1–F4 didokumentasikan di bagian INPUT / MEDIA helpme; tidak menambahkan CLI baru.
- [x] Display: xrandr membuktikan active eDP-1 1920x1200 60.00Hz; native current mode sesuai Windows reference.
- [x] Operator menolak kebutuhan full24/timer baru: gunakan bat existing.
- [x] BAT: default boot 100%, balanced, 3/30 diterapkan dalam bat existing; tanpa CLI/service/daemon baru.
- [x] BAT: 10 tes terisolasi PASS untuk legacy args, boot change, same-boot persistence, concurrent init dan unavailable/failure recovery.
- [x] BAT: live readback 100%/balanced/3/30, DPMS 180 detik enabled, canonical/live/receipt MATCH.
- [x] BAT: operator melaporkan berhasil untuk uji status dan perubahan selama boot berjalan; helpme diperbarui sesudah konfirmasi.
- [ ] BAT: observasi reboot nyata berikutnya; fixture boot-ID change bukan pengganti proof reboot operator.
- [x] EPP: operator memilih angka 1/2/3 saja; tanpa on/off/status tambahan.
- [x] EPP: canonical/live ~/bin/epp, 11 tes fixture PASS termasuk preflight dan rollback kegagalan sebagian.
- [x] EPP: native preset 1 → 2 → 3 → 2 PASS pada seluruh 12 policy; governor dan platform profile tidak berubah.
- [x] EPP: operator menjawab “bisa” setelah uji A/B/C; runtime diterima. CPU EPP ditambahkan paling bawah helpme, output lama tetap prefix utuh.
- [x] Sleep Assistant: gap minimum dicatat — `/sys/power/state` freeze/mem/disk, mem_sleep hanya s2idle, swapon tanpa entri, resume=0:0. Kernel menyediakan hibernasi tetapi target storage/resume belum siap.
- [ ] Sleep Assistant: tentukan kebutuhan dari drain s2idle; belum ada perubahan swap, boot atau sleep policy.
- [x] Night Light/Eye Care: X11 xrandr tersedia; gamma 1.0:1.0:1.0 dan brightness 1.0. Tidak ada redshift/gammastep/xcalib/picom pada PATH, dan proses color manager yang diperiksa tidak berjalan.
- [x] Night Light/Eye Care: operator menetapkan jadwal hangat 19:00–05:00, normal mulai 05:00. CLI on/off manual, auto untuk jadwal; startx memulai auto.
- [x] Night Light/Eye Care: redshift 1.12-15 terpasang dan ditambah manifest native; CLI ~/bin/malam dan hook startup canonical/live sama.
- [x] Night Light/Eye Care: 13 tes PASS; native dummy membuktikan 04/05/18/19/23 sesuai jadwal tanpa mengubah jam sistem/display.
- [x] Night Light/Eye Care: native LUT berubah pada on dan seluruh LUT hash persis kembali pada off; auto/off restore juga tepat; auto berulang tidak menggandakan proses.
- [x] Night Light/Eye Care: operator menjawab “berhasil” pada A/B/C; bagian baru ditambah paling bawah helpme, output lama tetap prefix utuh.
- [ ] Night Light/Eye Care: observasi startx, pergantian jam nyata dan suspend/resume berikutnya; jangan menyamakan dummy-clock proof dengan observasi itu.
- [x] NumberPad: operator menjelaskan sudut kanan tahan~1s ON, kiri ketuk terang biasa/max, kanan ketuk OFF; didokumentasikan di INPUT / MEDIA helpme. Driver/UX existing tidak diubah (Issue #38).
- [x] Touchpad pointer toggle: akhirnya ditolak operator; tidak membuat wrapper pad.
- [x] AI mic: nama dipilih `ai mic on/off`; operator ingin panduan uji OBS.
- [x] AI mic: operator memilih ON mengganti default sistem ke Mic AI, OFF memulihkan default sebelumnya.
- [x] AI mic: canonical/live ~/bin/ai,15 fixture PASS untuk routing, partial failure, default preference, gain/mute, PID/boot identity dan interrupted setup.
- [x] AI mic: native RNNoise library loaded di client PipeWire; ON/OFF dan idempotence PASS. Capture sementara ke null dipindahkan fisik→AI→fisik; default speaker/kamera dan gain fisik tidak berubah.
- [x] AI mic: existing mic37/mute/unmute dan initial-muted path native PASS; source volume manual tidak direset oleh ON yang idempotent.
- [x] AI mic: default-source dipersistenkan oleh WirePlumber, sehingga receipt undo disimpan di user state (bukan preferensi auto-on). Cookie + boot ID + PID/starttime mencegah target stale/reused.
- [x] AI mic: operator menjawab “ai nya berhasil” setelah pertanyaan OBS A/B; runtime diterima. AI MICROPHONE ditambahkan paling bawah helpme dengan output lama sebagai prefix utuh.
- [ ] AI mic: observasi reboot/PipeWire restart nyata dan recovery masih pending; fixture bukan pengganti observasi itu.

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

Keyboard manual CLOSED melalui fungsi existing, bukan wrapper. Operator menyatakan F4 sudah mengendalikan backlight dan F1/F2/F3 mengendalikan volume. Kandidat kbd ditarik; hanya dokumentasi shortcut ditambah. Perintah lama vol/mic/light dan OSD tetap dipertahankan sesuai GREEN contract.

Sesi sekarang memiliki akses X11/PipeWire setelah permission berubah. Probe minimum baru menutup gap active display: eDP-1 primary 1920x1200 60.00Hz; DPMS Off=600 dan enabled, cocok dengan config 10 menit. PipeWire 1.6.9 aktif: default sink 57 dan source 58, keduanya Ryzen HD Audio Controller Analog Stereo; tidak ada filter aktif. ID node adalah runtime/generated dan tidak boleh di-hardcode. System Touchégg active; user unit inactive memang bukan daemon owner-nya. Proof gestures 4 jari tetap membutuhkan operator, bukan sekadar service aktif.

Keputusan operator untuk domain berikut: tidak butuh Instant Full-Charge/timer baru. Gunakan bat yang sudah ada (profile, persen, .N dan ..N); saat PC dinyalakan kembali, default adalah 100%, balanced, display-off 3 menit dan suspend 30 menit. Implementasi boot-lifecycle memakai owner bat existing dan mempertahankan perubahan manual dalam boot yang sama. Tidak ada public CLI baru, full24 timer atau power-manager baru.

Implementasi bat memakai kernel boot ID dan receipt generated `~/.local/state/arch-blueprint/bat/initialized-boot`, dengan flock singkat untuk mencegah inisialisasi ganda. Defaults diterapkan pada bat pertama / existing Openbox idle-daemon setelah boot. Bukan klaim perubahan sebelum login. Tidak reset saat restart startx atau suspend/resume dengan boot ID yang sama. Preflight interfaces, readback threshold/profile, atomic idle config/receipt, dan recovery saat gagal disertai exit nonzero. Rekonstruksi cukup materialisasi bat melalui workflow existing; receipt bukan payload Git. Recovery: salinan bat/config dan nilai native sebelum apply disimpan pada path checkpoint di CURRENT_STATE. Bila rollback diperlukan, restore script/config/nilai native dan DPMS dari snapshot; jangan menimpa perubahan manual yang lebih baru tanpa review.

EPP diimplementasikan sesuai pilihan angka saja: `epp 1` = power, `epp 2` = balance_performance, `epp 3` = performance. Tanpa argumen membaca nilai seluruh policy, menampilkan MIXED bila berbeda, lalu pilihan/contoh. `on`, `off` dan `status` bukan subcommand. Ini preference CPU, bukan pengukuran konsumsi/performa atau workload NPU.

Owner runtime adalah native amd-pstate-epp. Tidak ada governor/platform-profile write, paket, service, autostart atau preset boot baru. State lock singkat di XDG_RUNTIME_DIR (fallback cache) hanya menyerialkan penulis CLI, bukan preferensi tersimpan. Reboot/resume/reinisialisasi driver dapat mengembalikan policy kernel; baca `epp` untuk nilai aktual, tanpa klaim persistence yang belum diuji. Manager power-profiles-daemon/tlp/tuned/auto-cpufreq tidak active saat apply; bila kelak dipakai, kepemilikan preference perlu ditinjau.

Apply: materialisasi `desired/host/zenbook/bin/epp` ke `~/bin/epp` mode 0755 melalui workflow CLI existing. Preflight semua policy/driver/choices/governor sebelum menulis; snapshot nilai, write, readback seluruh policy. Kegagalan/interrupt mencoba mengembalikan nilai sebelumnya; RECOVERY_FAILED menunjukkan rollback belum berhasil, bukan sukses. Tidak ada service privilege baru; menggunakan sudo -n/tee existing. Verify: `epp` read-only dan preset 1/2/3 pada seluruh policy; jangan menyimpulkan efisiensi baterai hanya dari readback.

Proof 15 Oktober: 11 fixture PASS; live 1/2/3/2 seluruh 12 policy PASS dan governor powersave/platform profile tidak berubah. Dikembalikan ke balance_performance. Snapshot native sebelum apply dan proof lokal ada di `/home/asyraf/.local/state/arch-blueprint/epp-deploy.9hs4j41r`; command sebelumnya absent. Recovery runtime host ini: `epp 2` mengembalikan semua policy ke baseline yang disnapshot. Untuk membatalkan deployment, restore revision canonical sebelumnya dan hapus live epp hanya setelah cocok dengan versi yang dibatalkan, lalu refresh receipt. Menghapus script saja tidak membalik nilai kernel saat itu. Operator menjawab “bisa” pada uji A/B/C; runtime diterima dan bagian CPU EPP ditambahkan paling bawah helpme. Backup helpme sebelum append: `/home/asyraf/.local/state/arch-blueprint/helpme-epp.mne6jrmn`. Output lama dibuktikan tetap prefix utuh; canonical/live sama.

Catatan rekonstruksi: perubahan screenshot yang sudah ada di canonical lokal f69179c dipertahankan tanpa perubahan setelah terbukti sama dengan live ss; remote main belum memuatnya. Ini menutup mismatch batch sebelum receipt diperbarui, bukan implementasi ulang screenshot. Worktree baru `~/projects/arch-blueprint-features` mengikuti parent commit GitHub yang benar; worktree maintenance `arch-blueprint-main` dikembalikan ke cabang main aslinya tanpa menyentuh untracked files.

Analisis mic terdahulu sudah menemukan primitive terpasang: `/usr/share/pipewire/filter-chain/source-rnnoise.conf` dan `/usr/lib/ladspa/librnnoise_ladspa.so`. EasyEffects 8.3.0 juga punya service-mode/preset. Ini bukti untuk dipakai kelak saat domain audio mencapai giliran checklist, bukan alasan mendahulukannya. Tidak ada konfigurasi/filter audio yang diubah dan tidak ada klaim NPU. Artefak Dolby Windows tetap reference, bukan runtime Linux yang sudah terbukti.


Sleep Assistant tetap gap prioritas 3: disk sleep capability saja tidak membuktikan hibernasi aman atau drain s2idle bermasalah. Tidak mengalokasikan swap atau mengubah UKI/resume tanpa kebutuhan dan proof recovery yang dipilih operator. Drain perlu pengamatan sesi sleep nyata; tidak dibuat daemon monitoring baru.

Night Light/Eye Care kini runtime diterima operator, dengan satu owner Redshift/RandR. Scalar gamma xrandr bukan proof gamut clamp, tuning Splendid, flicker-free atau kompensasi OLED. Jangan menumpuk dengan loader ICC/transform lain; sumber ICC Windows tetap reference dan tidak diganti.


Backend Night Light terpilih: paket native [Redshift](https://archlinux.org/packages/extra/x86_64/redshift/) memakai RandR. [Konfigurasi upstream](https://github.com/jonls/redshift/blob/master/redshift.conf.sample) menyediakan dawn-time/dusk-time; [backend RandR](https://github.com/jonls/redshift/blob/master/src/gamma-randr.c) menyimpan ramp awal dan [loop utama](https://github.com/jonls/redshift/blob/master/src/redshift.c) memulihkannya ketika berhenti normal. Ini menyediakan jadwal tanpa timer/service tambahan dan tanpa menulis ulang algoritma temperatur. Native package 1.12-15 sudah diterapkan. CLI menolak owner redshift/gammastep/xiccd lain, memakai PID+starttime+command untuk menghindari PID reuse dan tidak memakai SIGKILL. Receipt yang prosesnya hilang tidak diakui sukses; recovery aman ialah memulai ulang sesi X. Angka gamma dari xrandr saja tidak dipakai sebagai proof restore LUT utuh.

EPP diterima operator dan PR #35 siap review, tanpa merge. GitHub native-controls, contracts dan GitGuardian PASS pada checkpoint penerimaan. Bat reboot dan wallpaper startx tetap pending sebagai proof terpisah.


## Lifecycle dan proof Night Light

`desired/host/zenbook/bin/malam` → `~/bin/malam` mode 0755. Dependency native `redshift` tercatat di `packages/native.txt`; canonical autostart menambahkan `"$HOME/bin/malam" auto &` tanpa mengubah shortcut/CLI lain. CLI menghasilkan config Redshift dan owner/log/lock hanya di `$XDG_RUNTIME_DIR/arch-blueprint/malam-*`; generated runtime bukan payload Git. Tidak ada konfigurasi temperatur atau mode manual yang disimpan lintas boot. Setiap startx memulai AUTO, manual ON/OFF mengganti mode sampai command berikutnya atau sesi X baru. Mode AUTO membaca jam lokal terus melalui loop bawaan Redshift, bukan hanya saat CLI dipanggil. Warm 4500K adalah target software, bukan pengukuran fisik panel.

Apply rekonstruksi: install native manifest lewat workflow paket existing, materialisasi CLI lewat workflow ~/bin existing, lalu canonical Openbox autostart. Dependency belum tersedia/akses X11 gagal/owner konflik menghasilkan UNAVAILABLE nonzero, tidak pura-pura aktif. CLI belum ditambah ke helpme sebelum operator menjawab berhasil. Query `malam` menampilkan mode/pilihan; on/off/auto saja, tanpa framework status baru.

Proof lokal 15 Oktober: 13 fixture/native dummy PASS. Dummy memvalidasi periode malam pada04/19/23 dan normal pada05/18 menggunakan TZ hanya untuk proses dummy, tanpa mengganti jam host. Live on mengubah LUT; off mengembalikan hash seluruh ramp CRTC persis sama dengan snapshot. Auto/off restore tepat dan auto berulang memakai PID yang sama. Pembaca `tests/x11-gamma-proof.py` hanya membaca LUT melalui libX11/libXrandr. Operator menjawab “berhasil”; helpme ditambah sesudahnya. Canonical/live/receipt final MATCH `sha256:629d484c1099f6057a63c21f9c07630883b3d4d7ccbf54039375b287466b3dff`.

Recovery snapshot: `/home/asyraf/.local/state/arch-blueprint/malam-deploy.nnmwpx0q` berisi autostart/helpme sebelum perubahan, identitas CLI sebelumnya absent, hash LUT sebelum, native proof dan hash file deployment. Recovery normal: `malam off` meminta Redshift berhenti dengan SIGTERM dan memulihkan ramp awal. Jika proses crash/hilang, CLI menolak reset buta dan meminta restart sesi X. Rollback file hanya sesudah hash cocok dengan deployment atau drift di-review: restore autostart/helpme dari snapshot, hapus live malam bila masih versi deployment, restore revision canonical sebelumnya, refresh receipt. Jangan memulihkan snapshot helpme di atas tambahan fitur yang lebih baru. Paket redshift lifecycle tetap milik pacman; jangan otomatis menghapus dependency milik fitur lain. Startx/jam nyata/resume tetap pending, bukan GREEN dari fixture.

## Persentase persiapan (perkiraan, 15 Oktober)

Sebelum Night Light: pemetaan100%; penerapan parity sekitar30% berdasarkan18 G murni dari61 baris relevan (68 total dikurangi7 N/N-V). Sebagian label G hanya hardware/topologi atau ownership; angka ini bukan bukti semua perilaku sudah selesai dan tidak dibobot menurut kesulitan. X tetap gap, tidak dihitung berhasil. Setelah Night Light/Eye Care diterima, dua baris fungsi hangat ini menjadi G runtime (sekitar33% dengan pembagi yang sama), tetapi startup/jam nyata/resume masih terbuka.

Persiapan clone→run→target siap sekitar75% adalah estimasi engineering, bukan hitungan tes PASS atau klaim executor sudah replay end-to-end. Canonical config/paket/scripts/recovery dan fresh baseline sudah banyak terbukti; final executor/replay, merge PR fitur, security closure dan proof target baru belum selesai. Private secrets/login tetap input eksternal; hardware berbeda perlu adaptasi. Jangan menandai target akhir GREEN hanya dari persentase.


CI Night Light pertama gagal di native dummy: Redshift Ubuntu menolak config dalam /tmp (`fopen: Permission denied`); 12 controller tests lewat dan Arch native/operator proof tetap diterima. Profil upstream v1.12 hanya mengizinkan path tepat ~/.config/redshift.conf. Fixture native-clock menggunakan path tersebut secara eksklusif dan tidak menimpa konfigurasi operator (skip bila file sudah ada); tidak menonaktifkan/mengubah profil keamanan runner. Hasil rerun harus dicatat sebelum CI dianggap GREEN.

Sumber pembeda CI: [profil upstream Redshift v1.12](https://github.com/jonls/redshift/blob/v1.12/data/apparmor/usr.bin.redshift.in) mengizinkan file config tepat, bukan file sebarang dalam subtree .config. Perbaikan pertama subtree saja belum cukup; revisi fixture memakai path tepat tanpa mengubah konfigurasi produksi Arch atau profil keamanan runner.

CI rerun pada2ec2197 kini GREEN: native-clock-lifecycle, contracts dan GitGuardian PASS. Perubahan hanya fixture config; implementasi runtime Arch tidak berubah. NumberPad corner UX telah dijelaskan operator; docs-only berikutnya memakai Issue #38.


NumberPad documentation-only: source/user helpme sama, seluruh teks lain dipertahankan. Snapshot helpme sebelum penambahan: `/home/asyraf/.local/state/arch-blueprint/helpme-numberpad.ft1kagh6`. Tidak ada perubahan driver, corner policy, gesture, firmware, service atau CLI baru. Touchpad pointer disable bukan keputusan yang sudah diterima.


## Lifecycle dan proof AI mic

Kontrak dipilih operator: `ai mic on/off` saja. ON membuat source `blueprint_mic_ai` (Mic AI / RNNoise CPU), menjadikannya default dan memindahkan capture yang sedang memakai mic asal. OFF mengembalikan mode pemilihan default sebelumnya (explicit atau automatic) dan capture ke mic asal. Capture internal selalu dipin ke mic fisik dengan dont-move/dont-fallback agar tidak mengikuti default virtual ke dirinya sendiri. Source fisik stereo dipilih dari default aktual; ID node bukan konstanta repo. Kamera/speaker AI dan aplikasi NPU lain menampilkan UNAVAILABLE karena belum diimplementasikan.

Provider sudah terpasang: native PipeWire1.6.9 + RNNoise LADSPA. Tidak menambah paket, service, autostart atau framework. Config sementara dibuat dari base filter-chain native dan satu module RNNoise di `$XDG_RUNTIME_DIR/arch-blueprint/ai-mic/filter.conf`; log/lock di direktori yang sama. Library dimuat dalam process PipeWire CPU, bukan NPU. Input filter passive; klien yang merekam Mic AI mengaktifkan graph. Jangan menyebut graph tersedia sebagai bukti kualitas peredaman.

`mic` existing tidak diubah: tetap mengontrol @DEFAULT_AUDIO_SOURCE@. Mic AI punya volume virtual sendiri (unity/100% saat aktivasi baru); gain fisik tidak dinaikkan/ditulis. ON berulang mempertahankan volume virtual yang telah dipilih dan PID yang sama. Mute asal dipasang di virtual lebih dulu, capture dipindahkan, baru hardware mute lama dilepas bila perlu. OFF membawa mute virtual/physical yang masih aktif ke mic fisik. Perubahan default oleh operator di luar ai dipertahankan. Source gain fisik tetap, sehingga pemilihan mic virtual tidak diam-diam mengubah amplifier gain hardware.

Karena pilihan default native WirePlumber disimpan antar-restart, undo receipt disimpan di `${XDG_STATE_HOME:-~/.local/state}/arch-blueprint/ai-mic/owner.json`. Ini generated recovery state, bukan payload Git atau saved-enabled preference. Receipt menyimpan original source/name/serial/configured choice, boot ID/core cookie dan PID/starttime. Setup yang belum mencapai ready tidak diakui ON. Reboot atau restart core tidak otomatis menjalankan AI; `ai mic off` memakai receipt untuk pemulihan logical default tanpa memakai ID lama. Bila mute terakhir tidak bisa dibaca setelah crash/restart, recovery membisukan source dan melaporkan `mic unmute` sebagai tindakan eksplisit berikutnya. Perubahan default di luar AI tetap dihormati. Mic asal hilang/serial berubah menghasilkan UNAVAILABLE dengan receipt tetap ada untuk review, bukan target salah.

Apply rekonstruksi: materialisasi `desired/host/zenbook/bin/ai` ke `~/bin/ai`0755 melalui workflow CLI existing; dependency sudah pada manifest native. Apply/verify runtime: `ai mic on`, `ai mic`, OBS A/B, `ai mic off`. Tidak ada boolean sukses jika plugin, graph, default/readback atau routing gagal. Persistent receipt dan runtime config/log tidak direkonstruksi dari repo.

Proof 15 Oktober:15 fixture PASS. Native ON memuat `/usr/lib/ladspa/librnnoise_ladspa.so`; default menjadi Mic AI dan kembali ke fisik pada OFF, configured automatic choice pulih, raw gain/mute awal sama, ON berulang PID sama. Client pw-record sementara mengalir ke null (tanpa file audio); route berubah fisik→AI→fisik. `mic37`, mute, initial-muted activation/unmute, serta pemulihan mute pada OFF terbukti. Default speaker/video tidak berubah. Operator menerima runtime setelah pertanyaan OBS A/B (“ai nya berhasil”). Latensi terukur dan restart nyata tetap pending. Canonical/live/receipt MATCH `sha256:3b57f034ffe169d1765561f3807388b3deb76ad6877244f8a4e0443d27aace86`.

Kegagalan native pertama: kandidat memakai path plugin absolut tanpa suffix; loader LADSPA menganggapnya nama dan tidak menemukannya. Default/gain/mute dipulihkan dan tidak ada node tertinggal (dibuktikan). Perbaikan mengikuti contoh terpasang dengan basename `librnnoise_ladspa`, serta menampilkan log native/exit code agar alasan gagal tidak kosong. Seluruh native proof di atas terjadi sesudah perbaikan. Percobaan probe awal tidak menemukan application.process.id pada node; probe diberi node.name unik lalu routing berhasil. Ini perbaikan harness, bukan bukti audio gagal.

Snapshot deployment/recovery: `/home/asyraf/.local/state/arch-blueprint/ai-mic-deploy.fcta0unt` berisi native-before.json, graph-before.json, CLI sebelumnya absent, kandidat gagal dan native-proof.json. Recovery normal `ai mic off`; sesudah crash/restart ikuti alasan UNAVAILABLE/recovery, periksa mic mute sebelum merekam. Rollback file hanya setelah identitas CLI cocok dengan candidate yang dibatalkan dan drift di-review, kemudian restore revision canonical, hapus file baru yang masih cocok dan refresh receipt. Tidak menghapus paket atau memodifikasi source default speaker. Jangan blind-restore graph-before.json ke live.

Uji operator OBS: satu input perangkat Default, filter noise suppression OBS dimatikan untuk A/B. Rekam~15detik raw (`ai mic off`), ulangi kalimat/noise sama dengan AI ON, lalu OFF untuk memeriksa mic normal kembali. Tidak mengubah volume di antara A/B. Noise harus berkurang, ucapan jelas/tidak terpotong. Operator menjawab berhasil; helpme ditambah sesudah penerimaan. Snapshot helpme sebelumnya: `/home/asyraf/.local/state/arch-blueprint/helpme-ai-mic.bazd5yv6`. Jangan menganggap jawaban ini bukti angka latensi atau restart nyata.

Gestures15October: reconciler config/service/client verify dan operator runtime A/B/C PASS. Observasi next-startx tetap terpisah; tidak ada CLI baru.

AI mic PR #41 CI PASS: routing-recovery, contracts, GitGuardian. Runtime diterima operator; tidak auto-merge.

Gestures [Issue #42](https://github.com/Asyraf2003/arch-blueprint/issues/42) accepted: operator menjawab “berhasil” pada3-jari show/restore/app switch dan4-jari next/previous desktop. Shortcut ditambah di INPUT / MEDIA helpme, tanpa CLI/config/service baru. Config/native service/client verify sudah PASS. Teks helpme selain sisipan tetap sama, canonical/live cocok. Backup `/home/asyraf/.local/state/arch-blueprint/helpme-gestures.4e9wkfbm`. Observasi restart sesi berikutnya belum diklaim dari uji runtime.

## Lifecycle dan proof keyboard auto

Keputusan operator: `kbd on/off` setelah koreksi operator; opsi2, auto setiap startx. Gelap level3, terang0. F4 mematikan auto dan mempertahankan level manual; auto baru aktif lewat perintah ON atau startx berikutnya. `kbd off` hanya menghentikan auto dan mempertahankan level saat ini. F4 mengatur LED. Ini mengganti kandidat awal `kbd auto on/off` yang memulihkan level lama ketika OFF; perintah lama tidak dipertahankan sebagai alias agar CLI hanya mengikuti pilihan terbaru. Tanpa argumen membaca mode/level/lux lalu pilihan/contoh. Tidak menambah wrapper manual/preset keyboard, paket atau system service.

Native ALS: satu IIO device bernama als, lux=(raw+offset)×scale; sample awal28×0.1=2.8lux bukan validasi ambang. Ambang awal≤10lux ON3,≥30lux OFF0; di tengah pertahankan level. Baca sensor per1detik, cek manual per0.1detik, tulis hanya saat target berubah. [ABI IIO](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-bus-iio) mendefinisikan lux setelah scale/offset. [ABI LED](https://github.com/torvalds/linux/blob/master/Documentation/ABI/testing/sysfs-class-led) menyediakan brightness/max dan poll brightness_hw_changed; initial ENODATA adalah kondisi normal. [asus-wmi upstream](https://github.com/torvalds/linux/blob/master/drivers/platform/x86/asus-wmi.c) membedakan perubahan dari tombol keyboard dengan write software. Sensor buffer/trigger tersedia tetapi tidak perlu diambil alih; tidak ada native LED trigger ALS pada probe ini.

Apply: materialisasi `desired/host/zenbook/bin/kbd`→`~/bin/kbd`0755 lewat workflow CLI existing dan satu block `kbd on &` di Openbox autostart canonical. Loop berjalan hanya selama sesi X yang sama. Receipt owner/session/PID/starttime/token, singleton locks dan log berada di `$XDG_RUNTIME_DIR/arch-blueprint/kbd`, tidak dalam Git atau preferensi persisten. STOP memakai pidfd setelah cek identitas, tanpa SIGKILL. Worker lain yang tidak cocok receipt tetapi memegang lock tidak ditimpa. Missing interface/provider/permission, owner hilang dan recovery gagal menghasilkan UNAVAILABLE/nonzero. Tidak mengubah trigger lain, F4, existing OSD/watcher atau GREEN media CLI.

Proof lokal15October:17 fixture PASS termasuk partial-write/readback rollback, sensor invalid, recovery gagal tetap UNAVAILABLE pada OFF, PID reuse/lock conflict, event firmware meski level sama, manual external/native-trigger takeover, serta X session baru tidak ditimpa restore lama. Native CLI final level1→ON3→OFF3 dan ON idempotent/PID sama PASS; external write2→MANUAL dan OFF mempertahankan2. Software LED write tidak salah dianggap F4 selama proof. Level awal3 dipulihkan, final AUTO aktif untuk uji operator. Hash vol/mic/OSD/watcher/rc.xml/helpme tetap sama. Operator kemudian menerima runtime short-CLI/ALS; helpme sudah ditambah sesudah penerimaan. Next-startx/resume serta uji area sensor tambahan masih terpisah, bukan GREEN dari fixture.

Backup `/home/asyraf/.local/state/arch-blueprint/kbd-auto-deploy.t0i0dbt0`: autostart.before, CLI sebelumnya ABSENT, before/deployed SHA256, native-proof-short-cli.json (semantik terbaru) dan native-proof.json (kandidat awal). Penghentian normal `kbd off` menjaga level aktual; SIGTERM/failure mencoba memulihkan snapshot jika masih dimiliki; manual F4 selalu tersedia. Owner crash/hilang tidak mengaku restore sukses; `kbd on` adalah aktivasi baru eksplisit dari level aktual. Rollback deployment: hentikan owner valid, review file drift/identitas, hapus hanya block baru dan CLI yang masih sesuai versi dibatalkan, refresh receipt. Jangan restore seluruh autostart lama menimpa fitur selanjutnya; runtime JSON bukan payload recovery untuk disalin ke mesin baru. Tidak mengubah firmware/UKI atau kernel sensor state.

- [x] Keyboard auto: CLI/startup/manual override dipilih operator.
- [x] Keyboard auto: implementasi canonical/live dan17 fixture/native proof di atas.
- [x] Keyboard auto: operator menjawab berhasil; respons cahaya dan on/off auto diterima. Uji area sensor lanjutan boleh menyusul.
- [x] Keyboard auto: append KEYBOARD AUTO paling bawah helpme setelah penerimaan operator, output sebelumnya tetap prefix utuh.
- [ ] Keyboard auto: observasi next-startx dan resume nyata.

Keyboard runtime diterima operator (“berhasil”, `kbd on` berhasil dan sensor merespons cahaya). Operator memahami ON/OFF hanya mengatur auto, lampu manual lewat F4; tidak meminta wrapper brightness. Ini bukan klasifikasi sumber cahaya matahari/lampu: ALS hanya membaca illuminance. KEYBOARD AUTO ditambah paling bawah helpme setelah penerimaan; canonical/live sama dan seluruh output sebelumnya dipertahankan sebagai prefix. Backup helpme: `/home/asyraf/.local/state/arch-blueprint/helpme-kbd-auto.nnsffezb`. Next-startx/resume dan pemetaan lokasi sensor masih observasi terpisah, tidak diklaim dari uji runtime.

## Kamera AI: kandidat live, belum GREEN operator

- [x] Operator: satu kontrol global `ai kamera on/off`; default ON tiap startx, kamera fisik dibuka hanya saat aplikasi memakai input. OFF gambar normal, bukan mematikan kamera.
- [x] Pakai OpenCV/NumPy/FFmpeg existing, model PPHumanSeg pinned beserta license/SHA256. Pemrosesan CPU dua thread, bukan NPU; tidak memasang plugin OBS/NCNN.
- [x] Native dependencies manifest132 entries; DKMS main/LTS dan UKI payload verify PASS tanpa upgrade kernel.
- [x] Broker+model di `~/bin`/`~/bin/.ai`; public ai dispatch dan Openbox hook deployed, canonical/live/receipt cocok.
- [x]24 broker +10 ownership recovery +17 AI mic/dispatch fixtures PASS; real demand events, actual FullHD mode switch, raw release dan known-owner crash recovery PASS.
- [x] Exact-device RGB private group, IR root ownership apply/verify -> full original ACL/rule rollback/readback -> reapply PASS. PAM/Howdy config tidak diubah. Root IR read bukan face-auth proof.
- [x] Real Chromium getUserMedia memilih satu-satunya Camera AI secara default, FullHD live track tetap sama selama ON/OFF/ON;75 displayed frames/2.5s per fase; close -> IDLE/release PASS. Angka displayed frames bukan FPS inference/latensi.
- [x] Installed OBS V4L2 private source menerima93 real frames dan hanya menawarkan Camera AI; tidak mengubah profil/scene operator. Visual GUI/quality belum dinilai.
- [ ] Konkurensi: dua reader FFmpeg dapat EBUSY (satu60frames, satunya0). Pertanyaan operator pending: cukup satu aplikasi sekali waktu atau wajib OBS/browser bersamaan. Tahan perluasan implementasi sampai jawaban. Repeated DTS pada null muxer juga dicatat sebagai gap timestamp/startup compatibility.
- [x] Screenshot OBS operator ditinjau: gambar/efek tampil, tetapi sebagian wajah, hoodie/bahu dan tangan ikut blur. Ini defect kualitas, bukan penerimaan GREEN.
- [x] Preprocessing sesuai pinned upstream (max input error5.96e-8); output Softmax/probability. Current mask langsung probability alpha, upstream argmax setelah resize dua kelas. Hipotesis awal kabut ini kemudian didahului bukti engine NEW/CLASSIC; threshold tidak dapat memulihkan bahu yang salah diberi skor~0.001.
- [x] Operator memberi2ON+2OFF; raw OFF comparison membuktikan engine NEW/CLASSIC berbeda pada model/input sama (bahu~0.001 vs~0.999 foreground). Tidak perlu screenshot raw tambahan.
- [x] Fix bounded: OpenCV5 CLASSIC CPU eksplisit,4 classic signature; missing CLASSIC pada5+ menolak AUTO. Model/mask/CLI/paket/native policy tetap.26broker+10ownership+17mic tests PASS; real classic synthetic FullHD PASS.
- [x] Reload broker idle dengan mode OFF operator dipertahankan; helper canonical/live/receipt cocok dan native ownership/IR verify PASS.
- [x] Retest dua screenshot baru memperlihatkan wajah/bahu/lengan utuh, defect setengah badan hilang. Masih halo tepi jari/sebagian sofa tajam; operator meminta blur lebih lembut seperti bokeh, transisi lebih rapi.
- [ ] Selesaikan A/B/C visual blur/normal/source-close, kualitas tepi objek, shutter dan latensi yang dirasakan sebelum helpme.
- [ ] Next-startx/resume dan Howdy authentication setelah policy baru.
- [ ] Tambah kamera paling bawah helpme dan integrasi host reconcile hanya setelah kontrak kamera diterima/terbukti. Belum append, belum klaim universal GREEN.

Routing: ordinary apps kini hanya dapat membuka RGB melalui Camera AI. Root tetap dapat membuka IR untuk Howdy; pengguna bersudo bukan security sandbox. Kamera USB lain tidak disentuh. Aplikasi yang menyimpan `/dev/video0` atau pilihan kamera fisik lama dapat gagal dan perlu membuka ulang/memilih Camera AI; tidak ada klaim path tersebut ditransparankan. Kecocokan semua aplikasi/semua pemakaian bersamaan belum terbukti.

Lifecycle: broker X-session menjalankan worker idle dan baru FFmpeg/RGB ketika private loopback client event aktif. AI default ON untuk X-server baru; repeated start pada sesi sama tidak menimpa OFF manual. ON/OFF bertukar mode pada source yang sama. Runtime owner/token/request/locks/log ada di XDG_RUNTIME_DIR; PID/starttime/script/X identity dijaga. Kernel node bisa hidup lebih lama dari worker, sehingga generated undo receipt di user state menyimpan boot/UID/script/rdev/name. Explicit ON hanya membersihkan orphan miliknya setelah pembaca ditutup; foreign/live/busy node ditolak UNAVAILABLE. Model dan metadata ada di Git, receipt/log/preferensi generated tidak.

Rekonstruksi memakai package manifest dan workflow CLI/Openbox existing, lalu:

```bash
python -B desired/host/zenbook/camera/reconcile.py apply
python -B desired/host/zenbook/camera/reconcile.py verify
```

Apply memerlukan pemakai physical ditutup; backup full ACL + native rule sebelum mutate, group tanpa anggota login, target exact onboard IDs saja. TTY apply memerlukan hook Openbox sudah dimaterialisasi. Tidak ada service sistem baru. Kamera belum dimasukkan host aggregate karena penerimaan runtime belum selesai.

Recovery normal efek: `ai kamera off` tetap mengirim gambar normal. Hentikan known broker internal dengan `~/bin/zenbook-camera stop` setelah aplikasi ditutup bila perlu rollback deployment. Native ACL/rule rollback memakai snapshot terakhir di CURRENT_STATE; guard boot/device/rule/hash dan full readback, tidak menghapus paket/group/aset atau mematikan aplikasi asing. Snapshot ini generated dan tidak portable lintas boot. Untuk deployment rollback tinjau hash CLI/hook/aset, restore revision sebelum kamera tanpa menimpa fitur lebih baru, lalu refresh receipt; paket tetap lifecycle pacman.

Proof lokal (metadata/log saja, tidak ada file gambar/video) dan snapshot deployment ada di CURRENT_STATE. Native private-group FullHD ~24–27.5 worker FPS pada trial singkat; itu bukan benchmark latensi atau proof kualitas. Harness OBS pertama salah memakai properties tanpa source context, lalu salah mengharapkan label tanpa bus suffix; actual native source+93frames membuktikan provider, bukan kualitas visual. [Source OBS32.2.2](https://github.com/obsproject/obs-studio/blob/32.2.2/plugins/linux-v4l2/v4l2-input.c) memerlukan context source pada properties. Pertanyaan uji operator sudah dikirim; helpme menunggu jawaban berhasil.


Perbaikan engine CPU (15Oktober): OpenCV5 AUTO memilih engine baru. Pada dua gambar OFF dari operator, model/input yang sama memberi class agreement hanya~83–85% antara NEW dan CLASSIC; bahu yang nyata terlihat diberi foreground~0.001 oleh NEW dan~0.999 oleh CLASSIC. Source loader kini memaksa engine klasik pada5+, backend OpenCV/target CPU, tanpa mengganti model/mask atau menambah paket. API klasik tersedia di headers/library terpasang; ini bukti lokal untuk model/version ini, bukan laporan bug upstream yang sudah diakui. OpenCV4 menggunakan signature native lamanya;5+ tanpa CLASSIC menampilkan UNAVAILABLE, bukan diam-diam AUTO.

Raw comparison sudah cukup dan tidak boleh diminta ulang hanya karena file screenshot kemudian dihapus/diganti. Retest terbaru memakai ulang nama Screenshot2.png/Screenshot.png dan terlihat jauh lebih baik, tetapi masih ada halo tipis/sofa leakage. Operator menilai perbaikan segmentasi maju, tetapi blur terlalu berat/kasar; target lanjut ialah bokeh potret lembut dan transisi rapi. Helpme tetap menunggu penerimaan operator. Snapshot helper/recovery dan numeric proof ada di CURRENT_STATE. Foto tetap di luar Git.26broker+10ownership+17mic tests PASS; native classic model synthetic FullHD PASS; native permissions verify tetap PASS. Reload dilakukan idle dengan mode OFF dipertahankan, tidak mengubah konfigurasi OBS.


Koreksi efek portrait: operator menolak blur yang terlalu berat dan meminta bokeh lembut dengan transisi orang/latar yang rapi. Kandidat berikut telah dimaterialisasi: nominal blur FullHD~10px (sebelumnya~48px), mask dibimbing tepi gambar melalui guidedFilter existing, dan background-only weighted/normalized blur mencegah warna baju/kulit menyebar menjadi halo. Model/engine/CLI tetap; tidak menambah paket/service. [Primitive upstream guided filter](https://github.com/opencv/opencv_contrib/blob/4.x/modules/ximgproc/include/opencv2/ximgproc/edge_filter.hpp) tersedia di OpenCV terpasang; bila hilang worker menolak UNAVAILABLE sebelum READY.

- [x]29broker+10ownership+17mic tests PASS (56total); uji warna latar dekat orang tetap netral, foreground opaque tetap, bentuk latar besar tidak dihapus, missing edge provider failclosed.
- [x] CLASSIC/model synthetic FullHD6frame PASS; warmed~21–26ms di blank input, bukan benchmark FPS/latensi kamera.
- [x] Deploy idle, OFF manual operator dipertahankan, native permissions/model verify dan CLI receipt PASS. Snapshot recovery di CURRENT_STATE.
- [ ] Uji operator kandidat baru: kelembutan bokeh, rambut/bahu/jari, halo/tepi berkedip saat bergerak, OFF tetap gambar normal. Pertanyaan sudah dikirim. Belum helpme/host aggregate.


Umpan balik kandidat bokeh: operator menyatakan gaya sudah OK, minta sedikit lebih tebal (+20%) dan mengatasi latar yang sempat jelas saat kamera diputar. Video bergerak langsung, mask yang terlihat terlambat; tidak ada timer1detik pada kode karena inferensi untuk frame yang sama dilakukan setiap frame. Ini gap kestabilan/klasifikasi mask, bukan proof antrean video. Operator memilih wajah tetap tajam, perbaikan mask saja; full-frame blur/freeze/black fallback tidak dipilih. Model mengenali semua orang sebagai foreground, sehingga tidak ada janji privacy barrier.

- [x] Perubahan sigma2.5->3.0 (~10->12pxFullHD) canonical,29broker tests PASS.
- [x] Reload tweak sesudah source OBS idle, ON manual dipertahankan; live~12px. Canonical/live/receipt dan native model/ownership/IR verify PASS;696e739 CI all PASS. Snapshot di CURRENT_STATE.
- [x] Rekaman OFF dan ON diberikan operator dan dianalisis offline per frame; jangan meminta ulang. OFF `2026-10-15 16-21-57.mp4`, ON `2026-10-15 16-22-34.mp4`.
- [ ] Uji runtime tweak dan kestabilan mask sebelum helpme. Model kandidat berikut mengganti PPHumanSeg, tanpa paket/service/native permission baru.

## Perbaikan mic WhatsApp dan kamera terlambat — 15 Oktober

Operator: OBS mic bagus, tetapi VC WhatsApp menangkap piring/percakapan kafe dan suara sendiri agak teredam. Graph live menunjukkan Brave memakai Mic AI. Pemrosesan tambahan WhatsApp/browser masih hipotesis, bukan sebab yang sudah terbukti. RNNoise mengurangi noise, bukan pemisahan identitas pembicara; percakapan orang lain dapat tetap lewat. Jangan menaikkan gate agresif dan mengorbankan suara OBS yang diterima.

- [x] Mic: threshold tetap50%, grace500→150ms, retroactive lookahead100→0ms, DryMix0. Kontrol native dibaca kembali; filter PID/routing/default/gain/mute tetap sama, stream Brave tidak diputus. Fresh activation menggunakan nilai eksplisit yang sama.21 regression PASS termasuk undo partial tuning dan penolakan node asing. Ini menghapus buffer lookahead yang dikonfigurasi, bukan bukti perbaikan end-to-end100ms. [Dokumentasi provider RNNoise](https://github.com/werman/noise-suppression-for-voice) menjelaskan threshold/grace/lookahead.
- [ ] Mic: retest WhatsApp versus OBS setelah tuning; suara sendiri, piring dan percakapan latar. Tidak mengubah AEC/AGC browser atau volume hardware tanpa bukti.
- [x] Bluetooth AZ15: awalnya A2DP aptX output, mic mono publik exposed, tetapi AI masih mengambil analog laptop. Setelah riset Windows, operator memilih otomatis mengikuti headset saat mic dipakai, kembali musik ketika capture selesai, kembali input native saat headset terputus. Implementasi/proof terbaru di bawah; batas stereo-only/pinned adalah histori.
- [x] Wired dihubungkan lebih dulu: output Headphones terdeteksi, input analog stereo tetap node/port sama dan Mic AI tetap terhubung/default. Tidak ada port mic lain atau ALSA selection control yang exposed. Ini belum menentukan kapsul fisik headset/laptop. Tidak mengubah gain/mixer.

Keluhan kamera terpisah: suara tiba sebelum gambar saat VC. Model tiap frame tetap harus selesai sebelum frame itu dikirim. Pekerjaan capture bisa berjalan bersamaan dengan pemrosesan; mengirim gambar mentah dahulu akan membocorkan latar dan tidak memenuhi AI ON.

- [x] Banding479 sampel30Hz dari video OFF setelah scene setup~8s: median inferensi PPHumanSeg15.68ms versus Selfie4.65ms. Beberapa false-positive jendela/baju membaik secara visual, tetapi kandidat masih salah; fraksi foreground/agregat bukan annotated accuracy/privacy proof.
- [x] Kandidat pinned [Google Selfie Segmenter landscape float16/1](https://storage.googleapis.com/mediapipe-models/image_segmenter/selfie_segmenter_landscape/float16/1/selfie_segmenter_landscape.tflite),250177bytes, SHA490e9ea734313e0de10fa0cd9e3c6133e36ea4db2b7a49bde9ef019f72796b8e, Apache-2.0. Loader TFLite OpenCV CLASSIC/CPU existing; RGB0..1,256×144, output probability1×1×144×256. Missing loader/engine/guidedFilter/checksum menolak UNAVAILABLE, tanpa raw fallback. [Model card Google](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20MediaPipe%20Selfie%20Segmentation.pdf) juga mencatat batas gerakan cepat/jari/multiple people.
- [x] Capture reader satu thread menguras pipeline terus, satu slot frame lengkap terbaru. AI lambat membuang frame lama; tidak menyimpan histori atau antrean tak terbatas. Model/efek tetap pada frame yang sama, bokeh~12px dipertahankan. FFmpeg memakai low-delay/nobuffer/flush; queue_ms/processing_ms/drop metadata dicatat lokal.32 broker +10 ownership fixtures PASS termasuk actual slow-producer/consumer terbaru, cleanup thread dan error tidak mengirim stale frame.
- [x]120 input FullHD dari video OFF: inference+bokeh+konversi warna median25.0ms/p9528.0ms/max32.5ms. Tidak menghitung exposure/decode/queue/write/network/display; bukan bukti sinkron A/V call.
- [x] Reload native ketika IDLE, descriptor/owner/identity guard, ON dipertahankan. Model baru/metadata/license/helper cocok canonical/live, native ownership/IR-root verify PASS. PPHumanSeg lama di backup/Git, dihapus dari live setelah proof kandidat. Snapshot dan langkah recovery di CURRENT_STATE.
- [x] Trial native FullHD ON1800frames/60.12s, OFF90frames/3.01s, ON90frames/3.01s; final ON/IDLE dan raw RGB released. ON median queue0.9ms/p951.6ms; processing+colorspace+write median19.6ms/p9521.6ms. RSS setelah warm239408→213392KiB, tidak menunjukkan pertumbuhan terus dalam satu menit. Ini telemetry lokal setelah decode, bukan exposure/call A/V atau jaminan stabil berjam-jam. Helper/model/receipt sama;63 regression tests PASS. Snapshot metadata tanpa media ada di CURRENT_STATE.
- [x] Defect timestamp startup ditemukan: frame hitam idle berulang membawa timestamp103s lama (`sustain_framerate` diaktifkan set-caps). Nonaktifkan+readback pada FD output milik broker, black idle diperbarui100ms tanpa membuka RGB. Reload idle mempertahankan ON.180 packet native terbaru/6.51s: timestamp awal segar, zero nonincreasing PTS, median interval33.1ms. Max525ms adalah startup kamera fisik; bukan bukti latensi call. Snapshot timestamp/receipt terbaru di CURRENT_STATE. Satu menit RSS di atas sebelum refinement timestamp; tidak mengklaim durasi lebih panjang.
- [ ] Uji operator call: putar kamera, ketajaman orang/tepi, sedikit lebih tebal, suara terhadap gerak bibir/tepuk tangan. Jangan klaim A/V atau durasi berjam-jam GREEN dari benchmark singkat.
- [x]15Oktober20:18 remote listener WhatsApp via AZ15 mengonfirmasi suara/gambar sinkron dan blur tampil. Ini menutup keluhan sync untuk call tersebut; belum menutup kualitas/motion/FPS/semua aplikasi, sehingga kamera belum helpme/host aggregate.

Backup mic `/home/asyraf/.local/state/arch-blueprint/ai-mic-tune-deploy.wx83q6v8`, model/queue kamera `/home/asyraf/.local/state/arch-blueprint/camera-low-latency-deploy.6xbrmsgp`, timestamp `/home/asyraf/.local/state/arch-blueprint/camera-timestamps-deploy.flcfkhd8`. Recovery berurutan: tutup pembaca, validasi PID/hash/mode/drift, stop known owner; snapshot timestamp kembali ke helper a4a532..., snapshot model/queue kembali ke942516... beserta model/metadata/license lamanya. Atomic materialization dan start dengan mode sebelumnya, verify native+refresh CLI receipt. Jangan salin owner JSON atau seluruh autostart lama. Media/hasil analisis tetap privat di user state, tidak di Git. Model tidak menggunakan NPU. Helpme lama dipertahankan; kamera belum append/host aggregate sampai diterima.

## Mic headset otomatis — kandidat live, menunggu uji suara

[Microsoft Classic Audio](https://learn.microsoft.com/en-us/windows-hardware/drivers/bluetooth/bluetooth-classic-audio) menjelaskan Win11 memakai HFP ketika input headset/Communications dibuka dan A2DP pada kondisi lain. Ini perpindahan profil, bukan bukti Windows selalu memilih kapsul mic yang benar atau semua headset mendapat ASUS AI. [WirePlumber native Bluetooth settings](https://pipewire.pages.freedesktop.org/wireplumber/daemon/configuration/settings.html) sudah menangani capture demand/release; [smart filter](https://pipewire.pages.freedesktop.org/wireplumber/policies/smart_filters.html) menyediakan target perangkat dan targetable virtual input. Memakai primitive existing, tanpa paket/service/CLI baru.

- [x] `ai mic on/off` tetap. Mic AI tetap default. Filter smart menargetkan **publik** `Audio/Source` dengan `bluez5.loopback=true`; tanpa BT, normal native best-target fallback ke laptop. Capture passive; mic tidak aktif hanya karena headset terhubung. Format mono/stereo diverifikasi dari props/EnumFormat; remix/resample native, bukan menjadikan transmisi HFP berkualitas stereo.
- [x] Probe untargeted ditolak: mengambil sumber HFP internal sementara, menyebabkan profile cycling. Tidak dipasang ke public CLI. Setelah smart public target, AZ15 tetap mSBC saat8s capture dan kembali aptX saat release. Recovery default/gain/mute terbukti.
- [x] Kandidat public dipasang saat tidak ada app capture. Native6s mono AZ15→RNNoise→stereo48k virtual:1835008bytes dibuang, tidak disimpan. Same-PID repeated ON, mic37/mute/unmute, OFF memindahkan open capture ke physical dengan mute dipertahankan, fresh ON kembali AI masih muted, explicit unmute/100; raw gain/mute tetap. Capture ditutup→A2DP.
- [x] Operator putus BT: native input berpindah ke laptop dengan PID/default sama. Tersambung lagi: input kembali ke public AZ15 baru (serial1332→2214), PID sama, idle A2DP. OFF/ON setelah origin berubah tetap PASS tanpa menulis identitas lama. Putus–sambung ini saat idle; kontinuitas panggilan aktif belum diklaim.
- [x]29 fixture mic PASS: mono format tanpa channel prop, auto input/recovery, source internal/ambigu ditolak, server/serial guards, origin sementara unmuted, later manual default, gain/mute dan kontrak lama. Script canonical/live/receipt cocok; detail snapshot di CURRENT_STATE.
- [x]3b866aa pushed, semua CI PASS (routing-recovery, ownership-and-recovery, contracts, GitGuardian), Issue #40/PR #47 diperbarui. Saat operator mulai memakai Brave, graph aktual membuktikan Brave→Mic AI→public AZ15, mSBC aktif. Uji Chromium tambahan dilewati sebelum launch supaya tidak mengganggu; tidak meminta repeat routing/close call. Ini bukan penerimaan kualitas suara.
- [ ] Uji operator WhatsApp/OBS: Default/Mic AI, ON/OFF suara sendiri/noise, kembali musik setelah capture ditutup. Pertanyaan sudah dikirim. Jangan menambahkan helpme baru atau menandai regresi WhatsApp selesai sebelum laporan.
- [ ] **FAILED BT voice20:17–20:21:** suara kadang jelas kadang patah/teredam/tidak dimengerti, percakapan latar masih lewat, suara memantul. Operator menegaskan memakai BT headset. Routing aktual Brave→Mic AI→AZ15/mSBC benar; native routing proof bukan kualitas. Pertanyaan penentu: sama headset/call OFF20–30s versus ON, serta siapa mendengar suara siapa berulang. Jangan memperketat gate global, mengganti codec/volume, atau memasang AEC sebelum sebab dibedakan. Error transport log20:15/20:16 mendahului laporan dan dapat berasal dari tes putus–sambung; belum penyebab terkonfirmasi.
- [x] A/B operator20:23–20:26 pada AZ15: OFF suara dinilai100%, ON~60%, jelas disebut teredam bukan sekadar volume rendah; ON noise tidak terdengar. Ini ukuran subjektif, bukan gain/dB terukur. Jalur AI terlibat; belum membedakan gate versus denoiser/codec/browser DSP. Echo direction masih belum dijawab, tidak meminta ulang A/B yang sudah diberikan.
- [ ] Diagnostic berikut: RNNoise tetap ON, extra VAD gate50→0, gain/mute/routing tetap. Ini menguji gate, bukan menjamin voice60→100 atau menghapus spectral attenuation. **Belum diterapkan:** pemeriksaan owner menolak karena proses filter sudah hilang, mic Bluetooth terputus, hanya analog laptop berjalan; receipt undo masih ada. Operator diminta reconnect bila siap/beri tahu VC selesai. Tidak diam-diam memulihkan default/mute atau restart perangkat saat laptop capture aktif. Tidak ada tuning/code baru dari laporan ini; canonical default tetap50.
- [ ] **Interupsi suara hilang sesudah BT OFF:** probe terbaru tidak menemukan owner/node/proses AI; default sudah analog laptop. Hardware mic mute/27%, speaker unmuted100%, Brave playback ada tetapi capture mic tidak ada. Jadi bukan bukti efek masih terikat BT. Guarded unmute laptop sudah dilakukan atas permintaan pemulihan, volume/default tetap dan AI OFF; no audio capture. Tunggu uji operator tombol mic WhatsApp/Default dengan BT tetap OFF. Hilangnya proses/filter/browser input belum terjelaskan; normal idle hotplug proof bukan continuity di tengah call. Uji gate/reconnect ditunda sampai suara dasar pulih. Detail recovery/proof di CURRENT_STATE, tidak mengklaim perbaikan hotplug permanen.
- [x] Operator kemudian melaporkan direct-PC mic sangat bagus; probe bersamaan membuktikan **AI ON**, Brave→Mic AI→analog laptop, kedua source running/unmuted, owner valid435441. Audibility/jalur laptop+AI pulih dan diterima lagi; jangan meminta reopen/browser/laptop A/B ulang atau mengubah settingnya. Ini bukan penutupan active-unplug defect.
- [ ] BT+AI tetap gap kompatibilitas: same-BT raw OFF jelas versus AI ON teredam menunjukkan interaksi AI path dengan suara headset/codec/browser, belum proof hardware rusak atau AI bebas masalah. [Provider RNNoise](https://github.com/werman/noise-suppression-for-voice) juga menjelaskan denoiser dapat salah mengklasifikasi suara mic sebagai noise. Jangan mengubah tuning laptop yang bagus demi BT; gate0 hanya kandidat diagnostic BT terpisah, belum diterapkan.
- [ ] Beberapa BT headset sekaligus, aktif hot-unplug continuity, next-boot/core restart belum dibuktikan. Wired kapsul masih ambigu; tidak membuat UI/script pemilihan yang belum diminta. RNNoise bukan isolasi identitas pembicara.

`ai mic` menampilkan INPUT_SOURCE aktual `(AUTO)` dari graph link milik filter yang PID/core-nya valid. Missing/ambiguous/internal input menghasilkan UNAVAILABLE. OFF memulihkan preferensi native sebelumnya, mempertahankan pilihan default manual lebih baru, membawa mute ke input pemulihan yang identitasnya diverifikasi; physical origin lama tidak disentuh setelah disconnect/replacement. Receipt lama tanpa follow masih memakai recovery pinned sebelumnya. Undo receipt generated, tidak disalin ke Git/mesin baru.

Backup `/home/asyraf/.local/state/arch-blueprint/ai-mic-follow-deploy.pf40rorx`: helper/config/owner/source before dan native deployment/routing/unplug/reconnect/reconnected-OFF-ON proof. Rollback: tutup app capture, cek drift/hash/controller/source/core, OFF known owner, restore helper lama lalu buat ulang pinned filter hanya pada input fisik yang tersedia; bawa preferensi undo native, jangan menyalin PID/runtime lama. Jika origin hilang atau muncul app baru, hentikan recovery dan diskusikan, jangan memutus stream asing. Provider lifecycle tetap PipeWire/WirePlumber; konfigurasi runtime dibangkitkan oleh CLI, tidak perlu restart daemon.

## Keputusan lanjut: tuning speaker OEM

- [x] Operator menunda persiapan/uji BT; laptop+AI diterima. BT voice dan active-unplug tetap OPEN/DEFERRED, tidak diklaim selesai.
- [x] CLI dipilih operator: `audio on/off`; tanpa preset angka. OFF melepas fitur. Tujuan memaksimalkan tuning Dolby OEM yang dapat diterjemahkan, bukan EQ musik/film generik.
- [ ] Periksa konversi XML exact unit, batas pemetaan dan output speaker-only. Renderer Atmos Windows tetap tidak dibuktikan di Linux.
- [ ] Issue/branch/PR; proof DSP terisolasi, lifecycle/recovery, gain/mute/routing lama tetap.
- [ ] Uji operator ON/OFF; helpme baru setelah diterima.

### Tuning speaker: analisis tersimpan, ditunda selama meeting

[Issue #48](https://github.com/Asyraf2003/arch-blueprint/issues/48). Operator memilih `audio on/off`, kemudian meminta ganti fitur karena sedang meeting. Belum ada CLI/filter/config audio live yang dipasang atau diaktifkan.

- XML SHA2568487b7bfeca9f246924325a60cf82f6d617ed4e696e2e64272a9b9e61f747598; FIR hasil awal SHA256bf3296e84e8d341b66faefa264cf1d043cc6f0345068b842d9a2b4ed323b7240.
- XML hanya mempunyai endpoint internal_speaker/normal; profil dynamic dipakai untuk konversi awal Balanced. Bukti exact ALC294/subsys10431584 berasal dari repo PC, bukan XML laptop lain.
- Converter MIT [speaker-tuning-to-easyeffects](https://github.com/antoinecellerier/speaker-tuning-to-easyeffects/tree/edfe4e0040cc41b2793581be1922fe79036e4f2c), pinned edfe4e0040cc41b2793581be1922fe79036e4f2c. Perintah `dolby_to_pipewire.py XML --profile dynamic --variant balanced --prefix Zenbook --output-dir TEMP --target-sink alsa_output.pci-0000_63_00.6.analog-stereo --no-activate --no-color`. Inspeksi kode mendahului eksekusi; tidak menjalankan perintah restart yang dicetak converter.
- Build memakai NumPy existing2.5.4 dan SciPy1.18.1 dalam venv sementara `/tmp/zenbook-audio-build`; bukan instalasi paket sistem/runtime. Hasil sementara `/tmp/zenbook-audio-generated`, log `/tmp/zenbook-audio-conversion.log`.
- Port awal: FIR audio-optimizer + IEQ10%, PEQ bell534Hz -8dB, low-shelf430Hz +4dB, high-pass70Hz, shelf10kHz +5dB kiri saja sesuai XML, dialog~+1.9dB2.5kHz, regulator6/20band, volmax+3.4dB, final limiter. Koreksi FIR converter melaporkan deviasi0.03dB; ini internal design check, BELUM native audio/quality proof.
- Autogain/companion DRC tidak lengkap dan default bypass; virtual-bass experimental tidak diaktifkan. Tidak mengklaim Atmos renderer, surround stereo ekuivalen, zero latency, atau kualitas Windows sudah tercapai.
- Existing PipeWire1.6.9/WirePlumber0.5.18/LSP-LV2 1.2.35/Calf0.90.9 tersedia. `lv2info` belum ada; converter schema-validation dilewati secara eksplisit, jadi output BELUM verified. Native isolated proof tetap diperlukan; jangan memasang ke daemon.
- Causal routing boundary: speaker dan jack kabel sama-sama sink analog-stereo, active_port saat probe=analog-output-headphones. Smart-target node.name saja dapat menerapkan koreksi speaker pada headset kabel; wajib port-aware bypass atau primitive native setara sebelum deployment. Tidak memilih ulang port/default, volume80%/unmuted dan Brave playback tidak diubah.
- [ ] Lanjut setelah meeting: native isolated DSP/stereo/peak/latency, port-aware lifecycle/recovery, operator speaker A/B, baru helpme setelah penerimaan.

### Kandidat non-audio saat meeting

- [x] Touchpad pointer toggle: operator memilih “Tidak perlu; lewatkan”. Tidak membuat `pad`, NumberPad/gesture tidak diubah.

- [x] Mode pesawat ditolak: operator memilih wifi/bt existing sudah cukup. Tidak membuat radio.
- [x] External display: read-only RandR hanya eDP-1 connected; HDMI/semua DP disconnected. Prasyarat monitor belum tersedia.
- [x] Target Mode dipilih: `fokus on/off`. Default OFF, uji visual setelah meeting; implementasi/proof awal di display X11 terisolasi. Tidak memakai gamma/brightness sehingga owner malam/light tetap.

## Target Mode `fokus on/off` — kandidat 16 Oktober

[Issue #50](https://github.com/Asyraf2003/arch-blueprint/issues/50). Operator memilih perlu, CLI `fokus on/off`, kemudian tersedia penuh untuk uji. Default OFF, tidak autostart. Native X11 overlay 55% hitam hanya di luar frame aktif pada layar utama; input-shape kosong agar klik lewat. Bukan gamma/brightness, tidak mengubah malam/light. Picom dipakai on-demand bila belum ada compositor; tidak menambah service.

- [x]9 tes ownership/geometry PASS, termasuk PID reuse/foreign/session dan partition tanpa gap/overlap.
- [x]10 native synthetic-display checks PASS: piksel active tetap, outside~45%, klik/focus, move/resize/fullscreen, ON idempotent, OFF restore, foreign compositor retained, kehilangan compositor→cleanup/UNAVAILABLE, worker SIGKILL→own compositor mati, file apply/verify/rollback + drift refusal. `/tmp/fokus-native-gechs733/proof.json`.
- [x]Provider Picom13-2 dipasang (+libconfig/libev); intent native manifest. Xvfb test binary hanya diekstrak ke temporary, bukan paket runtime baru. Belum menjalankan compositor di layar operator.
- [x]File live apply/verify + CLI receipt MATCH; FOKUS=OFF. Backup dan hash di CURRENT_STATE; operator A/B/C sudah dikirim. Push/PR berikut.
- [x]Operator A/B/C menjawab berhasil. TARGET MODE appended paling bawah helpme, old output exact prefix PASS; host aggregate files-only ditambahkan. PR #51 CI PASS.

Source/helper/deployment lifecycle: `desired/host/zenbook/fokus/README.md`. Build helper native ke `~/bin/.fokus`, script `~/bin/fokus`; binary/runtime owner receipt bukan Git. Tuning Dolby #48 kembali setelah iterasi fokus; BT voice tidak diam-diam diklaim selesai.

## Audio OEM kandidat live — 16 Oktober

- [x]CLI operator `audio on/off` satu tuning, tanpa angka; default OFF. Source XML SHA/pinned converter/batas tahap lengkap di `desired/host/zenbook/audio/README.md`, graph/FIR/license/provenance canonical. Tidak perlu Windows/converter/SciPy untuk rekonstruksi.
- [x]12 tests provenance/port/codec/identity/file recovery PASS.6 native nodes/324 LV2 controls schema PASS. Private DSP finite, L440/R880Hz terpisah, limiter peak0.891250014 (−1dBFS),140544frames48k. Bukan proof respons Windows identik/latensi call.
- [x]9 native PW/WP private policy checks PASS: speaker filter link, idempotent, simulated headphone bypass/removal, speaker re-entry/relink, other output bypass, OFF target Props unchanged, failure/provider cleanup, killed worker cleanup, initial headset no DSP. Simulated port evidence bukan actual plug/unplug.
- [x]File apply/verify live PASS, AUDIO=OFF; backup/proof metadata di CURRENT_STATE. Tidak ada restart/service/paket audio baru atau gain/mute/default writes.
- [ ]Operator speaker listening A/B + physical jack C; pertanyaan sudah dikirim.
- [x]Speaker A/B diterima “kereenn, nicee”; OEM SPEAKER TUNING appended bottom helpme dengan prefix lama tepat, aggregate files-only. Physical jack C masih menyusul, tidak ditandai selesai.

Audio publication: [PR #52](https://github.com/Asyraf2003/arch-blueprint/pull/52), CI provenance-port-ownership/GitGuardian PASS. Operator memilih ON; graph aktual Spotify→DSP→speaker terbukti, default speaker/Mic AI tetap. Kualitas masih menunggu laporan operator, jangan meminta ulang aktivasi.

## Keyboard timeout dipilih — 16 Oktober

- [x]Operator: perlu30 detik tidak mengetik→lampu mati; mengetik→kembali mengikuti ALS. CLI tetap `kbd on/off`, F4 tetap manual/stop auto.
- [ ]Native keyboard-only activity (bukan gerakan mouse), tanpa menyimpan kode/teks tombol, lifecycle X11 dan perubahan session.
- [ ]Proof isolated + apply/verify/recovery/operator, append helpme hanya sesudah diterima.

### Keyboard timeout kandidat live

[Issue #53](https://github.com/Asyraf2003/arch-blueprint/issues/53), branch feat/zenbook-kbd-timeout based on #52.

- [x]Existing kbd memakai native libXi/XInput2; hanya header event RawKeyPress/Release, tidak pernah meminta keycode/teks/cookie payload. Tidak ada log tombol, proses/service/paket tambahan.
- [x]30s no typing→0; typing→ALS target. Hysteresis10/30lux terpisah dari idle0 agar wake tidak kehilangan target sebelumnya. F4/manual override/off-preserves-level/startx auto tetap.
- [x]21 lifecycle fixtures PASS;4 native XI2 checks pada Xvfb private PASS, termasuk mouse/button bukan typing, key/modifier reset, missing displayUNAVAILABLE. Tidak mengirim input ke X11 operator.
- [x]Guarded live upgrade old AUTO preserving3, new AUTO3/0lux; canonical/live/receipt MATCH, backup/proof di CURRENT_STATE.
- [x]Operator30s/mouse/wake/F4 menjawab “ok bisa”. KEYBOARD TYPING TIMEOUT appended bottom helpme, old output exact prefix PASS. [PR #54](https://github.com/Asyraf2003/arch-blueprint/pull/54).

Recovery: pakai kbd off yang memvalidasi PID/starttime/script/token dan mempertahankan level. Review drift terhadap deployed hash, restore hanya kbd.before dari snapshot (bukan runtime owner.json), kemudian kbd on bila auto sebelumnya dipilih; verify/readback dan refresh CLI receipt. Jika F4/manual berubah selama recovery, jangan melawan level manual. Tidak menyalin autostart/helpme lama secara keseluruhan.

E-Reading berikutnya: usulan `baca on/off`, menunggu kebutuhan operator dan verifikasi jalur warna yang tidak mengganggu malam/fokus.

## E-Reading `baca on/off` diterima — 16 Oktober

[Issue #55](https://github.com/Asyraf2003/arch-blueprint/issues/55). Operator “berhasil, nyaman” untuk A/B/C.

- [x]Native CTM INTEGER32/18word S31.32, grayscale RGB rows sama/white sum tepat1. Bukan gamma brightness atau profil Splendid OEM. Mata rantai CTM didokumentasikan [kernel KMS](https://www.kernel.org/doc/html/latest/gpu/drm-kms.html); data RandR/Xlib diverifikasi native.
- [x]Exact snapshot sebelum apply, readback, OFF bit-identical; session/EDID/custom-owner/drift checks. Shared CRTC dengan external clone menolak agar tidak mengubah layar lain. Default tidak autostart, tanpa daemon/paket.
- [x]11 fixtures PASS; native ON/idempotent/OFF raw property PASS, seluruh gamma LUT hashes dan brightness tidak berubah. Malam bisa tetap hangat pada grayscale.
- [x]E-READING appended bottom helpme dengan old output exact prefix; snapshot/proof dan hash di CURRENT_STATE.

Rekonstruksi: CLI canonical→~/bin/baca mode755 melalui materialisasi CLI existing, verify status/native/operator. Tidak ada asset/config/receipt yang harus disalin dari mesin lama. Receipt snapshot hanya di XDG_RUNTIME_DIR/arch-blueprint/baca; jangan commit/copy ke sesi atau panel lain. Recovery runtime `baca off` hanya bila identity dan currentCTM masih cocok. Jika pemilik lain mengubah CTM, UNAVAILABLE dan diskusikan konflik; jangan reset buta. Recovery file: setelah OFF dan cek drift/hash, hapus CLI baru bila rollback ke revision sebelum fitur, lalu refresh CLI receipt; jangan menghapus snapshot saat warna belum pulih. Observasi startx/resume nyata tetap terpisah.

Next: pilihan final operator1GB (`vram 2`); request diterima, aktif512MiB sampai reboot. Tunggu proof efektif boot berikut dan acceptance.

## UMA controller `vram 1..5` — 16 Oktober

[Issue #57](https://github.com/Asyraf2003/arch-blueprint/issues/57). Operator menerima CLI angka dan bertanya rekomendasi untuk non-game. Request1GB sempat teramati, operator sempat kembali512MiB, lalu memperjelas pilihan final1GB (`vram 2`); agent setter/readback berhasil. Pilihan final ini mengungguli pilihan512MiB terdahulu.

- [x]Discover card dynamically dengan DMI exact/AMD1002:1902/ASUS1043/amdgpu, tepat1device. Validasi daftar512MB/1/2/4/6GB exact sebelum setter; jangan hardcode card1 atau indeks dari laptop lain.
- [x]No args membedakan setting firmware dan mem_info_vram_total efektif. Proof deployment awal setting1/512MiB dan aktif512MiB MATCH tanpa write agent. Observasi awal request1GB/aktif512MiB PENDING_OR_MISMATCH; setelah keputusan sementara512MiB native request/active MATCH; keputusan final1GB diterapkan dengan request1GB/aktif512MiB PENDING. Journal ACCEPTED_REBOOT_REQUIRED tetap bukan proof retensi boot berikut. Kernel readback setelah setter adalah requested index, bukan memory runtime; [kernel UMA](https://www.kernel.org/doc/html/latest/gpu/amdgpu/driver-misc.html#uma-carveout) dan amdgpu_device.c menjadi referensi.
- [x]13 fixtures PASS: pending allocation, journal-before-write, same-choice no rewrite, partial/write/readback failure + bounded recovery, foreign state refused, next-boot effective proof, symlink/unknown interface/changed boot refused. File-only apply/status native dan CLI receipt MATCH; backup di CURRENT_STATE.
- [x]Pilihan final operator “1GB — vram2”; agent menjalankan vram2 dan request1GB diterima. Proof private di CURRENT_STATE.
- [x]Actual native request/readback final: index1/1GB accepted; aktif tetap512MiB. Tidak ada reboot atau perubahan RAM aktif dalam boot ini.
- [x]Native postboot proof terbaru: request/aktif1024MiB MATCH, VERIFIED_AFTER_BOOT. Boot dilakukan operator, tidak ada reboot agent.
- [x]Canonical intent final1GiB di desired/host/zenbook/vram/README.md; apply eksplisit, tidak replay otomatis.
- [ ]Acceptance CLI operator, kemudian append helpme dengan gap next-boot eksplisit.

Lifecycle: firmware ATCS menyimpan request; tidak ada config daemon/systemd/boot-arg baru dan tidak replay otomatis setiap boot. CLI melakukan sudo-n tee native hanya bila nilai berubah. Journal private XDG_STATE_HOME/arch-blueprint/vram/last-request.json memuat sebelum/request/boot/device/options hash SEBELUM write; bounded recovery hanya jika identitas dan current index masih sesuai request, bukan foreign update. RECOVERY_FAILED tidak disembunyikan. Recovery software adalah pilihan nomor sebelumnya, lalu reboot; menghapus script/clone tidak membatalkan firmware. Jika firmware setting mencegah boot, gunakan opsi UMA/default setup firmware bila tersedia, atau prosedur recovery perangkat ASUS; jangan menjamin Linux rollback dapat berjalan sebelum OS boot. Snapshot/journal hardware-specific tidak dipindah ke mesin baru; rekonstruksi mematerialisasi CLI lalu explicit approved preset saat native identity cocok.

Rekomendasi konteks non-game: baseline512MiB belum terbukti kurang;1GB juga masuk akal tetapi mengambil tambahan512MiB RAM sistem. Angka ini dedicated carveout, bukan maksimum seluruh memori GPU: [amdgpu GTT](https://docs.kernel.org/gpu/amdgpu/driver-core.html#memory-domains) memungkinkan akses RAM sistem. Naikkan bila kebutuhan aplikasi terbukti; jangan menjanjikan browser/VC/blur CPU lebih cepat. [AMD PA-280](https://www.amd.com/en/resources/support-articles/faqs/Pa-280.html) menjelaskan default Auto dan kasus game tertentu, tetapi cakupannya desktop dan bukan sumber default UM3406GA.

## Hotspot `hotspot on/off` — 16 Oktober

[Issue #59](https://github.com/Asyraf2003/arch-blueprint/issues/59). Operator perlu hotspot; setiap ON menanyakan nama/password, Enter mempertahankan nilai tersimpan. Nama awal zenbook; password pilihan operator hanya disimpan lokal di NetworkManager, tidak dalam Git. Rekonstruksi tanpa profil meminta password lokal pada ON pertama; tidak ada auto-on.

- [x]Readonly hardware proof: AP dan managed+AP satu kanal didukung; uplink sekarang2.4GHz channel1. Advertised capability bukan proof forwarding.
- [x]Native packages iw/dnsmasq ditambahkan; existing python-gobject dicatat dependency. dnsmasq.service tetap disabled/inactive; NM owns DHCP/DNS/NAT.
- [x]CLI canonical/live,15 fixtures PASS: no-TTY/invalid input before mutation, Enter reuse, private no-secret journal, idempotence, partial creation/activation/udev failure, interrupt cleanup, foreign origin/phy/boot/ifindex refusal, failed cleanup explicit, reconfiguration preserves uplink.
- [x]Native libnm API/profile serialization/metadata guard PASS; initial getter incompatibility fixed before AP creation.
- [x]Native udev boundary proof: reason71 initially unmanaged, settles managed; NM scan mode/MAC change handled by original creation MAC + ifindex. No unmanaged-policy rewrite, no NetworkManager restart.
- [x]Native ON→sameON→OFF→ON: AP/interface lifecycle, profile retention, current channel and main uplink/default route preserved. NM NAT exists. Phone association + DHCP lease observed.
- [x]Initial HP internet failure explained by Docker FORWARD DROP, not missing Wi-Fi association. Native DHCP/NAT/forwarding were present.
- [x]Bounded fix: exactly2 tagged DOCKER-USER permissions for AP subnet/current uplink and established-related replies, receipt before writes, exact cleanup on OFF. Foreign custom rules refused. Global DROP/container/Tailscale rules unchanged.
- [x]Private native network namespace HTTP proof: blocked-before/works-after/blocked-after-OFF; idempotence, foreign chain and DROP preserved. No live namespace test packets.
- [x]Live forwarding fix readback: exactly2 owned rules, all other iptables rules unchanged, AP not restarted, uplink unchanged. Proof paths/hash in CURRENT_STATE.
- [x]Operator sesudah fix menjawab “wifi jalan”: internet runtime diterima.
- [ ]Post-fix physical OFF/ON C belum dikonfirmasi eksplisit; jangan menyimpulkan dari jawaban singkat.
- [x]HOTSPOT appended paling bawah helpme sesudah operator menerima internet; output lama exact prefix, receipt refreshed. Backup dan hash di CURRENT_STATE.
- [ ]Real next-boot/startx, suspend/resume,5GHz/Ethernet and Docker-restart observation; fixtures do not close these.

Lifecycle/apply/verify/disable/recovery and native private profile ownership are in `desired/host/zenbook/hotspot/README.md`. 6GHz and no-IR/DFS channels return UNAVAILABLE; no regulatory override. Existing wifi/bt semantics unchanged. Removing CLI alone does not stop AP or erase native credentials. Docker policy retained: see [official Docker forwarding guidance](https://docs.docker.com/engine/network/firewall-iptables/#allow-forwarding-between-host-interfaces).

## SmartConnect otomatis — keputusan16Oktober

[Issue #61](https://github.com/Asyraf2003/arch-blueprint/issues/61). Operator meminta cek jaringan tersimpan yang dapat dipakai lalu pindah otomatis ke sinyal lebih kuat, tanpa CLI baru. Menyetujui>=15 poin selama2 pemindaian baru, cooldown5menit dan fallback jika internet gagal. Secara eksplisit mengizinkan perpindahan saat hotspot ON; AP perlu dijeda/dipulihkan pada kanal baru, dengan risiko VC/HP terputus sesaat yang sudah disampaikan.

- [x]Official NM autoconnect hanya memilih ketika device tidak aktif; tidak mengganti active profile. Priority saja bukan padanan fitur yang diminta.
- [x]Native libnm/PyGObject dan connectivity checker tersedia, enabled; current IPv4 FULL. No new package prerequisite.
- [x]Fresh scan accepted/completed:5 saved infrastructure profiles,9 cached APs, hanya1 saved profile cocok AP visible. Dua jaringan lain yang disebut operator tidak terlihat dengan SSID yang sama; profile tidak hidden/band/BSSID/device locked. Riwayat tersimpan tidak berarti AP saat ini tersedia.
- [ ]Implement bounded hidden helper/native timer and files-only lifecycle; no extra public CLI/framework.
- [ ]Fixture selection/scan freshness/manual takeover/rollback/hotspot coordination proof.
- [ ]Real two-network handover, internet fallback and hotspot recovery proof; prerequisite second visible eligible saved Wi-Fi.
- [ ]Default automatic enablement/reconstruction proof and operator acceptance; no helpme entry for this automatic-only feature.

### Koreksi SmartConnect setelah Wi-Fi kedua terlihat

Operator menghubungkan manual5GHz dan meminta pelajari “DNA” Windows11; kebutuhan bukan semata RSSI. Fresh scan sekarang menunjukkan dua saved valid AP: current5GHz5805MHz signal95/max advertised1170Mbps, other2.4GHz2412MHz signal100/max advertised130Mbps. Current negotiated rx/tx173.3Mbps/−53dBm. Angka advertised/PHY bukan hasil speedtest internet. Gap “hanya satu jaringan terlihat” sebelumnya telah tertutup, bukan alasan probe riwayat lagi. Hotspot interface saat observasi sudah absent; jangan otomatis ON untuk menormalkan snapshot lama.

Sumber resmi dan batas interpretasi:
- [MyASUS Device Settings](https://www.asus.com/support/faq/1045651/): best available signal + prioritas known mobile hotspots; tidak memublikasikan bobot algoritme/benchmark throughput. Bukti model tetap capability-map UM3406GA yang sudah ada.
- [Windows Connection Manager](https://learn.microsoft.com/en-us/windows-hardware/drivers/mobilebroadband/understanding-and-configuring-windows-connection-manager): pilihan manual/prioritas/konektivitas berbeda dari routing metric; bukan janji auto internet tercepat.
- [WLANProfile autoSwitch](https://learn.microsoft.com/en-us/windows/win32/nativewifi/wlan-profileschema-wlanprofile-element): pindah ke preferred-list lebih tinggi, tidak berlaku pada koneksi manual; scan berlebihan dapat mengganggu trafik/daya.
- [Windows11 WiFiCx CONNECT](https://learn.microsoft.com/en-us/windows-hardware/drivers/netcx/oid-wdi-task-connect): host RSSI ordering dengan driver boleh reorder. [ROAM](https://learn.microsoft.com/en-us/windows-hardware/drivers/netcx/oid-wdi-task-roam) boleh mempertahankan AP, [quality hints](https://learn.microsoft.com/en-us/windows-hardware/drivers/ddi/dot11wificxtypes/ne-dot11wificxtypes-wdi_connection_quality_hint) membatasi scan/roam tak perlu untuk latency. Ini bukan WindowsPhone policy atau ASUS router band-steering.

Keputusan pemilih final dibuka kembali: usulan Linux mempertahankan manual healthy connection; pengganti saat putus/no-internet/quality drop berkelanjutan, mempertimbangkan band/capability dan sinyal, tanpa speedtest rutin. Alternatif literal strongest RSSI disampaikan operator. Belum ada helper/timer/service SmartConnect diimplementasikan/diaktifkan. Original persetujuan hotspot boleh terputus selama perpindahan tetap ada, tetapi restore harus mematuhi kanal/regulatory: jangan berpura-pura AP5GHz no-IR/DFS bisa disiarkan.

### Rancangan efisien sesuai klarifikasi operator

Operator meminta analisis tambahan hanya ketika ada alternatif yang relevan: standalone mobile hotspot/cafe tidak perlu dibandingkan; pasangan jaringan rumah boleh dipilih otomatis. Ini menggantikan pertanyaan binary RSSI-terkuat vs stabilitas sebelumnya, bukan persetujuan mesin speedtest atau model ML.

| Konteks | Rancangan perilaku |
|---|---|
| Profil standalone/mobile/cafe | NetworkManager native; tidak ada timer/analisis tambahan. Tidak menganggap semua jaringan terlihat layak menggantikan koneksi ini. |
| Grup peer rumah, hanya satu kandidat fresh | Tetap di koneksi yang tersedia; tidak mencoba-coba profil lain. |
| Grup peer rumah, dua kandidat fresh | Pertimbangkan internet/kestabilan/sinyal memadai/band dan kemampuan;5GHz tidak dikalahkan hanya karena2.4GHz sedikit lebih kuat RSSI. PHY/advertised rate bukan internet throughput. |
| Jaringan gagal atau kualitas grup turun terus | Evaluasi terbatas, hysteresis/cooldown, validasi kandidat dan fallback; bukan pindah karena satu pembacaan. |

Grup harus eksplisit melalui native profile metadata/local intent, bukan ditebak dari SSID/nama/lokasi atau semua riwayat. Proposed minimum topology: [NetworkManager dispatcher](https://networkmanager.dev/docs/api/latest/NetworkManager-dispatcher.html) hanya memicu pekerjaan native ketika konteks berubah; timer/oneshot terbatas hanya saat group aktif, proses keluar setelah cek. Reuse [NM wireless scan/cache/LastScan](https://networkmanager.dev/docs/api/latest/gdbus-org.freedesktop.NetworkManager.Device.Wireless.html); tidak menganggap cached AP lama sebagai fresh. Tidak ada model AI, daemon Python global, speedtest berkala atau scan agresif tambahan saat standalone. Penghematan aktual RAM/daya belum diukur; tidak menjanjikan0biaya atau deteksi kandidat baru seketika. Tidak ada implementasi/enablement/live handover SmartConnect pada checkpoint desain ini.

### SmartConnect implementasi dan aktivasi untuk uji posisi

Operator mengizinkan aktif otomatis/default tanpa CLI dan akan menguji5GHz↔2.4GHz dengan berpindah posisi; laporan bisa menyusul sambil pekerjaan independen dilanjutkan. Proposal desain sebelumnya sudah ditindaklanjuti, bukan status latest “belum diimplementasikan”.

- [x]Helper/policy canonical→~/bin/.wifi-smart,3 unit native user systemd dan root dispatcher; tidak ada model AI/paket baru/daemon resident. Native profile/password dan wifi existing unchanged.
- [x]Grup rumah saja: timer60s accuracy10s; standalone/mobile/cafe mematikan timer tambahan. Gate saat user-manager startup dan NM up/down/connectivity events; root hanya memicu user service.
- [x]Fresh NM evidence/hysteresis: settle120s, cached<=90s, explicit scan>=120s interval bila stale,2fresh scans/15point margin/min35;5GHz usable bonus mulai55, bukan throughput measurement. Switch cooldown300s, failed peer backoff900s.
- [x]Journal-before-mutation, boot/UUID/activation-path/device/config hashes, manual/radio takeover refusal, bounded original connection/Internet/hotspot restoration. Existing hotspot lifecycle/lock/credentials/owned forwarding reused; unsupported no-IR/DFS/6GHz candidate refused before AP pause.
- [x]16 policy/failure tests dan7 deployment/reconstruction/recovery tests PASS. Installed-libnm/current connectivity/hash/hotspot coordinator API proof PASS. Fresh aggregate reconstruction enables default; existing deployment only verifies, preserves manual disable and running handover, refuses incomplete/drifted files.
- [x]Native files apply/verify + default automatic enable PASS; first strict state0700 guard caught0755 parent without network write, fixed owned parent/reapplied; service SETTLING success then exits MainPID0. Synthetic non-group gate stops timer; root dispatcher restores timer for current group, network activation unchanged.
- [x]Resource observation: readonly0.114s/~39MiB peak transient RSS; service no-op+postcheck~0.257CPU seconds/~18MiB peak cgroup-accounted memory; worker exits. Not a measured battery saving or real handover cost.
- [x]Operator location/handover/Internet report “berhasil”; native journal06:32:56 SWITCHED/Internet verified/cooldown300s corroborates actual handover. Host aggregate includes accepted reconstruction; native existing reconstruction PASS without network mutation. Entri WI-FI SMARTCONNECT yang sempat ditambahkan dihapus sesuai koreksi operator: fitur murni otomatis tidak masuk helpme. Seluruh bantuan sebelumnya kembali persis; canonical/live/receipt diverifikasi.
- [ ]Actual failure fallback/hotspot-on handover, next boot/logout and standalone physical session observations remain separate. Sudden-kill unfinished journal fails/stops checks for discussion; no blind network/AP takeover.

Apply/verify/enable/disable/rollback and exact resource/selection limitations: desired/host/zenbook/wifi-smart/README.md. Original absent-files backup and latest materialization proof are in CURRENT_STATE. TaskFirst selected automatic without CLI across common calling apps, no per-app setup; provider/classification/congestion proof is separate #63. No additional traffic rules installed.

Progress snapshot16October: about50% of relevant parity domains have a working Linux scope. The prior count was30 primary-G rows out of59 relevant (68 total minus9 N-prefixed), with3 additional mixed G rows not counted as full closure; UMA postboot proof now closes its native effective-allocation gap. Rows overlap (e.g. Eye Care/Night Light) and some G labels retain lifecycle/quality gaps, so this is a rough checklist coverage estimate, not a percentage of all Windows11 or a claim of full clean-rebuild proof.

### TaskFirst — panggilan saat jaringan sibuk (#63)

- [x]Operator memilih perlu: utamakan panggilan/meeting saat koneksi dipakai bersamaan. Ini menutup gap use case pada capability map, bukan proof implementasi.
- [x]Read-only native boundary: MT7922/mt7921e, root `noqueue`, default `fq_codel`; AP terkait melaporkan WMM/WME=yes. Debugfs mac80211 AQM mengekspos4096flow, limit8192, quantum300, backlog0 pada sampel idle. Tidak ada perubahan parameter/debugfs/network atau rekaman payload.
- [x]Bedakan existing native queueing dari fitur tambahan: [mac80211 TX](https://github.com/torvalds/linux/blob/v7.0/net/mac80211/tx.c) sudah mengandung FQ/CoDel; [pemilihan WMM](https://github.com/torvalds/linux/blob/master/net/mac80211/wme.c) memakai klasifikasi DSCP. Root `noqueue` bukan alasan untuk menambah antrean baru secara otomatis. Kapabilitas kode upstream tidak membuktikan seluruh jalur aplikasi saat ini sudah mendapat prioritas.
- [x]Operator memilih otomatis tanpa CLI untuk semua aplikasi panggilan umum (Telegram/Zoom/Meet/WhatsApp dll.), tanpa setup aplikasi satu per satu. Jangan membuat `qos` atau mengulang pertanyaan pemilihan aplikasi.
- [ ]Buktikan marking/klasifikasi panggilan aktual dengan metadata terbatas dan titik kemacetannya. [WebRTC config](https://webrtc.googlesource.com/src/+/refs/heads/main/media/base/media_config.h) mengizinkan DSCP secara default di upstream, tetapi bukan bukti aplikasi/browser/site mengirim marking yang sesuai. Jangan naikkan prioritas seluruh browser, semua UDP atau semua443.
- [x]Persyaratan aplikasi dipisahkan dari policy umum: [Google Meet QoS guidance](https://knowledge.workspace.google.com/admin/meet/meet-qos-best-practices) meminta alasan kemacetan dan penanganan end-to-end sebelum menambah QoS; [Zoom DSCP](https://support.zoom.com/hc/en/article?id=zm_kb&sysparm_article=KB0066617) menjelaskan marking/provisioning tersendiri. Tidak ada klaim satu rule otomatis menjamin semua aplikasi/jaringan. Pertanyaan uji bebas aplikasi+download sudah dikirim, tidak perlu setup per-app.
- [ ]Pilih mekanisme terkecil setelah gap terbukti. [CAKE upstream manual](https://github.com/iproute2/iproute2/blob/main/man/man8/tc-cake.8) membedakan Diffserv/FQ dari shaping ber-rate; unlimited bukan pengendali bottleneck WAN otomatis dan estimator autorate tidak mengukur link setelahnya. PHY Wi-Fi bukan kecepatan internet. Jangan membatasi jaringan/cafe atau menambah daemon berdasarkan angka tebak.
- [ ]Jika perlu pengaturan baru: canonical/apply/verify, ownership dan OFF/recovery; uji terisolasi sebelum live, pertahankan SmartConnect/hotspot/network native.
- [ ]Operator membandingkan call+download dengan kondisi yang setara, lalu dokumentasikan acceptance/recovery. TaskFirst otomatis tanpa CLI: tidak ada entri helpme, termasuk setelah berhasil. Synthetic queue test bukan proof kualitas panggilan atau kendali bandwidth perangkat lain.

Belum ada CLI/deployment/enablement TaskFirst; tahap ini menemukan apa yang sudah tersedia dan apa yang benar-benar perlu ditambah.

#### Uji panggilan + download,16Oktober

Operator mengonfirmasi siap uji dan kemudian download dijeda, panggilan tetap aktif. Brave playback/capture native running. Kualitas suara/video belum bisa dinilai operator, jadi belum ada acceptance TaskFirst.

| Ukuran | Download aktif | Download dijeda, call tetap aktif |
|---|---:|---:|
| Gateway RTT avg/max |51.250/83.307ms|3.500/12.483ms|
| Public RTT avg/max |88.962/118.222ms|37.397/43.804ms|
| ICMP loss tiap target |0/8|0/8|
| Trafik masuk teramati |~44.2Mbps TCP/IP,20s|~0.947Mbps seluruh link,4s|

Sampel20.002s113379paket, kernel capture drop0; seluruh TCP/UDP teramati DSCP0, terpisah dari4ICMP kontrol DSCP48. Pembacaan hanya10byte awal header jaringan dan agregat; tidak ada payload/alamat/rekaman media disimpan. FQ native sebelum/sesudah tidak mencatat overflow/overmemory, backlog0 pada endpoint; ini tidak meniadakan antrean AP/router. Data menunjukkan tambahan jeda berkaitan dengan beban, bukan kepastian lokasi kemacetan, kapasitas WAN atau jitter panggilan. Saat download dijeda upload masih~24.2Mbps; baseline ini bukan idle dan bukan eksperimen semua variabel tetap.

Proof private taskfirst-load-proof.p3epvevf/aggregates.json; tidak ada perubahan QoS fisik/paket/service baru. Koreksi probe: bare `ss` adalah CLI screenshot existing; gunakan `/usr/bin/ss` untuk jaringan dan sertakan socket UDP unconnected. Hasil awal “idle tidak ada UDP” bukan bukti valid. Jangan mengubah CLI screenshot.

Kandidat CAKE flow isolation/autorate dinilai di namespace lokal dengan trafik sintetis DSCP0 sebelum memilih implementasi; tidak boleh mengubah rate laptop berdasarkan angka throughput sampel atau menyebut hasil fixture sebagai kualitas VC nyata.

#### Pilihan adaptif dan hasil primitive

Operator menetapkan **harus adaptif tanpa pengaturan per-Wi-Fi**, tetap tanpa setup aplikasi/CLI. Static per-profile bandwidth tidak dipilih.

Private netns fixture20Mbps, antrean512KB, satu TCP download dan UDP echo DSCP0 (18detik,6detik warmup):

| Mekanisme | TCP terukur | UDP RTTp95 |
|---|---:|---:|
| Tanpa tambahan antrean di client |19.06Mbps|200.06ms|
| Kernel CAKE autorate-ingress |7.95Mbps|1.65ms|
| CAKE fixed18Mbps, kontrol pembanding |16.97Mbps|0.84ms|

Hasil bukan network/VC laptop: menunjukkan fairness kernel dapat membantu aliran kecil, tetapi kernel autorate di fixture ini terlalu mengurangi throughput; tidak dipasang live. Semua namespace/proses fixture dihapus dan interface host/qdisc Wi-Fi tetap. Modul ifb/sch_cake bisa tetap loaded, tanpa paket baru atau sysctl/firewall fisik. [Upstream cake-autorate](https://github.com/lynxthecat/cake-autorate) menyediakan feedback load/latency namun meminta min/base/max bandwidth dan beberapa proses; tidak langsung memenuhi policy tanpa angka per-Wi-Fi. Selanjutnya uji feedback RTT/load dan perubahan kapasitas terisolasi sebelum menyatakan kandidat aman.

#### Prototipe feedback adaptif — proof, belum runtime

- [x]Skrip bukti opt-in `tests/proof-taskfirst-native.py`, bukan daemon/CLI produk. Native root run selesai dan cleanup PASS; tanpa root menolak UNAVAILABLE/nonzero. Tidak dipasang ke bin/system atau CI otomatis.
- [x]Feedback hanya RTT/load; tidak diberi angka kapasitas router atau profil aplikasi/Wi-Fi. Saat kapasitas sintetis berubah20→8→28Mbps, mean RX pada window yang telah menyesuaikan18.619/7.542/25.708Mbps, mean RTT feedback5.435/8.789/5.845ms. Ini windowed link rate, bukan TCP average seluruh durasi.
- [x]Canonical repeat72detik(5detik warmup):3350/3350 UDP diterima; RTTavg8.830/p95~36.643/max~99.478ms. Mean TCP15.468Mbps mencakup tiga kapasitas berbeda, sehingga tidak dibandingkan langsung dengan static20Mbps. Ada transient latency saat adaptasi; belum berarti panggilan sempurna.
- [x]Canonical static controls:19.063Mbps/p95~201.441ms tanpa shaping;6.992Mbps/~2.105ms kernel autorate;16.966Mbps/~0.855ms fixed18Mbps control. Hasil ini menguatkan alasan tidak memakai kernel autorate langsung, bukan memilih static policy yang sudah ditolak operator.
- [ ]Busy-start/RTT baseline: counterexample deterministik membuktikan controller belum memenuhi startup saat sibuk. Dengan calibration+6sample RTT200ms dan trafik20Mbps, extra_ms tetap0/rateNone/tidak ada koreksi. Mock run/clock,0network command, proof private busy-start-counterexample.json. Temuan disampaikan ke operator; tahan deployment dan perbaiki akuisisi baseline/fallback otomatis. Kegagalan/blocked ICMP tetap gap terpisah; jangan deploy seolah sudah aman.
- [ ]Upload/bidirectional/multi-flow, route/roaming/VPN/hotspot coexistence, idle resource/battery cost.
- [ ]Worker minimum + ownership/journal/foreign-qdisc guards, safe unlimit/bypass saat data gagal, apply/verify/recovery/reconstruction; baru kemudian uji live/operator. Belum ada unit/controller produk. TaskFirst tidak memerlukan entri helpme karena otomatis tanpa CLI.

Private aggregate/source/summary: taskfirst-load-proof.p3epvevf/canonical-fixture*. Skrip canonical dipertahankan untuk eksperimen yang bisa diperiksa ulang; jangan mengaktifkannya sebagai service atau memperluas proof sintetis menjadi klaim semua aplikasi panggilan.

#### Pengendali dan lifecycle minimum

Implementasi terpisah di `desired/host/zenbook/taskfirst/`: `feedback.py` hanya keputusan RTT/load, `native.py` transaksi CAKE/IFB, `helper` worker sistem, dan reconciler files-only. Ini bukan aplikasi AI/klasifikasi nama program; flow fairness dan pembatasan antrean membantu aliran kecil dari aplikasi apa pun, tanpa menjamin identifikasi semua call atau aliran di dalam VPN/tunnel. DSCP yang sudah ada tetap dihormati melalui diffserv4; tidak memaksa seluruh browser/UDP menjadi voice.

Kernel autorate sendiri tidak memadai pada proof di atas, sehingga adaptasi kontinu memerlukan satu worker native systemd. Tidak ada paket baru, framework, speedtest, konfigurasi per-Wi-Fi/per-app atau public CLI. Root-owned helper/modul berada di `/usr/local/libexec/arch-blueprint-taskfirst/`, unit di `/etc/systemd/system/blueprint-taskfirst.service`; jangan menjalankan script user-writable sebagai root. iproute2/iputils tersedia melalui native `base`; Python sudah dependency runtime yang ada.

Worker hanya mengikuti default route MT7922/mt7921e dan fingerprint aktivasi NetworkManager. Penggantian aktivasi melepas transaksi lama dan mulai ulang pengukuran, tanpa mengubah profile/routing/firewall/hotspot. Idle: pemeriksaan3detik, tanpa ping; trafik>=0.5Mbps mengaktifkan sampling aktif~0.5detik. Satu ICMP kecil ke1.1.1.1 per sampel, bukan pembacaan payload/rekaman atau tes kapasitas. RTT tak tersedia berarti bypass/unlimit, bukan sukses palsu. CAP/performa pada tunnel dan jaringan yang memblokir ICMP tetap terbatas.

Startup yang sudah sibuk memakai probe kausal singkat: turunkan sementara arah trafik berat ke60% hasil pengamatan; pertahankan hanya jika RTT membaik dalam batas6detik. Jika tidak membantu, unlimit dan jeda percobaan60detik. Bila delay tidak membaik setelah koreksi saat berjalan, juga unlimit. Naikkan kapasitas bertahap bila delay rendah; tidak menjanjikan0spike atau bandwidth maksimum setiap saat. Ini belajar dari trafik saat ini, bukan angka tetap/PHYrate yang dianggap WAN capacity.

Transaksi hanya di atas native root `noqueue`, tanpa qdisc/filter asing. IFB unik, private root0700 journal-before-write di `/run/arch-blueprint-taskfirst/`, boot/netns/ifindex dan snapshot qdisc/filter menjaga ownership. Rate/cleanup mencatat state sebelumnya/target sebelum mutasi; stop/ExecStopPost menghapus antrean milik sendiri dan mengembalikan noqueue. Drift/foreign takeover ditolak, tidak dihapus. SIGKILL di celah setup sebelum receipt selesai bisa memerlukan review; antrean setup masih unlimited, jangan hapus jurnal secara buta. Service tidak restart loop setelah kegagalan.

Maintenance/reconstruction eksplisit (bukan CLI pengguna):

```sh
python desired/host/zenbook/taskfirst/reconcile.py apply
python desired/host/zenbook/taskfirst/reconcile.py verify
python desired/host/zenbook/taskfirst/reconcile.py enable
# OFF: stop + owned cleanup, matikan autostart:
python desired/host/zenbook/taskfirst/reconcile.py disable
# Recovery setelah menilai root journal/native state:
sudo /usr/bin/python -B /usr/local/libexec/arch-blueprint-taskfirst/helper recover
# File rollback hanya tanpa drift, memakai BACKUP hasil apply:
python desired/host/zenbook/taskfirst/reconcile.py rollback BACKUP
```

Apply hanya menyalin file/snapshot dan daemon-reload; enable baru menyalakan otomatisasi. Disable/rollback tidak mengubah koneksi, default route, firewall atau kredensial. Update harus disable/cleanup sebelum apply versi baru; deployment asing/parsial/drift ditolak. Integrasi aggregate host menunggu acceptance runtime yang sesuai; tidak ada entri helpme untuk fitur otomatis.

#### Hasil implementasi dan trial live — status sekarang OFF

- [x]Bug awal sibuk diperbaiki dengan bounded causal probe;10 uji feedback (termasuk no-improvement/measurement loss/idle) PASS. Native dynamic clean+busy-start keduanya3350/3350 UDP, private fixture cleanup PASS. Angka ini bukan proof VC aktual.
- [x]8 native ownership/failure checks di netns PASS;4 deployment replay/rollback/drift/symlink/failure checks PASS. Root-owned files dan systemd unit syntax verify PASS; tidak menambah paket. CI feedback/files/contracts/Smart Wi-Fi/security PASS pada c12bacd.
- [x]Pengendali benar-benar di-enable untuk trial otomatis07:14:39–07:15:35(~56detik); root/IFB CAKE dan perubahan rate teramati. Ini sudah melewati tahap simulasi.
- [ ]Trial menemukan gap baru: trafik bursty menyebabkan kalibrasi startup berulang; sampled uplink cap0.456/1.534Mbps lalu unlimited, tanpa manfaat delay yang terbukti. Hipotesis perlu direproduksi: cap sendiri menurunkan rate di bawah idle threshold0.5Mbps, lalu idle reset menghapus baseline/calibration sehingga probe terulang. Jangan sebut runtime berhasil/menyalakan permanen sebelum perbaikan.
- [x]Setelah gap muncul, service di-disable dan antrean asli dipulihkan; exact noqueue/default route/NM activation unchanged, recovery PASS. Smart Wi-Fi tetap aktif. Resource trial1.297CPU seconds/55.991wall, peak memory11.7M; bukan ukuran idle/daya baterai. Proof private taskfirst-live-trial.g9pgr9oj.
- [ ]STOP/discuss failure sesuai kontrak operator sebelum iterasi perbaikan; user tidak perlu mempertahankan telepon/download saat development. Setelah stabil baru trial ulang terjadwal jelas. Service sekarang OFF/disabled, files tetap ada; belum acceptance runtime, belum aggregate, tidak ada helpme.
