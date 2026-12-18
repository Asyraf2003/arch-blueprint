# Tujuan terbuka

- Buktikan rekonstruksi dari instalasi Arch baru di VM terisolasi dengan konfigurasi Git dan input pemulihan yang dipisahkan.
- Verifikasi sesi tamu di panel fisik, gestur, dan siklus Tailscale saat desktop dibuka dan ditutup setelah boot.
- Reproduksi kendala Alt+Tab pada keyboard fisik sebelum mengubah pemetaan tombol.

## Integrasi UI

- Pada 17 Desember 2026, tujuh skill Anti-slop (`823aa67`) dan satu skill Impeccable (`e3f7ad8`) dipasang di `~/.agents/skills`, dengan tautan untuk Claude Code. Katalog Codex mendeteksi kedelapan skill baru masing-masing sekali. Unslop tetap dibaca langsung sesuai `UI.md`. Aturan bersama menggabungkan arah desain Impeccable, pengerjaan visual Unslop, dan filter Anti-slop dengan preferensi `during`. Aktivasi gabungan pada tugas UI dan sesi Claude Code/Antigravity belum diuji.

- Sumber aturan UI ada di `~/projects/ai/ai-thinking/UI.md`. Codex membacanya melalui instruksi di `~/.codex/AGENTS.md`. Claude Code dan Antigravity memakai `rules/ui-design.md` di bawah `~/.claude` dan `~/.gemini/config`. Skill tetap berasal dari `~/.agents/skills`. CLI berbagi konfigurasi utama dan hanya menukar autentikasi.
- Pada 16 Desember 2026, Codex 0.177.4 dan Antigravity CLI 1.5.30 otomatis membaca `~/.agents/skills/unslop/SKILL.md` ketika diminta membuat tombol tanpa menyebut skill. Gunakan jalur bersama langsung. Alias di `~/.gemini/config/skills` mengalahkan jalur bersama dan memicu penolakan baca.
- Katalog Codex utama dan tiga home lama memuat empat skill UI masing-masing sekali. Profil baru memakai provisioning Blueprint. Empat tes profil lulus dan 76 tautan launcher terverifikasi. Claude Code sudah memiliki aturan bersama, tetapi pengujian model ditunda sesuai arahan pengguna.

## Aplikasi desktop

- 18 Desember 2026. Super + G memakai satu instalasi GTA V di `~/projects/game`. Labwc pemilik menjalankan `~/projects/game/GTA5` dan membaca `settings.xml` dari Documents internal prefix. Pintasan Desktop juga sudah dipindahkan ke prefix. `helpme` tetap khusus pemilik. Pada dua sesi PAM guest dengan Labwc headless, mount mengikuti `user@1001.service` dan dilepas setelah sesi berakhir. Dua input Super + G beruntun membuka satu GTA5.exe sampai misi pembuka Story Mode. Login berikutnya mendapat prefix bersih. Reset akhir dan verifikasi guest lulus. Panel dan tombol fisik belum diuji. Lihat [pemasangan GTA V](docs/MAINTENANCE.md#gta-v-di-zenbook).

- 17 Desember 2026. Dikte suara AI dipindahkan dari `Super + H` ke `Copilot + D` (`zenbook-shortcut dikte`) agar tombol `Super` tetap khusus fundamental OS dan fitur AI terpusat di `Copilot`. Mesin dikte Rust memakai OpenAI `whisper-large-v3-turbo` (`ggml-large-v3-turbo-q8_0.bin`, SHA-256 terverifikasi di `~/bin/.teks/`, akselerasi Vulkan Radeon 840M via `ggml-vulkan` dengan fallback CPU), ikon mikrofon lingkaran tunggal 56×56 di tengah layar (`gtk-layer-shell` + Cairo vector mic tanpa teks/tombol tambahan), deteksi mikrofon default aktif (PC/kabel/Bluetooth/`blueprint_mic_ai`), dengar kontinu saat masih berbicara, serta langsung proses & ketik ke form aktif saat tekan `Enter`, `Copilot + D`, klik mic, atau 5 detik hening (`Esc` batal). `helpme`, `desired/host/zenbook/wayland/labwc/rc.xml`, `desired/host/zenbook/captions/model.json`, dan sesi Labwc aktif sudah disinkronkan.
- 16 Desember 2026. Super+E membuka Maia dan Super+W mengaktifkan ZapFast melalui secure-launch. Keduanya diuji dengan input virtual pada Labwc aktif. XDG, XFCE dan FileManager1 memakai Maia. Thunar serta kedua pluginnya sudah dihapus. Tema lokal Maia memakai HighContrastDark. Dompet KWallet tetap milik pengguna dan tidak disalin ke repo.
