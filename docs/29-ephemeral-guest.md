# Ephemeral guest — Arch/Openbox

Guest memakai paket aplikasi sistem yang sama. HOME, browser, download, cache dan konfigurasi runtime terpisah dari `asyraf`. Source baseline berasal dari repository; tidak mengambil HOME, credential, private user service atau symlink konfigurasi operator.

## Entry point

```sh
bash scripts/setup-guest.sh apply
bash scripts/setup-guest.sh verify
bash scripts/setup-guest.sh reset
bash scripts/setup-guest.sh rollback
```

Apply pertama meminta password pilihan pemilik melalui prompt tersembunyi. Replay mempertahankan password aktif. Root/bootstrap dapat memakai `python3 desired/host/zenbook/guest/manage.py apply --password-stdin` melalui FD private; jangan menaruh nilai password dalam command/history. Password tidak masuk source, argv, baseline atau journal. Guest tidak boleh merotasi password akun permanennya; root tetap dapat memakai native password tools.

Prasyarat: Arch, root melalui sudo, paket `python nftables acl pam systemd util-linux networkmanager openbox xorg-xinit`, dan paket aplikasi desktop yang sudah dipakai operator. Wrapper melaporkan paket yang hilang, tanpa upgrade sistem otomatis. Jika diperlukan, pasang melalui transaksi penuh `pacman -Syu --needed` terlebih dahulu. Tidak ada instalasi aplikasi kedua untuk guest.

Login guest dilakukan pada TTY lokal. Profile menjalankan `exec startx`, sehingga keluar Openbox juga logout TTY. Gunakan `Super+Shift+X` atau menu Guest → Logout. SSH dan su/runuser ke guest ditolak oleh account gate; tidak ada sudo atau supplementary group guest.

Setelah provisioning pertama, host `reconcile.sh apply/verify` dan `update-pc` meregenerasi/memeriksa guest yang sudah enabled. Apply menolak guest aktif. Provisioning pertama tetap eksplisit karena membutuhkan password eksternal. Installer yang masih ada di branch terpisah tidak digabung atau diubah; command di atas adalah entry point yang dapat dipanggil assembly installer.

## Lifecycle dan failure recovery

Disk `/home/guest` kosong, root-owned mode `000`. PAM menyiapkan tmpfs **sebelum** `session include system-local-login`, sehingga user manager systemd dan aplikasi D-Bus melihat HOME yang sama. Native PAM guard melewati helper sepenuhnya untuk akun selain guest; helper guest yang hilang tidak menutup login operator. Native auth, Howdy dan nologin anchor dipertahankan.

Helper root `/usr/local/libexec/arch-guest-session` memakai flock `/run/arch-guest` dan lease PID/start-time login. Satu sesi guest diperbolehkan. Sebelum login baru diterima, helper memeriksa logind, firewall dan ACL socket, menghentikan hanya user manager guest yang tidak lagi memiliki sesi aktif, serta membersihkan orphan dengan PID fd dan UID check. Tidak ada global kill, restart logind, atau forced/lazy unmount.

HOME lama di-unmount normal. Tmpfs baru memakai `nosuid,nodev`, batas 50% RAM dan 256k inode. Baseline root-owned disalin sebelum kepemilikan HOME diserahkan kepada guest. Kegagalan seed → unmount dan disk HOME tetap tertutup. Logind tidak dapat diperiksa, mount asing, proses yang belum mati, file tak dikenal pada disk HOME, atau symlink/pemilik baseline yang salah → login/reset ditolak. Tidak menghapus data ketika sesi guest aktif.

Close hanya berwenang atas lease login yang cocok. Jika logind masih menyatakan sesi aktif ketika close hook dipanggil, cleanup ditunda; login berikutnya harus menyelesaikannya sebelum diterima. File milik guest pada `/tmp`, `/var/tmp`, `/dev/shm`, dan profil NetworkManager yang eksklusif `user:guest` juga dibersihkan. File dan profil operator tidak dipilih.

Reboot/power loss tidak bergantung pada script shutdown: tmpfs tidak menjadi disk HOME pada boot berikutnya. Tidak ada lingering guest. Semantik ini mengikuti [tmpfs](https://man.archlinux.org/man/tmpfs.5.en) dan [pam_exec](https://man.archlinux.org/man/pam_exec.8.en). Namespace HOME khusus PAM saja tidak digunakan karena user manager systemd berada di luar namespace login tersebut.

## Shared/private dan isolasi

`desired/host/zenbook/guest/features.json` mengklasifikasikan script, file dan command. Semua script canonical harus diberi klasifikasi; script baru tanpa klasifikasi membuat build gagal. Tambahkan fitur SHARED sekali pada source canonical dan manifest; baseline dibuat otomatis, bukan source kedua yang diedit manual.

Generator memakai `openbox/rc.xml` canonical dan membuang Execute keybind yang tidak diizinkan, termasuk nested keychain dan private dispatcher domain. Window/workspace controls, launcher aplikasi, screenshot, audio/brightness OSD, wallpaper, emoji, Touchégg, Alacritty dan Dunst memakai source umum. Menu guest tidak membaca menu personal. `secure-launch` memilih identitas UID nyata; jalur biometrik operator dan flag Brave Vulkan tetap dipertahankan. Path runtime memakai HOME masing-masing.

Drive, vault/backup, GitHub/SSH, administrasi database, maintenance repository dan aggregate PC/AI operator tidak diberikan. HOME operator harus tetap miliknya dengan mode `0700`; apply menolak invariant yang berbeda. Tidak ada penyalinan NVM, token, browser profile atau private service.

Tabel nft khusus `inet arch_guest` menolak traffic UID guest ke alamat lokal host, termasuk localhost dan IP LAN host, IPv4/IPv6. Internet/layanan remote tetap dapat digunakan. Tabel firewall lain tidak di-flush. Direktori Unix socket MariaDB/PostgreSQL/PHP-FPM memiliki ACL deny khusus guest; apply langsung tanpa restart service, dan unit ExecStartPre memulihkannya pada start berikutnya. Polkit guest menolak administrasi/pembacaan secret sistem dan mengizinkan kontrol sesi/hardware biasa serta koneksi Wi-Fi miliknya. Aturan mengikuti [nft](https://man.archlinux.org/man/nft.8.en) dan [JSON schema](https://man.archlinux.org/man/libnftables-json.5.en).

## Rollback

Rollback menolak guest aktif, membersihkan runtime guest, lalu mengunci akun dan mengganti shell ke nologin **sebelum** mengembalikan PAM asli dan menghapus helper/policy/unit/firewall/baseline. Akun/UID disimpan terkunci untuk menghindari UID reuse. Backup/journal root mode `0600` di `/var/lib/arch-blueprint/guest/` tidak berisi shadow/password. Edit manual pada file managed menyebabkan rollback berhenti, bukan ditimpa. Rollback dapat diulang; apply sesudahnya membuka shell dan meminta password melalui jalur eksternal.

## Proof dan keterbatasan

`python3 tests/test-guest.py`: deterministic baseline, private filtering, PAM anchors, provisioning penuh berulang, external password, journal tanpa secret, rollback/reapply, reservation/login paralel, active-session refusal, delayed close, orphan, crash/partial seed dan provider failure.

`python3 tests/test-guest-linux.py`: actual tmpfs mount/unmount, recovery dan simulasi power loss dengan keluar namespace tanpa close hook. CI privileged memakai mount/PID/network namespace disposable untuk native PAM password/session, UID guest terpisah, file/browser-state fixture, penolakan baca operator, login ulang, bypass PAM operator ketika helper hilang, serta nft kernel dengan server localhost. Logind/systemd dimodelkan karena fixture tidak mem-boot systemd; ini bukan bukti desktop/hardware Arch fisik.

Sandbox lokal memblokir sudo, host systemd bus, nft netlink dan pemetaan UID kedua. Akun guest/password/PAM host belum diaktifkan. Status CI/final ada di CURRENT_STATE. Jangan menganggap unit/mock PASS sebagai login fisik atau hardware GREEN.

Proof host setelah apply: login guest pada TTY kosong, buka browser, buat file Downloads, logout Openbox, login ulang dan pastikan data/profil hilang. Periksa session/profile `asyraf` tetap normal. Reboot proof dilakukan pada jadwal reboot biasa; simulasi namespace cukup untuk power loss tanpa mematikan perangkat paksa. Tes tidak me-reboot, logout operator atau mengubah paket host.

Batas nyata: HOME memakai RAM dan dapat memakai swap bila kemudian diaktifkan; HOME lama tetap tidak digunakan setelah boot. Ekspor sengaja ke USB/cloud di luar lifecycle HOME. Perangkat Wi-Fi/Bluetooth merupakan resource host bersama; pairing Bluetooth tersimpan oleh daemon sistem, bukan profil HOME. NumberPad custom/AI saat ini memerlukan grup input/i2c/uinput atau sudo operator dan belum diberikan kepada guest dengan privilege tambahan; touchpad dan hardware umum memakai jalur seat/provider native. NumberPad guest dan semua interaksi hardware fisik tetap belum terverifikasi.

## Bukti delivery

[CI 39926177883](https://github.com/Asyraf2003/arch-blueprint/actions/runs/39926177883) pada head fungsional `b3e1d7d` lulus seluruh 95 tests: 29 kontrak guest, 7 integrasi kernel/PAM/nft/Unix ACL, dan 59 regresi operator. ShellCheck, Bash syntax, validasi unit systemd dan pilot candidate juga PASS. Ini tetap terpisah dari aktivasi/proof desktop fisik. [Issue #174](https://github.com/Asyraf2003/arch-blueprint/issues/174) melacak acceptance host; perubahan dikirim melalui [PR #180](https://github.com/Asyraf2003/arch-blueprint/pull/180).

File yang dibuat/diubah pada changeset ini:

```text
.github/workflows/guest.yml
.gitignore
CURRENT_STATE.md
README.md
desired/host/zenbook/bash/bashrc
desired/host/zenbook/bin/bt
desired/host/zenbook/bin/secure-launch
desired/host/zenbook/bin/update-pc
desired/host/zenbook/bin/wifi
desired/host/zenbook/bin/wp
desired/host/zenbook/bin/zenbook-shortcut
desired/host/zenbook/desktop/rofi/emoji-grid.rasi
desired/host/zenbook/guest/50-arch-guest.rules
desired/host/zenbook/guest/70-arch-guest-uaccess.rules
desired/host/zenbook/guest/arch-guest-firewall.service
desired/host/zenbook/guest/autostart
desired/host/zenbook/guest/bash_profile
desired/host/zenbook/guest/bashrc
desired/host/zenbook/guest/features.json
desired/host/zenbook/guest/manage.py
desired/host/zenbook/guest/session.py
desired/host/zenbook/guest/xinitrc
desired/host/zenbook/openbox/rc.xml
desired/host/zenbook/reconcile.sh
desired/host/zenbook/wallpaper/black.ppm
desired/host/zenbook/wallpaper/mountain.jpg
desired/host/zenbook/wallpaper/nakal.png
docs/29-ephemeral-guest.md
pilot/local-workflow-scripts.sh
scripts/setup-guest.sh
tests/test-guest-linux.py
tests/test-guest.py
tests/test-zenbook-kbd-osd-watcher.py
```
