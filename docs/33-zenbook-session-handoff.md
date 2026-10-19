# Prompt sesi berikutnya — 19 Oktober 2026

Salin blok berikut ke sesi Codex baru yang membuka workspace yang sama.
`CURRENT_STATE.md` tetap sumber status operasional; dokumen ini adalah prompt
masuk, bukan tracker tambahan.

```text
Lanjutkan proyek Asyraf2003/arch-blueprint untuk ASUS Zenbook UM3406GA.
Worktree: /home/asyraf/projects/arch-blueprint-features
Branch: fix/zenbook-caption-latency, bertumpuk di fix/zenbook-hp-readiness
(draft PR114, commit ad3a87d). Jangan pindah ke main atau menghapus worktree.

Baca AGENTS.md, PROJECT_DOCTRINE.md dan checkpoint TERATAS CURRENT_STATE.md,
lalu docs/32-zenbook-feature-checklist.md. Baca bagian runbook21 dan provider
yang diperlukan saja. Pakai bukti yang sudah ada; jangan discovery hardware
ulang atau mengikuti status ON/permintaan uji lama yang sudah digantikan.

Pekerjaan aktif: perbaiki Live Captions `ai teks on/off`. Operator menjelaskan
teks biasanya sesuai ucapan 3–4 detik sebelumnya, ditambah kesalahan kata.
Jangan menyimpulkan semua teks halusinasi atau salah routing/bahasa.
HP dan caption terakhir sudah OFF; pengguna tidak perlu terus memutar video.
Belum ada perbaikan caption atau hasil benchmark baru yang selesai.

Baca desired/host/zenbook/bin/zenbook-captions dan captions/README.md.
Existing: base-q5_1 multilingual ~57MiB (bukan tiny), CPU 2 thread,
FIRST=4s, STEP=2s, WINDOW=6s, satu inference dan ring terbaru tanpa antrean.
Ukur timing/akurasi offline dengan audio publik berlisensi sebelum memilih
tuning. Jangan asal mengecilkan window/mengganti model atau menambah framework.
Fixture FLEURS privat sebelumnya belum selesai/terverifikasi; rincian kegagalan
dan lokasi ada di CURRENT_STATE. Jangan menyebutnya benchmark yang sudah lulus.
Jangan merekam audio pengguna, mengambil transcript/clipboard pribadi, atau
mengubah mic/speaker/camera/keyboard/mode PC demi pengujian offline.

Permintaan baru untuk sesudahnya: semua kontrol script on/off yang cocok
ingin diberi shortcut di rc.xml, memakai tombol logo Copilot dan AltGr.
Contoh operator: Copilot+C untuk kamera AI ON. Cari dahulu apa event tombol
fisik yang benar pada laptop ini melalui bukti lokal, referensi resmi dan
uji tekan tombol singkat bila diperlukan. Jangan menganggap Copilot adalah
modifier bebas atau menebak keycode. Pembagian ON/OFF, kombinasi AltGr,
toggle dan daftar tombol belum final; sepakati saat informasi sudah cukup.
Jangan ubah rc.xml sebelum boundary tersebut jelas. Canonical berada di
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

Pertahankan CLI GREEN. `pc default` adalah bypass native persisten;
`pc ai` = inisialisasi kritikal seperti startx, bukan menyalakan semua efek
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
