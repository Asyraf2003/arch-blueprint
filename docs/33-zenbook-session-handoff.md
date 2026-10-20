# Prompt sesi berikutnya — 20 Oktober 2026

Salin blok berikut ke sesi Codex baru yang membuka workspace yang sama.
`CURRENT_STATE.md` tetap sumber status operasional; dokumen ini adalah prompt
masuk, bukan tracker tambahan.

```text
Lanjutkan proyek Asyraf2003/arch-blueprint untuk ASUS Zenbook UM3406GA.
Worktree: /home/asyraf/projects/arch-blueprint-features
Branch: fix/zenbook-caption-latency, bertumpuk di fix/zenbook-hp-readiness
(draft PR115, shortcut source387f1d3/15CI PASS; parent PR114/ad3a87d). Jangan pindah ke main
atau menghapus worktree. Baca CURRENT_STATE untuk publikasi kandidat terbaru.

Baca AGENTS.md, PROJECT_DOCTRINE.md dan checkpoint TERATAS CURRENT_STATE.md,
lalu docs/32-zenbook-feature-checklist.md dan docs/34-zenbook-shortcut-map.md. Baca bagian runbook21 dan provider
yang diperlukan saja. Pakai bukti yang sudah ada; jangan discovery hardware
ulang atau mengikuti status ON/permintaan uji lama yang sudah digantikan.

Prioritas TERBARU20Oktober: shortcut SUDAH TERPASANG. Baca docs/34 untuk map final:
Super ditahan dahulu+Copilot = mode AI/non-AI; Ckamera(blur/bingkai/mata), AaudioAI
(mic+speaker), Tcaption, Wwallpaper, BBluetooth, Rbaca, GDriveSync, HHP, Jhotspot,
Mmalam, SserverMariaDB/PHP/nginx, KkbdAUTO, Ffokus, VreservedVPN. F7/logo display
mengulang laptop→duplikat→perluas→eksternal→laptop, disetujui operator. WiFi tetap
CLI/otomasi, OEM/Tailscale/Vaultwarden tetap. Tidak ada shortcutbackup terpisah.
Helpme sudah memakai shortcut, duplikasi on/off dihapus kecualiWiFi/BT/konfigurasi.
pc CLI/status cukup status+petunjukshortcut; on/off lama tetap internal recovery.

22kontrakshortcut+36nativeOpenboxXTest PASS;16display+6Mariafake+5PCterfokus+
6exclusion PASS. Native36 memakai providerpalsu di copilot-native-qtv7chwp;
headlessPC8case jugaPASS. Tidak ada aktivasi fitur asli/modePC/capture/inputhost
untuk tes. Readernative12grup cocok, Bluetoothcontroller tetaptimeout/P2. Vhanya
notifikasi, bukan mematikanTailscale. F7panel-onlynext/queryRandRunchangedPASS;
layareksternal/fisikkeyboard tetap belumditerima. Mode tersimpan OFF dipertahankan.

Publikasi shortcut selesai:8cff2d6 + CI-only387f1d3, semua15checks PASS.
Kegagalan pertama hanya dependensi xmodmap runner yang belum ada; sudah ditambah,
bukan perubahan fitur live. Bukti ci-387f1d3.json di proofdeployment di bawah.
Berikutnya penggunaan biasa satu shortcut: Copilot+W dua kali, amati ON/OFF.
Jangan memaksa semua shortcut/fitur diuji sekaligus atau mengulang yang diterima.

Super+Copilot berhasil melalui keychainnativeW-S-0xc9 + observersekali jalan
padaSuper, commit setelahCopilotdilepas sementaraSupermasihditahan. Rootcommit
no-op sehingga huruf yang selesai tidak berubah menjadi modePC. TidakF24/XKB
remap/daemon/unitbaru. Operator MENOLAK permintaan tesfisik tambahan sebelumnya;
physical-copilot.py TIDAK perlu dijalankan. Tidak ada alternatifCtrl/P/urutanbaru
atau pilihanhurufyangmasihditunggu; jangan tanya ulang haltersebut. Ujifisik
cukup penggunaan shortcut yang dipilih, satuperlangkah ketikaoperator siap.

Deployment/proof copilot-controls.9dmih7_p, backupdeploy.nvc1dfa4 dan
shortcuts-deploy.nwu0eoai. FinalfullCLIreceipt8f1fd885... cocokhasilmerge;
rawcanonical/live berbeda karena W-aAppFlowy existing dan satu noteChatGPTDesktop
helpme live dihapus setelahdeploypertama. Guard awal menolak drift, rekonstruksi
row tersebut tepatmereproduksireceiptsebelumnya; editlive dipertahankan, belum
jadikebijakancanonical/P2. Janganoverwritefullrc/helpme atauclaimbyteMATCH.
Openboxhanyareconfigure; tidak restartprovider/startx/reboot. Filepc _toggle
memakaiowner modekerja accepted dan tidakreset50/50. PublikasiCI terbaru lihat
CURRENT_STATE. Tesmedia/workmode/HP/captionoffline yangditerima tidakdiulang.

Checkpoint kerja sebelumnya20Oktober: operator mengotorisasi keputusan yang
sudah jelas, tanpa pertanyaan berulang. Increment pertama SUDAH DEPLOY:
pc ai off menggantikan pc default pada perangkat kritikal; OEM speaker tuning
ON pada KEDUA mode dan live ACTIVE. Manual individual ON boleh setelah OFF,
legacy default hanya marker recovery. Startup pc _session memasang layar50% dan
volume50% sekali per boot, native readback/boot receipt, mute tetap; query/toggle
tidak reset nilai.31mode/startup+14OEM+12camera-system+6health PASS. Backup dan
receipt dalam CURRENT_STATE/pc-ai-off-proof.cjcuihrn. ModeAI/camera owner tidak
diubah/restart; hanya tuning OEM yang diminta dinyalakan. User sudah melaporkan
restart mencapaiAI versi lama; itu bukan proof50-50 versi baru dan tidak perlu
reboot/uji ulang yang diterima.

Mode kerja kini juga SUDAH DEPLOY dan native OFF->AI PASS20Oktober:
OFF: wp/malam/sync/Smart Wi-Fi/TaskFirst/backup otomatis OFF, idle1/10 dan
DPMS60s; manual backup tetap tersedia, OEMACTIVE. AI mengembalikan wpON,
malamAUTO, idle3/30/DPMS180s, sync dan otomatisasi normal. Smart Wi-Fi tetap
kondisional grup, bukan selalu timerON. Final runtimeAI. Native volume/mute/
brightness/network dan Docker/Tailscale/Touchégg/SSH/Vaultwarden tetap.
31mode+15work+6health+6TaskFirst-deploy PASS;13CI source9deb54f PASS; proof pc-work-mode-proof.ct0ljomj, backup/receipt
CURRENT_STATE. Startup wp/malam/sync sekarang milik pc _session, bat watcher
setelah configidle, wrapper tetap cleanup sync di EXIT. TaskFirst reconstruct
menghormati OFF. Tidak reboot/startx/capture/uji media diterima ulang.

Pertahankan AppImage helper dan aturan persistensi existing sampai keputusan
berbeda. Jangan tanyakan ulang fitur mode kerja yang sudah lengkap. Real boot
baru untuk50-50 dan startup masih pending; tidak meminta restart paksa.

OEM harus segera dimaksimalkan penyerapan DNA Windows11: port statis sudah ada/
diterima, sisa adaptif/leveler/DRC/rendering belum lengkap; kerjakan satu gap
nyata berikutnya setelah publikasi kontrol mode yang sudah selesai. Jangan menganggap XML otomatis menyediakan mesin
Dolby lengkap atau menambahkan preset generic. Caption dan shortcut tetap
pending sebagaimana di bawah; queryIPC sesi20Oktober berhasil, batas sandbox
19Oktober historis. Bluetooth/keyring/XDG/PyXDG/AppFlowy shortcut P2 ditunda.

Pekerjaan caption untuk dilanjutkan setelah boundary di atas:
perbaiki Live Captions `ai teks on/off`. Operator menjelaskan
teks biasanya sesuai ucapan 3–4 detik sebelumnya, ditambah kesalahan kata.
Jangan menyimpulkan semua teks halusinasi atau salah routing/bahasa.
HP diterima dan caption OFF; pengguna tidak perlu terus memutar video.
Kandidat perbaikan kini sudah terpasang OFF dengan bukti offline selesai;
belum diterima pada video nyata. PC DEFAULT dipertahankan saat deployment19Oktober;
query live20Oktober kini membuktikan mode AI, tanpa agent berpindah mode.

Baca desired/host/zenbook/bin/zenbook-captions dan captions/README.md.
Model tetap base-q5_1 multilingual ~57MiB (bukan tiny), CPU 4 thread,
FIRST=3s, STEP=1s minimum, WINDOW=6s, konteks native0, satu inference/ring terbaru
tanpa antrean.21tes PASS;12sampel publik FLEURS (enam holdout) memberi perbaikan
kecil WER ID40,7→37,0%/EN11,5→8,0%; replay decoder teks pertama5,58→4,54detik.
Gunakan bukti captions-latency-v2.xu5mcabs; jangan ulang benchmark/tes diterima.
Model small percobaan tidak dipasang karena lebih lambat. Kesalahan kata masih
banyak; jangan mengklaim akurasi/lag video diterima atau menambah helpme/G.
Fixture lama captions-latency-proof.fg_pgxm9 tetap gagal/bukan benchmark valid.
Sandbox19Oktober menolak IPC PipeWire; file deployment OFF saat itu memakai
query/proses, bukan proof routing baru. Status20Oktober tidak menggantikan
acceptance video/call/startx. Setelah kebijakan startup selesai, lanjutkan dari
playback siap ke uji caption satu langkah; jangan menginisialisasi ulang
kamera AI/keyboard AUTO atau beralih mode otomatis. Detail/backups di CURRENT_STATE.
Jangan merekam audio pengguna, mengambil transcript/clipboard pribadi, atau
mengubah mic/speaker/camera/keyboard/mode PC demi pengujian offline.

Shortcut sekarang SUDAH TERPASANG di atas, bukan sesudahcaption. Data tombol
133+50+201 dan nativeproof sudah cukup untuk implementasi. Penerimaanfisik
belumditentukanolehXTest. AltGr tidakditugaskan/remap. Pertahankan F4/F1-F3/F7/
F8/FnEsc/gesture dan live-onlySuper+A; janganreplayfullrc. Tidakadatugasuntuk
membuatmenusistem/framework atau memaksauji fitur lain sebelumshortcut.

HP USB sudah diterima: gambar, klik/scroll/ketik, OFF/ON dan × pada Redmi12.
Bug readiness diperbaiki, 13 tes lulus, helpme sudah ditambah. Draft PR114
4/4 CI PASS; tidak perlu mengulang akses HP atau tes yang sudah diterima.
Gunakan Issue93 untuk caption dan Issue103 untuk konteks handoff bila sesuai.

Progres: 38/59 baris relevan utama G (~64%); 5 kandidat terpasang belum diterima:
caption, speaker AI, framing, eye contact, Cast (receiver belum tersedia).
Ini bukan persentase seluruh Windows11. Kualitas akhir blur/mic headset/BT
dan beberapa lifecycle masih terbuka. Blueprint clone-main ke PC baru setara
belum dibuktikan; stack PR belum diintegrasikan dan belum ada proof fresh target.

Pertahankan CLI GREEN. `pc ai off` memakai native/manual untuk kritikal;
OEM tetap ON. `pc ai` = inisialisasi kritikal seperti startx, bukan menyalakan semua efek
atau memulihkan snapshot ON. Jangan reset/switch mode atau restart provider
kritikal saat remote tanpa kebutuhan dan otorisasi untuk uji itu.
Utamakan primitive/paket Linux yang sudah ada. Issue, commit, push dan draft PR
di arch-blueprint sudah diotorisasi; jangan auto merge/reboot/replay sistem.
Satu fitur per uji, proof sesuai risiko. Helpme ditambah paling bawah hanya
setelah operator menerima: judul, lalu `perintah on/off : fungsi` ringkas;
bagian sebelumnya tetap. Sampaikan apa yang berubah, kapan SIAP UJI/SELESAI,
dan instruksi awam satu langkah bila membutuhkan interaksi. Jangan meminta
pengulangan bukti yang sudah tersimpan. Lanjutkan dari checkpoint ini.
```
