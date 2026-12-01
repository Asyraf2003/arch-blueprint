# Audit RAM dan backlog validasi manfaat fitur Zenbook — 2026-12-01

Status: **OPEN / evidence captured; operator acceptance pending**.

## Goal sesi dan kontrak

Operator ingin memahami penggunaan RAM dalam bahasa manusia: setiap komponen
mengerjakan apa, manfaat aktualnya, apakah perlu terus berjalan, dan bagaimana
membuktikan perbedaannya. Bukan mengejar angka idle minimum. Pada 1 Desember
operator meminta seluruh hasil audit dan pertanyaan berikut dipublikasikan ke
main sebagai dokumentasi, lalu dibahas, diperbaiki dan diuji **satu per satu**
pada sesi berikutnya. Tidak ada persetujuan untuk perubahan runtime, penghapusan
paket, penggantian provider, recovery produksi atau perubahan firmware dalam
delivery dokumentasi ini.

Gunakan [doctrine](../PROJECT_DOCTRINE.md), [checkpoint](../CURRENT_STATE.md),
[feature checklist](32-zenbook-feature-checklist.md) dan owner domain yang
dirujuk di bawah. Dokumen ini adalah backlog lintas domain, bukan pengganti
kontrak yang sudah GREEN. Urutan di bawah mengikuti topik diskusi operator,
bukan keputusan prioritas implementasi. Per item: jelaskan manfaat dalam bahasa
manusia, gunakan evidence existing, kumpulkan satu batch read-only jika perlu,
diskusikan keputusan, lakukan perubahan hanya sesuai persetujuan, uji A/B
atau proof sesuai risiko, catat hasil/keputusan dan regresi. Target maksimal
1–2 iterasi untuk diagnosis rutin bila evidence memungkinkan; jangan menyatakan
PASS tanpa bukti. Hindari meminta audit besar yang sama lagi.

## Evidence runtime yang sudah tersedia

Sumber: output CLI native yang diberikan operator 2026-12-01 (free sebelum/sesudah
update pc; /proc/meminfo, smaps_rollup PSS, slabinfo, cgroup, DRM, systemd dan
Docker). Ringkasan terpilih disimpan di sini; raw log percakapan tidak dipublikasi.
Tidak ada credential, identitas perangkat jaringan, atau isi vault dalam dokumen.

| Snapshot | RAM used | Available | Catatan |
|---|---:|---:|---|
| Sebelum update pc | 1.2 GiB | 13 GiB (rounded) | free -h |
| Sesudah update pc | 1.4 GiB | 12 GiB (rounded) | free -h; cache meningkat |
| Audit 18:58 WIB | 2629 MiB | 11988 MiB | total 14618 MiB; free 4760; buffers 295; cache 7276; shared 14 |

Audit: uptime 22 menit; kernel berjalan 7.3.6-arch1-1; swap total 0;
21 system services, 17 user services running; 5 system timers, 2 user timers,
41 system sockets, 18 user sockets. Update pc melaporkan PASS, 1161 packages,
CURRENT_GREEN=0 dan PREVIOUS-GREEN_GREEN=1. Kernel package baru telah dipasang
tetapi runtime audit masih memakai versi sebelum update. Operator mengatakan
aplikasi yang sengaja dibuka hanya ChatGPT Desktop dan CLI.

Total PSS 2639.02 MiB (anonymous 1625.01; file-backed 1008.62; shared 5.38;
private dirty 1604.79 merupakan subset/overlap, bukan tambahan). Unreadable/exited
processes 0. PSS membagi shared mappings; bukan ukuran used dari free. Tidak
boleh menjumlahkan PSS dengan cache/kernel/cgroup tanpa memperhitungkan overlap.
Snapshot historis 1.2 GiB tidak dapat diatribusikan secara eksak dari snapshot
yang berbeda. Tidak ada bukti memory leak maupun waste definitif; satu snapshot
juga tidak membuktikan keduanya tidak ada.

### Process inventory (MiB PSS)

| Process / kelompok | PSS | Fungsi / penilaian sementara |
|---|---:|---|
| ChatGPT, dua scope (10+3 process) | 1242.77 | aplikasi aktif |
| Codex (2) / node / codex-code-mode-host | 316.67 / 51.75 / 23.58 | CLI/pendukung, satu scope; atribusi node perlu konfirmasi bila material |
| python3.14 session-26.scope (6) | 183.06 | **GAP** identitas script, anon 128.15 |
| dockerd / containerd / shim / proxy / Vaultwarden | 84.60 / 58.60 / 14.87 / 6.55 / 29.91 | total 194.53; satu container Vaultwarden healthy |
| rclone / Python drive-sync / inotifywait / bash watch | 79.60 / 10.32 / 0.84 / 0.71 | total 91.47 saat sync; bukan baseline permanen |
| Xorg / Openbox / Alacritty | 55.19 / 16.62 / 41.65 | desktop/terminal |
| tailscaled | 53.11 | private network, kebutuhan always-on belum dievaluasi |
| ASUS NumberPad / CopyQ | 50.28 / 50.02 | numpad touchpad / riwayat clipboard |
| systemd-journald | 42.18 | log; anon hanya 1.43; file-backed 40.75 |
| kdeconnectd | 24.85 | integrasi HP |
| WirePlumber / PipeWire / Pulse compat | 15.15 / 4.44 / 2.12 | audio dasar total 21.71 |
| NetworkManager / wpa_supplicant | 12.96 / 6.50 | network / Wi-Fi |
| OLED worker / Picom | 10.76 / 1.85 | pixel shift + compositor (dependency terbukti di docs) |
| Touchégg (session / service) | 5.94 / 4.07 | gesture touchpad |
| TaskFirst / Copilot worker | 8.83 / 7.80 | fairness uplink / shortcut |
| Freshclam | 8.17 | pembaruan signature, bukan scanner resident |
| udevadm / UPower / Polkit | 6.91 / 5.58 / 4.86 | device, power, authorization |
| Dunst / Redshift | 5.28 / 0.71 | notifikasi / night light |
| XDG GTK / portal / document / permission store | 6.10 / 5.25 / 1.18 / 0.73 | total 13.26, integrasi desktop |
| Wi-Fi Auto Portal (nmcli + bash) | 4.07 | captive portal |
| GVFS daemon / fuse / metadata | 3.43 / 1.17 / 0.88 | filesystem integrasi |
| systemd init group / executor / logind | 11.98 / 1.78 / 2.00 | lifecycle |
| CUPS / Bluetooth / Avahi | 2.82 / 2.09 / 1.19 | printer / Bluetooth / mDNS |
| D-Bus broker / launcher | 2.70 / 1.63 | IPC utama (di luar kelompok accessibility) |
| AT-SPI launcher / registry / broker-launch / broker | 1.14 / 1.00 / 0.51 / 0.31 | accessibility |
| TimeSync | 1.52 | sinkron waktu |

Tabel adalah kelompok utama, bukan daftar setiap PID. Proses kecil lain termasuk
shell, sudo, login, browser crash handler, userdb, xinit, agent dan fusermount.
Tidak ada alasan menonaktifkan fitur kecil hanya karena aktif. Docker bukan idle
tanpa fungsi: Vaultwarden membutuhkannya. Tidak terlihat MySQL, PostgreSQL, Redis,
MinIO, OBS, scrcpy, scanner ClamAV, EasyEffects atau workload inferensi OCR/camera
yang bernama jelas. Enam script Python belum diketahui sehingga absennya nama
process bukan bukti semua workload AI OFF. Update pc secara eksplisit melaporkan
AI mic OFF, AI speaker OFF, Audio OFF/EasyEffects stopped, Spatial OFF (selected
ON). Timer/socket aktif tidak sama dengan service aktif.

### Kernel dan GPU

| Metrik | MiB |
|---|---:|
| SReclaimable | 423.52 |
| SUnreclaim | 156.29 |
| PageTables / SecPageTables | 32.92 / 3.09 |
| KernelStack / Percpu | 14.86 / 15.06 |
| Slab buffer_head / ext4_inode_cache | 164.96 / 156.69 |
| radix_tree_node / dentry | 40.53 / 37.00 |
| kmalloc-512 / task_struct | 24.11 / 11.44 |
| DRM VRAM total / used | 1024.00 / 337.69 |
| DRM GTT limit / used | 7309.05 / 66.65 |

Cache filesystem besar konsisten dengan update package, bukan bukti kausal tunggal
atau kebocoran. Jangan drop_caches untuk mempercantik angka. VRAM visible dan
total pada audit sama; jangan dihitung dua kali. GTT limit bukan reservasi aktual.
GPU capacity tidak mengukur GPU utilization. Detail UMA di backlog.

## Backlog diskusi dan acceptance

Semua item di bawah OPEN kecuali fakta historis yang disebut eksplisit.
Tidak ada keputusan remove/disable atau hasil pengujian baru dalam sesi ini.

### A01 — Picom: manfaat nyata dan dependensi OLED

Pertanyaan: apa bedanya memakai/tidak memakai Picom? Picom compositing dapat
mengubah tearing, shadow, transparansi dan rendering sesuai config; fitur
tersebut tidak otomatis aktif. **FACT canonical:** [OLED implementation](33-asus-oled-pixel-shift.md)
memakai Picom plugin XRender/vsync untuk menggeser final eDP-1 composition
±1 pixel setiap 60 detik; Picom adalah child OLED service, bukan compositor
generik yang aman dihapus. Jalur RandR pernah ditolak operator karena kedip.
Native proof terdahulu: sembilan posisi, tidak ada kedip hitam; tidak membuktikan
umur panel/burn-in jangka panjang. Runtime kini Picom 1.85 MiB PSS.
Acceptance: jelaskan dependency; A/B dengan kontrol OLED existing (cek kontrak
dulu), bandingkan tearing/visual/CPU/GPU bila relevan, pastikan mekanisme OLED
dan desktop pulih. Pertahankan intent OLED normal ON; jangan membunuh Picom
secara terpisah atau mengubah cadence tanpa keputusan operator.

### A02 — Vaultwarden: ingat credential dan demo recovery

Pertanyaan: bagaimana mengingat key untuk decode backup repo, apakah bisa demo?
Owner [private recovery](19-private-recovery.md), khususnya Domain 4; bukan
membuat sistem recovery baru. Bedakan master password untuk membuka item vault,
age private identity untuk membuka backup terenkripsi, dan recovery passphrase
untuk membuka bootstrap identity/master credential. Ikuti canonical independent
Google-first recovery chain dan empat remembered inputs di owner doc, jangan
menyalin detail lokasi secret, key, passphrase, recovery code atau isi vault ke
Blueprint/chat/log/argv. Repo backup private dan data aktif harus tetap terpisah.
Owner sudah mencatat prosedur enrollment dan batas proof; jangan menganggap
backup terkini atau login fresh client telah teruji hanya dari histori.
Acceptance bertahap: pilih backup terbaru yang benar-benar selesai, verifikasi
hash/dekripsi dengan tool owner; cek konsistensi SQLite termasuk cara backup
menangani WAL, seluruh archive/attachments/keys sesuai manifest tanpa mencetak
isi. Demo isolated restore dengan recovery inputs independen (bukan hanya key
lokal), server dan client terpisah, buka vault dan verifikasi item yang dipilih
operator secara privat. Jangan overwrite database aktif, rotasi key, atau
menyimpan plaintext di Git. Bersihkan material sementara sesuai owner; backup
aktual tetap dipertahankan. Dekripsi/SQLite PASS saja bukan full disaster recovery.

### A03 — AI microphone: suara teredam

Operator melaporkan AI meredam suara manusia, padahal target noise turun,
suara sendiri lebih jelas/natural. Update log: EasyEffects RNNoise, VAD OFF,
wet 65%, saat audit OFF. Belum ada capture chain aktif dan rekaman A/B baru.
Hypothesis: suppression agresif/model salah klasifikasi, gain staging,
double-processing oleh aplikasi, profile/routing berbeda atau input clipping.
Jangan memilih akar masalah sebelum evidence. Rujuk [feature checklist](32-zenbook-feature-checklist.md)
dan [audio stack](20-audio.md). Penelitian awal:
- Valin, A Hybrid DSP/Deep Learning Approach to Real-Time Full-Band Speech
  Enhancement (RNNoise): https://arxiv.org/abs/1709.08243
- DeepFilterNet2: https://arxiv.org/abs/2205.05474
- DNSMOS P.835: https://arxiv.org/abs/2110.01763
- EasyEffects upstream: https://github.com/wwmm/easyeffects

Acceptance: inspect chain/profile, raw mic + existing RNNoise + kandidat
DeepFilterNet bila tersedia, gunakan rekaman input yang sama, skenario noise
realistis, loudness setara tanpa clipping, nilai intelligibility/naturalness,
noise residual, latency dan CPU; DNSMOS P.835 SIG/BAK/OVRL sebagai evidence
tambahan, SI-SDR hanya jika clean reference tersedia. Uji aplikasi target
(termasuk kemungkinan suppression ganda), headset dan internal mic bila
relevan. Pilih tuning/engine berdasarkan hasil dan konfirmasi dengar operator.
No blind trial/error, no automatic installation atau perubahan sekarang.

### A04 — Speaker: RAW vs Dolby-inspired tuning vs AI

Operator belum merasakan beda raw dan hasil tuning file Dolby, ingin contoh
media Spotify dan uji tanpa/dengan AI speaker. Pisahkan EQ/convolver,
compressor/limiter, spatial dan speech noise suppression; RNNoise tidak cocok
sebagai default global untuk musik tanpa evidence. Istilah Dolby-inspired
bukan klaim menjalankan proprietary Dolby engine. GAP: arti toggle ai speaker
dan audio on/off, profile/output sink, exact chain dan provenance file tuning.
Acceptance: gunakan kontrol yang benar setelah inspect owner; bandingkan RAW
(bypass), tuning tanpa RNNoise, tuning dengan RNNoise bila masuk akal;
level-match, bagian media sama, volume speaker aman, hindari clipping,
catat vokal/bass/detail/stereo dan preferensi operator. Media kandidat Spotify:
Daft Punk — Giorgio by Moroder (narasi/dinamika/bass), Yosi Horikawa —
Bubbles (detail/imaging), Adele — Hello (vokal). Pakai pencarian judul/artis,
bukan link track yang belum diverifikasi. Tambahkan sampel percakapan untuk
AI speaker, dan uji musik tanpa speech processing. Jangan klaim limiter digital
membuktikan keamanan amplifier/panel fisik. Pastikan routing dan toggle kembali
ke keadaan awal.

### A05 — Journald retention / private Git

Operator mempertimbangkan cleaning bulanan atau push log ke private repo.
Proposal, bukan keputusan: rolling retention 30 hari, batas disk 500M persistent
dan 100M volatile (SystemMaxUse / RuntimeMaxUse / MaxRetentionSec=30day).
Periksa effective config dan journal disk usage; batas umur/ukuran bukan janji
tepat 30 hari untuk active file. systemd sudah mengelola rotasi/vacuum; hindari
cron custom jika native cukup. Referensi https://www.freedesktop.org/software/systemd/man/latest/journald.conf.html .
Private Git tidak menghilangkan risiko credential atau riwayat permanen.
Simpan evidence engineering terpilih/sanitized, bukan raw log rutin; arsip
jangka panjang bila disetujui, terenkripsi dan terpisah. Acceptance: operator
setuju policy, catat perubahan via owner, verify effective values dan perilaku
rotasi/retention; jangan menghapus journal existing sebelum persetujuan.
PSS journald bukan disk usage.

### A06 — XDG Desktop Portal

Operator belum tahu beda with/without. Portal merupakan interface desktop
(file picker, permissions, capture/share, dll sesuai backend dan aplikasi).
PSS empat komponen 13.26 MiB. GAP: portal mana benar-benar dipanggil pada
Openbox/ChatGPT/browser/OBS, terutama X11 vs Wayland. Jangan menyamakan semua
XDG dengan portal. Acceptance: inspect actual D-Bus/backend selection, uji
file picker/upload/download dan screen capture/share yang operator gunakan,
A/B bounded bila diperlukan, pulihkan activation, jangan disable package
dependency atau permission mechanism secara membabi buta.

### A07 — ClamAV

Freshclam 8.17 MiB updater signature; tidak terlihat clamd/scan resident.
Pertanyaan operator: manfaat dan kebutuhan. Acceptance: cek scanner/trigger
yang benar-benar dipakai (termasuk jadwal/command, jika ada), status signature,
beda on-demand scan dengan realtime; demo aman EICAR bila operator menghendaki,
tanpa malware aktual. Tentukan keep updater/on-demand policy setelah kebutuhan
nyata, bukan klaim perlindungan realtime dari freshclam.

### A08 — CUPS

2.82 MiB, cups.socket aktif. Fungsi printing Linux; kebutuhan operator belum
diketahui. Acceptance: cek printer/queue dan dependency discovery, demo print
dialog/PDF atau printer aktual jika tersedia, tentukan native socket activation
atau disable bila memang tidak digunakan dan disetujui. Jangan menghapus
printer configuration/job tanpa persetujuan.

### A09 — GPU: fixed UMA vs dynamic GTT

Operator memahami fixed framebuffer 2 GiB akan tetap reserved sampai diset
0.5 GiB. Runtime audit: 1 GiB VRAM capacity, 337.69 MiB used, GTT 66.65 MiB
dari limit 7309.05 MiB; firmware setting persis belum diverifikasi. Fixed UMA
biasanya dicadangkan firmware dari RAM fisik, GTT dynamic meminjam RAM sistem;
jangan menyamakan limit GTT dengan actual usage atau menjumlahkan visible VRAM
dua kali. Referensi driver: https://docs.kernel.org/gpu/amdgpu/ .
Acceptance: read-only verify firmware/runtime/reservation jika tersedia,
ukur actual workload (desktop/AI/video/game yang relevan), jelaskan trade-off
0.5/1/2 GiB fixed; rekomendasi sementara pertahankan setting sekarang,
tidak ada persetujuan perubahan BIOS/boot. Bukti hardware spesifik harus dari
UM3406GA aktual, bukan generic AMD claim.

### A10 — OCR

Fungsi: seleksi teks dari screenshot/scanned PDF/gambar menuju clipboard.
Model/file tersedia menurut update capture exclusion, bukan proof inference.
Acceptance: identifikasi command/shortcut canonical dari helpme/command
reference, uji area layar dengan teks known ground truth, termasuk Indonesia/
English atau bahasa yang didukung aktual; cek clipboard dan latency, process
berhenti setelah selesai. Tidak ada alasan menghapus hanya dari snapshot idle.

### A11 — Wireless display

Fungsi: cast layar laptop ke receiver yang kompatibel; mirroring/extended
desktop bergantung implementasi, tidak diasumsikan. Acceptance: inspect
provider existing (termasuk gnome-network-displays bila relevan), jalankan
dengan receiver nyata yang mendukung protokol; verifikasi discovery, video,
audio bila didukung, disconnect dan resource cleanup; external receiver
absence adalah GAP, bukan kegagalan software yang terbukti.

### A12 — HP mirroring tanpa Developer Options

Operator ingin alternatif agar POCO F6 tidak harus Developer Options ON.
Existing KDE/scrcpy contract: [HP lifecycle](77-hp-kde-lifecycle-2026-11-17.md).
Wireless/USB scrcpy mirroring biasa memerlukan ADB authorization/debugging;
OTG mode tidak perlu ADB tetapi input-only, bukan mirroring. Android cast/
Miracast kandidat view-only, droidVNC-NG kandidat screen capture + accessibility
input dengan consent dan batas Android; jangan bypass izin atau expose remote
control ke jaringan tak tepercaya. KDE Connect bukan full mirroring.
Referensi: https://github.com/Genymobile/scrcpy ;
https://github.com/bk138/droidVNC-NG .
Acceptance: bandingkan video latency, frame quality, control completeness,
permission setiap sesi, reconnect setelah reboot, network trust dan UX
Copilot + H. Native proof pada POCO/HyperOS wajib. Pertahankan existing
scrcpy pairing dan shortcut yang sudah berfungsi; jangan mengganti sebelum
hasil alternatif dan keputusan operator.

### A13 — Redis

Tidak terlihat aktif saat audit; fungsi cache, session, queue, datastore
tergantung aplikasi. Installed/runtime/dependency/usage adalah hal berbeda.
Acceptance: identifikasi project yang memerlukan Redis dan ownership Compose/
native service, gunakan startup/shutdown project existing, uji ping/fitur
aplikasi jika diperlukan; jangan menghidupkan Redis idle atau menghapus data
hanya karena tidak sedang berjalan.

### A14 — Avahi

1.19 MiB; mDNS/DNS-SD. **FACT canonical:** HP lifecycle doc mencatat Avahi
menemukan endpoint Android TLS ketika adb mdns services kosong, dan pernah
menghasilkan HP_WIRELESS=ON pada native test. Jangan memperlakukan Avahi sebagai
service tidak berguna; ada dependency discovery yang sudah terbukti, meski
status integrasi main/live dan cold-boot acceptance harus mengikuti owner.
Printing/wireless display dapat memakai mDNS tergantung provider.
Acceptance: inspect current hp-wireless discovery, verify POCO reconnect
dan provider lain bila relevan; pertahankan Avahi jika fallback dipakai.
Tidak ada tindakan disable pada sesi ini.

### A15 — Identitas enam Python process

GAP terbesar dalam attribution: 183.06 MiB PSS, 128.15 MiB anon, enam process
dalam session-26.scope dikelompokkan berdasarkan executable, bukan script.
Acceptance: satu batch read-only identifikasi script, parent, service owner dan
PSS masing-masing; output sanitasi argumen rahasia, jangan print environment
atau credential. Gunakan /proc/PID/smaps_rollup bersama identitas script; RSS
saja tidak menggantikan PSS. Klasifikasikan manfaat, lifecycle dan kebutuhan.
Jika operator ingin baseline 1.2 GiB yang persis, perlu satu snapshot baru
dengan ChatGPT/Codex ditutup, bukan pengurangan matematis dari PSS lama.

## Penutupan tiap item

Catat FACT / GAP / HYPOTHESIS / DECISION / PROOF (yang relevan), perilaku
with/without, hasil pengujian aktual, keputusan operator dan link issue/commit
atau owner doc. Jangan ubah accepted state untuk menyelesaikan checklist.
Satu item selesai saat goal perilaku terbukti dan operator menerima hasil,
bukan karena package terinstal, command exit 0 atau dokumen selesai.
Untuk update backlog ini, catat status/tautan proof tanpa menghapus evidence
snapshot historis. Tidak ada item yang ditandai GREEN oleh publication ini.
