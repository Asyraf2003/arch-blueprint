# Struktur Arch Blueprint

Tujuannya agar lingkungan kerja dapat dibangun ulang dari konfigurasi Git dan input privat yang dikelola terpisah.

- `crates/cli` menerima perintah dan pemanggilan melalui symlink.
- `crates/app` mengatur operasi melalui BlueprintEngine.
- `crates/domain` memuat kebijakan. `crates/ports` mendefinisikan kontrak layanan.
- `crates/adapters` menangani Linux, perangkat, layanan dan proses.
- `desired/host/zenbook` menyimpan konfigurasi host, termasuk `etc/`, `home/` dan sesi Wayland.
