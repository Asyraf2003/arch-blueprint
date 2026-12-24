# ZapFast Blueprint Overlay (Rolling-Release-Safe)

Patch lokal untuk klien WhatsApp native **ZapFast** (`github.com/crmne/zapfast`, lisensi MIT):

- `0001-blueprint-vc-swap-view.patch`: menambahkan tukar posisi tampilan video call 1:1 (utama saya ↔ utama lawan bicara) lewat klik langsung pada pratinjau pojok kanan atas maupun tombol ikon swap di pojok atas, tanpa menyentuh protokol Meta/WhatsApp.

## Mekanisme aman rolling release (`pacman`/`yay -Syu`)

- Paket upstream `zapfast-bin` tetap dimiliki penuh oleh `pacman`/`yay` di `/usr/bin/zapfast` (tidak memakai `IgnorePkg` dan tidak pernah menimpa file milik pacman).
- Biner hasil patch disimpan di direktori milik Blueprint sendiri:
  - `~/.local/lib/blueprint/zapfast/zapfast-<versi>`
  - `~/.local/lib/blueprint/zapfast/current` → symlink ke versi aktif
  - `~/.local/bin/zapfast` → symlink ke `~/.local/lib/blueprint/zapfast/current`
- `secure-launch zapfast` (`Super + W`) memilih `~/.local/lib/blueprint/zapfast/current` bila ada dan otomatis *fallback* ke `/usr/bin/zapfast` bawaan bila belum dibangun atau bila terjadi konflik patch di versi upstream baru.
- `update pc` otomatis memeriksa versi `zapfast-bin` yang terpasang terhadap `version.txt` + `patch.sha256` dan membangun ulang overlay jika versi upstream naik.
