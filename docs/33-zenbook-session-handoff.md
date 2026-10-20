# Prompt sesi berikutnya — 20 Oktober 2026

Salin blok berikut ke sesi Codex baru yang membuka workspace yang sama.
`CURRENT_STATE.md` tetap sumber status operasional; dokumen ini adalah prompt
masuk, bukan tracker tambahan.

```text
Lanjutkan proyek Asyraf2003/arch-blueprint untuk ASUS Zenbook UM3406GA.
Worktree: /home/asyraf/projects/arch-blueprint-features
Branch: fix/zenbook-caption-latency, bertumpuk di fix/zenbook-hp-readiness
(draft PR115, work-mode source9deb54f/13CI PASS; parent PR114/ad3a87d). Jangan pindah ke main
atau menghapus worktree. Baca CURRENT_STATE untuk publikasi kandidat terbaru.

Baca AGENTS.md, PROJECT_DOCTRINE.md dan checkpoint TERATAS CURRENT_STATE.md,
lalu docs/32-zenbook-feature-checklist.md dan docs/34-zenbook-shortcut-map.md. Baca bagian runbook21 dan provider
yang diperlukan saja. Pakai bukti yang sudah ada; jangan discovery hardware
ulang atau mengikuti status ON/permintaan uji lama yang sudah digantikan.

Prioritas TERBARU20Oktober: desain shortcut rc.xml untuk SELURUH kontrol
relevan, satu shortcut TOGGLE ON/OFF, kelompokkan menurut ekosistem utamanya.
Kamera blur/bingkai/mata harus satu pemanggilan. Bukan enam AI terpisah.
W(jaringan)/B(Bluetooth)/V(VPN)/H(HP) adalah CONTOH, belum pilihan final.
Operator minta daftar bentrokan huruf dan saran untuk ia tentukan. Peta lengkap
docs/34 sudah disusun dari bin/helpme/live; jangan pasang C atau kelompok lain
sebelum pilihan tersebut. Audio AI bersama/terpisah dan radioWiFi ikutSmart
atau tidak masih ambigu. Tailscale ada, script/aliasvpn belum ada; jangan
mengklaim VPN full-tunnel. Hotspot interaktif, Cast pemilih, kirim/terima perlu
argumen. OEM selaluON, jangan dimatikan oleh AudioAI. OCR satu aksi, bukan toggle.
Data operator: Copilot Super+Shift+XF86Assistant/keycodes133+50+201; AltGr
Alt_R108. Live map201=F23/shiftXF86Assistant; Alt_R masihMod1 bersamaAlt_L.
Private Openbox/Xvfb dengan maplive telah membuktikan Copilot held/tap+C ON,
Copilot+AltGr+C OFF termasuk AltGr-first, serta existingAlt binding tetap.
Proof copilot-shortcut-proof.d_dzc7ec, no live input/map/rc/provider mutation.
BareAlt_R prefix belum berhasil; jangan dianggap modifier independen.
Gesture toggle SUDAH DIPILIH; explicitAltGrOFF ditolak, proof lama tetap dapat
dipakai untuk eventCopilot. AltGr belum mendapat peran baru. Kandidat docs/34
Ccamera/AaudioAI/Tteks/Wsmart/Bbt/Hhp/Vtailscale/Ppc/Kkbd/Ffokus/Nnight/Lwp/
Rbaca/Dsync/Jhotspot/Sserver/ECast/opsional1backup BUKAN keputusan operator.
Jangan ubah rc.xml sebelum keputusan kelompok/huruf; pertahankan seluruh bindinglive,
Fkey/F8/FnEsc dan W-aAppFlowy. Permintaan ini mendahului pendingcaption/OEM;
jangan memaksa penerimaan caption atau tes lama sebelum shortcut.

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

Shortcut sekarang tugas AKTIF di atas, bukan sesudahcaption. Data tombol dan
proofprivat sudah cukup; jangan discoveryulang. Toggle sudah final, pembagian
kelompok/huruf/AltGr belum final. Operator akan memilih dari bentrokan dan saran.
Implementasi sesudah keputusan satu kelompok per langkah, bukan semua sekaligus.
Canonical berada di
desired/host/zenbook/openbox/rc.xml; pertahankan shortcut existing, F4/manual,
F1–F3, F8 emoji, Fn+Esc dan binding SUPER+A AppFlowy yang masih live-only.
Jangan menimpa seluruh rc.xml. Kelompok work/idle hanya contoh lama, bukan tugas.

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
