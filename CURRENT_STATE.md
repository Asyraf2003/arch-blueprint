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

- 16 Desember 2026. Super+E membuka Maia dan Super+W mengaktifkan ZapFast melalui secure-launch. Keduanya diuji dengan input virtual pada Labwc aktif. XDG, XFCE dan FileManager1 memakai Maia. Thunar serta kedua pluginnya sudah dihapus. Tema lokal Maia memakai HighContrastDark. Dompet KWallet tetap milik pengguna dan tidak disalin ke repo.
