# Arch Blueprint — rekonstruksi Zenbook UM3406GA

Installer Arch Linux untuk workstation pribadi ASUS Zenbook UM3406GA: satu perintah dari Arch ISO, reboot otomatis, lalu lanjut ke akun TTY → `startx` → Openbox. Konfigurasi canonical berada di `desired/`; secret tetap di Bitwarden/runtime private.

Installer ini adalah kandidat yang harus diuji fresh install terpisah. Mock/static PASS tidak berarti boot, hardware, biometric atau Secure Boot pada target baru sudah GREEN. Checkpoint terkini ada di [CURRENT_STATE.md](CURRENT_STATE.md).

## Requirements dan recovery

- Arch ISO x86_64 terkini, boot **UEFI**, Secure Boot disabled selama bootstrap pertama.
- Internet dari ISO; koneksi Wi-Fi dibuat kembali via NetworkManager pada boot pertama bila diperlukan.
- Seluruh disk target akan dihapus: minimal 64 GiB, saran ruang cukup untuk toolchain/AUR. Pastikan disk backup/recovery tidak dipilih.
- Daya AC, waktu cukup untuk build AUR (terutama dlib/Howdy), dan ruang unduh.
- Backup data serta akses firmware/USB recovery. Bitwarden dan 2FA harus dapat diakses dari perangkat lain.
- Recovery LUKS passphrase disimpan off-machine oleh operator; password root/user ditetapkan baru secara interaktif.
- Tiga private artifact terpisah: SSH key, rclone root, rclone user. Jangan commit file tersebut.

Target akun canonical adalah **asyraf**, UID/GID **1000:1000**, Bash, wheel, dan sudo unrestricted NOPASSWD yang telah diterima operator. Installer ini bukan pembuat user generic. Root/user/LUKS password tidak dibaca dari repo.

Layout: GPT → ESP 1 GiB `/boot` + sisa disk LUKS2 → ext4 `/`; home di root, zram setengah RAM, tanpa swap disk. UKI `linux` menjadi firmware boot primary, `linux-lts` tersedia lewat fallback systemd-boot. Password LUKS tetap diperlukan sebelum TPM enrollment.

## Quick Start dari Arch ISO

Gunakan revisi repository yang **sudah memuat install.sh**. Branch implementasi harus tersedia di remote/diterima sebelum clone remote dapat menggunakannya; status release/branch lokal dicatat di CURRENT_STATE. Pada ISO root shell:

```bash
# Sambungkan internet terlebih dahulu, misalnya melalui iwctl untuk Wi-Fi.
pacman -Sy --needed git
git clone https://github.com/Asyraf2003/arch-blueprint.git
cd arch-blueprint
bash install.sh
```

Repository private masih membutuhkan GitHub authentication/transport yang Anda miliki. Jangan menaruh PAT di URL clone atau file source. Jika pengujian memakai work branch yang belum ada di remote, bawa clone/commit kandidat melalui media recovery dan jalankan perintah yang sama dari clone tersebut.

Perintah utama adalah **`bash install.sh`**. Untuk membaca rencana tanpa root, internet, disk write atau checkpoint:

```bash
bash install.sh --dry-run
```

Prompt yang wajib:

1. Path **whole disk**, lalu ketik `ERASE /dev/...` persis dan `READY` untuk kesiapan recovery. Disk/descendant mounted, swap/holder aktif atau media ISO aktif ditolak.
2. Passphrase LUKS melalui cryptsetup, lalu unlock. Catat passphrase secara aman di vault eksternal.
3. Password root dan user melalui passwd.
4. Bila koneksi belum tersedia sesudah reboot, nmtui meminta koneksi/secret Wi-Fi lokal.

First boot juga menawarkan satu prompt optional untuk private recovery/re-enrollment. Pilih `y` untuk memulihkan dari file eksternal; `N` meneruskan instalasi dan mempertahankan GAP recovery di laporan.

Installer tidak meminta username/model tuning yang sudah ditentukan canonical. Build AUR/provider diproses otomatis sebagai operator non-root; ini menggunakan sumber upstream dan lifecycle native, bukan salinan binary dari workstation lama. Error fitur independen dicatat lalu instalasi lainnya diteruskan.

## Reboot dan resume

Setelah bootstrap/boot proof, installer reboot otomatis. Lepas media ISO. Boot target, masukkan passphrase LUKS; continuation berjalan pada **tty9**. Untuk melihat continuation gunakan Ctrl+Alt+F9; Ctrl+Alt+F1 kembali ke login biasa.

First boot memasang manifest native/AUR, payload user, service, Howdy/PAM bila IR sesuai, reconciler host, NVM/Node, Neovim providers, Codex dan Claude. Setelah semua tahap independen dicoba, service dinonaktifkan dan report ditulis. Kegagalan critical STOP; service tidak membuat retry loop.

Checkpoint sukses dilewati saat rerun. Tahap nondestruktif gagal/terputus dicoba ulang. **Resume tidak mengulang format disk.** Identity GPT/ESP/LUKS/ext4 harus cocok; checkpoint bukan izin untuk menebak disk.

## Login dan verifikasi

Login TTY sebagai asyraf. Jalankan:

```bash
startx
```

Di terminal Openbox:

```bash
bash /opt/arch-blueprint/install.sh --verify-session
sudo bash /opt/arch-blueprint/install.sh --verify
sudo cat /var/lib/arch-blueprint/report.tsv
```

Root report: `/var/lib/arch-blueprint/report.tsv` (0600). Session report: `~/.local/state/arch-blueprint/session-report.txt`. Report PASS membuktikan pemeriksaan yang disebut dalam baris; GAP tetap ditampilkan untuk behavior yang belum dapat dibuktikan otomatis.

Contoh **format**, bukan hasil pengujian physical sesi ini:

```text
root-identity       PASS    this installation ext4 UUID mounted as /
payload-.xinitrc    PASS    canonical bytes/owner/mode
secure-boot         GAP     disabled; final security is not GREEN
ssh-private         GAP     restore separate external private key
provider-claude     FAILED  executable/version; authentication remains external
npu-workload        GAP     supported runtime + real workload + result proof required
SUMMARY             FAILED=1 GAP=...    No end-to-end GREEN inferred
```

Verifikasi actual: speaker/mic, face/password fallback, shortcuts, touchpad/NumberPad, gesture 3/4 jari, suspend/resume, Git/SSH/provider login. Jangan menyebut Dolby aktif karena speaker berbunyi, NPU sukses karena accel0 ada, atau GPU video/DRM sukses karena paket tersedia. [Feature matrix](docs/26-hardware-feature-parity.md) mencatat status dan backlog setiap capability.

## Recovery ketika satu tahap gagal

Periksa checkpoint/report tanpa perubahan:

```bash
sudo bash /opt/arch-blueprint/install.sh --status
systemctl status arch-blueprint-resume.service
```

Bila boot target masih berhasil tetapi fase critical belum selesai:

```bash
sudo systemctl restart arch-blueprint-resume.service
```

Lihat diagnosis langsung di tty9. Perbaiki koneksi dengan `nmtui` bila diperlukan. Sesudah automatic continuation sudah selesai, ulangi tahap independen yang gagal:

```bash
sudo bash /opt/arch-blueprint/install.sh --retry-optional
```

Jika tidak dapat boot, kembali ke ISO dengan internet, gunakan **commit installer yang sama**, lalu:

```bash
cd arch-blueprint
bash install.sh --resume
```

Pilih existing partition **AB-ESP**, bukan whole disk. Resume unlock/mount exact identity dan melanjutkan bootstrap/configure nondestruktif. Ia dapat memakai mount yang masih ada bila identity cocok. Fresh command pada disk dengan tag installer ditolak.

Jika crash terjadi sebelum ESP journal tersedia, atau LUKS/ext4 format tidak menyisakan UUID valid, resume **STOP dengan diagnosis**. Inspect GPT/header/filesystem dari ISO dan pulihkan secara eksplisit; jangan menghapus checkpoint atau memaksa mkfs. Tidak ada jaminan bahwa format disk atomik terhadap power loss. [Arsitektur/recovery](docs/25-installer-architecture.md) menjelaskan batas ini.

PAM anchor conflict STOP sebelum activation candidate ditulis. Backup native ada di `/etc/pam.d/{sudo,login}.pre-arch-blueprint`; pulihkan melalui root recovery shell setelah diagnosis, lalu ulangi fase. Jangan menimpa PAM dari snapshot historis.

## Private recovery dan re-enrollment

Pulihkan tiga file dari vault ke media/path **di luar repository**, lalu:

```bash
sudo bash /opt/arch-blueprint/install.sh --recover-private
```

Prompt meminta path file terpisah root-rclone, user-rclone, SSH-key; kosong melewati artifact. Owner/mode 0700 directory dan 0600 file diterapkan. Source recovery tetap berada di media eksternal dan perlu diamankan oleh operator. SSH TPM agent meminta passphrase key hanya untuk enrollment credential lokal. Tidak mengirim secret ke Git.

Howdy re-enroll dapat dipilih melalui prompt bila IR/PAM siap. Test real face auth dan fallback password sesudahnya. Codex/Claude/browser/provider di-authenticate ulang melalui provider; tidak membawa token sesi lama. Proyek/source dipulihkan dari repository masing-masing; database development melalui migrations/seeds.

Secure Boot adalah closure terpisah pada **target yang dibuat installer**:

```bash
sudo bash /opt/arch-blueprint/install.sh --secure-boot
```

Membutuhkan firmware Setup Mode dan konfirmasi `ENROLL`; keys/signatures dibuat native. Sesudahnya enable Secure Boot di firmware dan reboot. Kemudian:

```bash
sudo bash /opt/arch-blueprint/install.sh --verify
sudo bash /opt/arch-blueprint/install.sh --enroll-tpm
```

TPM membutuhkan support signed initrd policy, Secure Boot enabled, passphrase recovery yang terbukti, konfirmasi `TPM`, dan signed UKI hasil reboot. Jika tidak tersedia, tetap password boot + GAP. Installer tidak memaksa reset firmware atau menghapus keyslot lama. Test auto-unlock **dan** passphrase recovery sebelum security GREEN.

## Otomatis dan batas kompatibilitas

Otomatis: storage bootstrap, akun, native/AUR intent, UKI/fallback, DNS/NM, zram, native service, Bluetooth daemon/radio OFF, shell/terminal/Openbox/shortcut/script/Neovim payload, reconciler specialisasi, serta provider installer. Radio Bluetooth ON/OFF manual lewat `bt`. Wi-Fi critical/automatic sesudah profil dibuat.

Re-enrollment/recovery: biometrik, Wi-Fi secret, SSH/rclone private files, TPM credential, firmware trust, provider sessions dan proyek/data. Report tidak menyembunyikan kebutuhan ini. Timer Drive Sync tidak enabled permanen oleh installer; canonical Openbox session wrapper tetap menjalankan `ds on` saat session mulai. Tanpa rclone private, backup memiliki GAP; login/startx tetap dapat berjalan.

PC lain boleh melewati preflight meski DMI berbeda, tetapi dukungan tetap UM3406GA. Layout/account/policy tetap host-scoped; NumberPad hanya diterapkan pada exact ASUP1415 topology, Howdy pada IR yang proven, SSH TPM pada TPM2 yang tersedia. Fitur optional unsupported dicatat; prasyarat boot/storage/password/Wi-Fi tetap critical. Jangan menganggap semua perangkat ASUS kompatibel.

## Development dan kesiapan public

```bash
bash tests/check.sh                 # memerlukan python3, bash, rg, shellcheck
python3 scripts/audit-public.py --output /tmp/arch-blueprint-public-audit.json
```

Tes tidak memformat disk, mengubah LUKS/firmware atau memasang paket pada workstation development. Fresh physical install membutuhkan izin eksekusi terpisah. Histori original memuat metadata personal; rekomendasi: original tetap private, public repo baru dari tree tersanitasi dan histori bersih. [Audit public](docs/27-public-readiness-audit.md) mencatat temuan dan batas scan. Visibilitas/histori tidak diubah oleh installer.

Dokumen detail: [runbook](docs/21-clean-reconstruction-runbook.md), [architecture](docs/25-installer-architecture.md), [doctrine](PROJECT_DOCTRINE.md), [agent rules](AGENTS.md). README cukup untuk alur operasional; CURRENT_STATE tetap satu handoff mutable.
