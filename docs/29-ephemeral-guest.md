# Ephemeral guest — Arch/Openbox

Akun `guest` sudah diprovision pada host, dengan password pilihan pemilik melalui input tersembunyi. Aplikasi memakai instalasi sistem yang sama. HOME, browser, cache, Downloads dan konfigurasi runtime guest terpisah dari operator dan dibuang sebelum sesi berikutnya diterima. Tidak ada password plaintext, token, SSH key atau profil login operator dalam source/baseline.

## Apply, verify, reset dan rollback

```sh
bash scripts/setup-guest.sh apply
bash scripts/setup-guest.sh verify
bash scripts/setup-guest.sh reset
bash scripts/setup-guest.sh rollback
```

Apply adalah entry point tunggal. Prasyarat paket: `python nftables acl pam systemd util-linux networkmanager openbox xorg-xinit polkit bluez-utils dbus`, aplikasi desktop baseline yang sudah terpasang, serta akses root melalui sudo. Paket yang hilang dilaporkan tanpa menjalankan upgrade diam-diam; bila perlu gunakan transaksi penuh `pacman -Syu --needed`. Tidak ada instalasi aplikasi kedua untuk guest.

Provisioning pertama dan apply setelah rollback meminta password pilihan pemilik melalui prompt tersembunyi. Replay mempertahankan password aktif. Bootstrap root dapat memakai `python3 desired/host/zenbook/guest/manage.py apply --password-stdin` dengan FD private; nilainya tidak menjadi argv, log, file canonical, baseline atau journal. Guest tidak boleh mengganti password akun permanennya; root tetap dapat merotasinya melalui provider native.

Login dari TTY lokal menjalankan `exec startx`; keluar Openbox juga logout TTY. Gunakan `Super+Shift+X` atau menu Guest → Logout. Account gate hanya menerima `login` lokal dan `systemd-user`, bukan SSH/su/runuser. Guest tidak mendapat supplementary group, sudo, SSH/GitHub agent, Drive timer, private provider atau administrasi service.

Apply menolak guest aktif. Setelah provisioning pertama, host `reconcile.sh apply/verify` dan `update-pc` merekonsiliasi guest yang enabled. Entry point installer yang masih berada di branch terpisah tidak dipindah; assembly installer dapat memanggil command apply di atas setelah paket tersedia.

Rollback menolak guest aktif, membersihkan runtime guest, mengunci akun dan mengganti shell ke nologin sebelum mengembalikan PAM serta menghapus policy/unit/helper/firewall/baseline guest. UID tetap disimpan terkunci untuk mencegah reuse. Backup/journal root 0600 berada di `/var/lib/arch-blueprint/guest/`, tanpa shadow/password. Edit manual pada file managed menyebabkan penolakan, bukan ditimpa. Rollback dapat diulang dan apply dapat dipakai kembali. Helper startup desktop umum tetap tersedia karena dimiliki boundary shared dan dipakai operator, bukan oleh akun guest.

## Lifecycle dan gagal aman

Disk `/home/guest` kosong, root-owned mode `000`. PAM menyiapkan HOME **sebelum** `session include system-local-login`, sehingga user manager dan aplikasi D-Bus melihat tmpfs yang sama. `pam_succeed_if` melewati hook untuk akun lain; helper guest yang hilang tidak menutup login operator. Native auth, Howdy, nologin dan password anchor tetap dipertahankan. Helper privileged menjalankan Python isolated (`-I`).

Helper root `/usr/local/libexec/arch-guest-session` memakai flock `/run/arch-guest` serta lease PID/start-time login. Login paralel ditolak. Sebelum menerima login baru, helper memeriksa logind, nft dan ACL; menghentikan hanya manager guest yang sudah tidak memiliki borrower session; lalu membersihkan orphan melalui PID fd dan UID check. Manager-class logind bukan sesi borrower. Tidak ada global kill atau restart logind.

Normal unmount diikuti tmpfs baru dengan `nosuid,nodev,noswap`, batas 50% RAM dan 256k inode. Baseline root-owned disalin sebelum HOME diserahkan ke guest. Seed gagal → unmount dan disk HOME tetap tertutup. Logind yang tidak dapat diperiksa, mount asing, proses yang belum mati, disk HOME tak dikenal atau baseline tidak terpercaya → penolakan. PAM/user-manager guest membatasi core dump ke nol agar memori credential tidak disimpan di luar HOME.

Close hanya berwenang atas lease login yang cocok. Jika PAM/login masih memegang HOME atau native session masih menutup, cleanup ditunda sambil menyelesaikan teardown PAM; login berikutnya wajib menyelesaikan reset secara sinkron. Tidak ada penghapusan HOME sesi guest yang masih aktif dan tidak ada forced/lazy unmount. Reset juga membersihkan file UID guest pada `/tmp`, `/var/tmp`, `/dev/shm`, native mail/lock spools, dan profil NetworkManager yang eksklusif `user:guest`. Profil/file operator tidak dipilih.

Reboot/power loss tidak bergantung pada script shutdown: tmpfs tidak dapat menjadi disk HOME lama pada boot berikutnya dan tidak memakai swap. Tidak ada lingering guest. Semantik mengikuti [tmpfs](https://man.archlinux.org/man/tmpfs.5.en) dan [pam_exec](https://man.archlinux.org/man/pam_exec.8.en). Namespace HOME per PAM saja tidak digunakan karena user manager systemd berada di luar namespace login tersebut.

## Shared/private dan layanan

`guest/features.json` mengklasifikasikan script, file dan command. Script canonical baru tanpa klasifikasi membuat build gagal. Integrasi perubahan main mempertahankan `copilot-mode-watch` dan `pc` sebagai PRIVATE, serta mempertahankan perbaikan ketahanan Git dan penyaringan backup pada `update-pc`. Tambah source dan deklarasi SHARED sekali; baseline dihasilkan otomatis. `openbox/autostart-shared` adalah satu source startup umum untuk kedua profil, dipublikasikan sebagai `/usr/local/libexec/arch-blueprint-openbox-shared` oleh deployment native. Wrapper masing-masing hanya menambahkan lifecycle/private policy miliknya. Tidak ada dua salinan common startup yang dipelihara manual.

Generator memakai `openbox/rc.xml` canonical, membuang private Execute keybind termasuk nested keychain, dan mempertahankan workspace/window controls. Inisialisasi modifier Mod3 Copilot juga memakai startup bersama; watcher mode PC/AI tetap hanya milik operator. Terminal, browser, launcher umum, screenshot, audio/brightness OSD, wallpaper, emoji, Touchégg, Alacritty dan Dunst memakai source umum. `secure-launch` memilih UID nyata; operator tetap mendapat biometric gating dan Brave Vulkan. Path command memakai HOME masing-masing. Tidak ada copy/symlink seluruh HOME, bin atau config operator.

Drive, vault/backup, GitHub/SSH, administrasi database, maintenance repository serta aggregate PC/AI operator tidak masuk guest. HOME operator harus tetap miliknya dengan 0700. Tabel nft khusus `inet arch_guest` menolak UID guest menuju alamat lokal host, IPv4/IPv6, termasuk localhost dan IP LAN host. Internet/layanan remote tetap tersedia. Tabel lain tidak di-flush. Direktori Unix socket database mendapat ACL deny khusus guest, diterapkan tanpa restart dan dipulihkan oleh service ExecStartPre. Sintaks mengikuti [nft](https://man.archlinux.org/man/nft.8.en) dan [JSON schema](https://man.archlinux.org/man/libnftables-json.5.en).

**Keputusan pemilik:** guest tidak boleh pair/trust/remove Bluetooth. System-bus policy juga menolak agent registration, property writes dan direct connect yang dapat memulai pairing. Kontrol sementara menggunakan action Polkit khusus dan helper pkexec dengan argumen terbatas: on/off atau connect/disconnect ke device yang sudah paired. Hanya guest lokal aktif yang mendapat action tersebut. Tidak ada grant sudo atau systemd manage-units; operator memakai jalur semula. Pairing/credential Bluetooth operator tetap utuh.

## Proof otomatis dan host

`python3 tests/test-guest.py`: 35 kontrak, termasuk baseline, private filtering, PAM, complete apply/reapply/verify/rollback/reapply, secret input, active-session refusal, delayed/busy close, crash recovery, PID reuse, sudo denial, Bluetooth helper validation dan Polkit scope.

`sudo unshare --mount --net --pid --fork --mount-proc python3 tests/test-guest-linux.py --inside`: 8 tes kernel/native PAM/nft/Unix ACL/private D-Bus pada fixture disposable. Account database/mount/network fixture terisolasi; sistem tidak dimatikan untuk simulasi power loss. Enam suite operator menambahkan 59 regresi: total **102 tests**. Fixture D-Bus CI memasang `dbus-tests`, pemilik Ubuntu `dbus-test-tool` ([package reference](https://manpages.ubuntu.com/manpages/noble/man1/dbus-test-tool.1.html)). CI juga memeriksa ShellCheck, Bash syntax, unit systemd dan pilot candidates. [PR #180](https://github.com/Asyraf2003/arch-blueprint/pull/180) memuat hasil check revisi final; run 39926887356 adalah proof historis revisi 95-test sebelum host fixes.

Proof pada host dapat diulang dengan:

```sh
sudo python3 tests/verify-guest-host.py --xvfb /path/to/Xvfb
```

Password memakai prompt tersembunyi. Harness membuat transient service root untuk memakai PAM `login` dan manager guest nyata, lalu menjalankan Openbox/Brave/aplikasi yang sudah ada pada display virtual terpisah. Ia tidak mengganti VT atau menghentikan operator. Dua sesi berturut-turut menguji profile browser, Downloads, perubahan config dan mail spool; semuanya hilang ketika sesi kedua mulai. Reset aktif ditolak; noswap/core=0, wallpaper, shortcut terminal/file manager dan secure launcher diperiksa. D-Bus policy diuji pada bus private tanpa mengubah radio/perangkat fisik. Tanpa `--xvfb`, browser memakai mode headless.

Host menggunakan temporary Xvfb dari paket resmi Arch `xorg-server-xvfb` 21.1.25-2, cocok dengan Xorg terpasang; signature diperiksa memakai `pacman-key --verify` sebelum ekstraksi. Paket aplikasi/desktop host tidak diinstal ulang. Untuk mengulang proof GUI, gunakan Xvfb yang sudah terpasang atau unduh paket melalui URL `pacman -Sp --print-format '%l' xorg-server-xvfb`, periksa `.sig` dengan keyring Arch, lalu ekstrak executable sementara. Ini test fixture, bukan desired aplikasi kedua.

Hasil/screenshot berada di `/var/lib/arch-blueprint/guest/host-proof/`; report tidak berisi password. Host apply berulang, rollback dua kali, reapply, PAM account operator, UID firewall dan Unix ACL lulus. Koneksi libX11 guest tanpa cookie ke display operator :0 ditolak. Hash lima file konfigurasi live operator tetap sama dan sesi seat0/browser operator tetap berjalan. Pemilik kemudian mengonfirmasi login guest dari TTY2 fisik berhasil dan menerima fitur sebagai selesai, tanpa tuning tambahan; [issue #174](https://github.com/Asyraf2003/arch-blueprint/issues/174) ditutup berdasarkan acceptance tersebut.

Batas bukti: login PAM, desktop virtual host, dan login TTY2 fisik sudah terbukti (TTY2 berdasarkan konfirmasi pemilik). Hardware aktif (audio/brightness/radio) dan normal reboot tidak diuji terpisah; ini batas bukti yang diterima pemilik, bukan pekerjaan tuning lanjutan. Bluetooth class/controller tidak diekspos saat kebijakan radio OFF yang sudah ada berlaku. NumberPad custom/AI yang memerlukan privilege operator tidak diberikan dengan grup/sudo tambahan. Ekspor sengaja ke USB/cloud berada di luar lifecycle HOME. Snapshot proof berisi data uji, bukan sesi akun pihak ketiga. Tidak ada force shutdown, reboot, reset profil atau logout operator yang dilakukan.

## File dibuat/diubah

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
desired/host/zenbook/guest/80-arch-guest-bluetooth.conf
desired/host/zenbook/guest/99-arch-guest.conf
desired/host/zenbook/guest/arch-guest-firewall.service
desired/host/zenbook/guest/autostart
desired/host/zenbook/guest/bash_profile
desired/host/zenbook/guest/bashrc
desired/host/zenbook/guest/bluetooth-device
desired/host/zenbook/guest/features.json
desired/host/zenbook/guest/manage.py
desired/host/zenbook/guest/org.archblueprint.guest.bluetooth.policy
desired/host/zenbook/guest/session.py
desired/host/zenbook/guest/xinitrc
desired/host/zenbook/openbox/autostart
desired/host/zenbook/openbox/autostart-shared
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
tests/verify-guest-host.py
```
