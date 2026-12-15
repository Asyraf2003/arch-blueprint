# Tujuan terbuka

- Buktikan rekonstruksi dari instalasi Arch baru di VM terisolasi dengan konfigurasi Git dan input pemulihan yang dipisahkan.
- Verifikasi sesi tamu di panel fisik, gestur, dan siklus Tailscale saat desktop dibuka dan ditutup setelah boot.
- Reproduksi kendala Alt+Tab pada keyboard fisik sebelum mengubah pemetaan tombol.

## Integrasi UI

- Sumber aturan UI ada di `~/projects/ai/ai-thinking/UI.md`. Codex membacanya melalui instruksi di `~/.codex/AGENTS.md`. Claude Code dan Antigravity memakai `rules/ui-design.md` di bawah `~/.claude` dan `~/.gemini/config`. Skill tetap berasal dari `~/.agents/skills`. CLI berbagi konfigurasi utama dan hanya menukar autentikasi.
- Uji terisolasi 16 Desember 2026 memperlihatkan Codex 0.177.4 memuat `unslop:unslop` dan Claude Code 2.1.319 memuat `unslop` serta aturan UI. Antigravity CLI 1.5.30 terhenti sebelum discovery karena sandbox menolak listener lokal. Verifikasi live berikutnya perlu membuktikan pemanggilan skill dari permintaan UI tanpa menyebut namanya pada ketiga agent.
