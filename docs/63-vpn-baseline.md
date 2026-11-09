# VPN Baseline (WireGuard + Secrets Policy)

## Scope
Blueprint ini mendokumentasikan baseline VPN di sistem ini:
- WireGuard (kernel + tools)
- Helper lokal `vpn on/off` (wrapper)
- Kebijakan secrets: TIDAK ADA key/config real di Git

---

## Evidence (current system)
- WireGuard kernel module tersedia dan bisa dimuat:
  - `sudo modprobe wireguard` => OK
  - module path dimiliki paket kernel `linux` (bukan DKMS)
- Tools tersedia:
  - `wg`, `wg-quick` dari `wireguard-tools`
- Config directory:
  - `/etc/wireguard/*.conf` (mengandung secrets)

---

## Important: configs contain secrets
`/etc/wireguard/*.conf` biasanya mengandung:
- `PrivateKey` (SECRET)
- `PresharedKey` (SECRET, jika ada)
- endpoint/AllowedIPs (sensitive metadata)

Rule:
- Jangan pernah commit file `.conf` real ke Git.
- Simpan secrets di Bitwarden.
- Di repo, hanya simpan template: `*.conf.example` TANPA `PrivateKey`/`PresharedKey`.

---

## Incident note (real evidence)
Pernah ditemukan:
- `/etc/wireguard/protonvpn.conf` world-readable + mengandung `PrivateKey` (high risk).
Remediation:
- Permission dikunci `0600 root:root`.
- File dikosongkan (0 bytes) dan config harus diregenerate dari ProtonVPN.
- Backup lokal dibuat dengan suffix `REVOKE_ME.<timestamp>` untuk forensik sementara.

---

## Usage
### Direct WireGuard
- Up:
  - `sudo wg-quick up <name>`
- Down:
  - `sudo wg-quick down <name>`
- Status:
  - `sudo wg`

Catatan:
- Unit template ada: `wg-quick@.service` (default disabled).
- Jika mau persist, dokumentasikan interface yang dipakai dan enable unit yang sesuai.

### Helper (wrapper)
Sistem ini memakai helper `vpn on/off` (custom script) untuk:
- bring up interface
- (optional) static route endpoint via gateway WiFi
- nft rules (policy routing)

Helper dianggap bagian dari workflow dan harus didokumentasikan di `/home` / dotfiles repo.

---

## Migration rules (new PC)
- Jangan copy config real dari Git.
- Restore file template dulu, lalu isi secrets via Bitwarden / provider portal.
- Pastikan permission:
  - `/etc/wireguard/*.conf` => `0600 root:root`
- Verify:
  - `sudo modprobe wireguard`
  - `command -v wg wg-quick`
  - `sudo wg-quick up <iface>` lalu `sudo wg`
  - `curl ifconfig.me` (atau bukti rute berubah) sesuai kebutuhan

---

## Cleanup / packages
- `wireguard-tools`: KEEP (required)
- `wireguard-dkms`: REMOVE candidate bila module sudah built-in kernel (umumnya iya di Arch kernel modern).
  Evidence check:
  - `modinfo -n wireguard` path harus dari `/usr/lib/modules/...` dan owned by `linux` package.


## Proton Free through NetworkManager WireGuard (2026-11-09)

**Canonical runtime:** NetworkManager profile `proton-wg`, imported once on the host from a Proton-generated Linux WireGuard `.conf`. This replaces the Proton CLI/keyring dependency for VPN controls. `desired/host/zenbook/bin/vpn` uses `nmcli` only, and Copilot+V toggles the same helper through `zenbook-shortcut`.

Commands: `vpn on|off|status|toggle`. Status is read from the active NetworkManager WireGuard profile and shown as `VPN=ON/OFF`. Operations are idempotent, serialized per user and verified by readback. A missing or incorrectly typed profile fails closed. Profile `connection.autoconnect` is disabled so the operator controls the tunnel explicitly. No credentials or private keys are stored in Git.

**Native evidence:** User imported `arch-US-FREE-25.conf` as `proton-wg` (NetworkManager UUID `eaf255a2-7dce-4efb-9980-9b4d6fff20ce`); connection active; public IPv4 `149.40.62.55`, IPv4 route for 1.1.1.1 through `proton-wg`. Tailscale TSMP pong from `poco-f6-1` (100.65.40.96) in 49 ms. Before migration, Proton CLI/WireGuard to SG-FREE#23 also passed but generated repetitive GNOME Keyring prompts when accessed via shortcut. The legacy official Proton CLI remains installed until the local NetworkManager path is fully verified; the new shortcut does not invoke it.

**Reconstruction:** Never commit/download provider `.conf` to this repo. On the new host, create fresh WireGuard config in Proton account, install `networkmanager` and `wireguard-tools`, import with `nmcli connection import type wireguard file <private-config-path>`, rename connection to `proton-wg` if necessary, then `nmcli connection modify proton-wg connection.autoconnect no`. Restrict file permissions to `0600`; remove local download after successful import if no longer needed. Provision each host separately.

**Acceptance still required:** `vpn status` ON with imported profile; `vpn off` and `vpn on` change NetworkManager state without GNOME Keyring/polkit dialogs; both physical Copilot+V directions show only transient notifications; Tailscale peer access remains intact. The unrelated historical direct-WireGuard notes above describe the old helper and are not used by this current implementation.
