# Ephemeral guest — Arch/labwc

Akun `guest` sudah diprovision pada host, dengan password pilihan pemilik melalui input tersembunyi. Aplikasi memakai instalasi sistem yang sama. HOME, browser, cache, Downloads dan konfigurasi runtime guest terpisah dari operator dan dibuang sebelum sesi berikutnya diterima. Tidak ada password plaintext, token, SSH key atau profil login operator dalam source/baseline.

## Verify dan reset

```sh
sudo blueprint guest-session verify
sudo blueprint guest-session reset
```

Prasyarat paket: `nftables acl pam systemd util-linux networkmanager labwc-blueprint swaybg polkit bluez-utils dbus`, aplikasi desktop baseline yang sudah terpasang, serta akses root melalui sudo. Tidak ada instalasi aplikasi kedua untuk guest.

Guest tidak boleh mengganti password akun permanennya; root tetap dapat merotasinya melalui provider native.

Setelah autentikasi di TTY lokal, profil login guest menjalankan labwc dan membuka wallpaper gunung lewat `blueprint wp on`. Guest langsung sampai di desktop. Gunakan Super + Shift + X atau menu Guest → Logout untuk kembali ke prompt login. Account gate hanya menerima `login` lokal dan `systemd-user`, bukan SSH/su/runuser. Guest tidak mendapat supplementary group, sudo, SSH/GitHub agent, Drive timer, private provider atau administrasi service.

## Lifecycle dan gagal aman

Disk `/home/guest` kosong, root-owned mode `000`. PAM menyiapkan HOME **sebelum** `session include system-local-login`, sehingga user manager dan aplikasi D-Bus melihat tmpfs yang sama. `pam_succeed_if` melewati hook untuk akun lain; helper guest yang hilang tidak menutup login operator. Native auth, Howdy, nologin dan password anchor tetap dipertahankan. Helper privileged menjalankan Python isolated (`-I`).

Helper root `/usr/local/libexec/arch-guest-session` memakai flock `/run/arch-guest` serta lease PID/start-time login. Login paralel ditolak. Sebelum menerima login baru, helper memeriksa logind, nft dan ACL; menghentikan hanya manager guest yang sudah tidak memiliki borrower session; lalu membersihkan orphan melalui PID fd dan UID check. Manager-class logind bukan sesi borrower. Tidak ada global kill atau restart logind.

Normal unmount diikuti tmpfs baru dengan `nosuid,nodev,noswap`, batas 50% RAM dan 256k inode. Baseline root-owned disalin sebelum HOME diserahkan ke guest. Seed gagal → unmount dan disk HOME tetap tertutup. Logind yang tidak dapat diperiksa, mount asing, proses yang belum mati, disk HOME tak dikenal atau baseline tidak terpercaya → penolakan. PAM/user-manager guest membatasi core dump ke nol agar memori credential tidak disimpan di luar HOME.

Close hanya berwenang atas lease login yang cocok. Jika PAM/login masih memegang HOME atau native session masih menutup, cleanup ditunda sambil menyelesaikan teardown PAM; login berikutnya wajib menyelesaikan reset secara sinkron. Tidak ada penghapusan HOME sesi guest yang masih aktif dan tidak ada forced/lazy unmount. Reset juga membersihkan file UID guest pada `/tmp`, `/var/tmp`, `/dev/shm`, native mail/lock spools, dan profil NetworkManager yang eksklusif `user:guest`. Profil/file operator tidak dipilih.

Reboot/power loss tidak bergantung pada script shutdown: tmpfs tidak dapat menjadi disk HOME lama pada boot berikutnya dan tidak memakai swap. Tidak ada lingering guest. Semantik mengikuti [tmpfs](https://man.archlinux.org/man/tmpfs.5.en) dan [pam_exec](https://man.archlinux.org/man/pam_exec.8.en). Namespace HOME per PAM saja tidak digunakan karena user manager systemd berada di luar namespace login tersebut.

## Shared/private dan layanan

Konfigurasi guest memiliki daftar shortcut sendiri di `desired/host/zenbook/guest/labwc/rc.xml`. Geser tiga jari mengatur jendela atau menampilkan desktop. Geser empat jari secara horizontal berpindah workspace. Kedua sesi memakai implementasi gesture pada paket `labwc-blueprint`. Launcher, wallpaper, screenshot dan aplikasi berjalan sebagai guest.

File `desired/host/zenbook/etc/arch-blueprint/guest-features.json` memuat daftar file bersama dan direktori socket privat. Pada host yang akun dan PAM guest-nya sudah diprovisikan, terapkan file deklaratif dari root checkout ke seed milik root. PAM membaca seed ini saat login berikutnya.

```sh
policy=desired/host/zenbook/etc/arch-blueprint/guest-features.json
seed=/usr/local/share/arch-blueprint/guest-home
jq -r '.shared_files | to_entries[] | [.key,.value] | @tsv' "$policy" |
  while IFS="$(printf '\t')" read -r source relative; do
    sudo install -Dm644 -- "$source" "$seed/$relative" || exit 1
  done
sudo install -Dm644 "$policy" /etc/arch-blueprint/guest-features.json
sudo install -Dm644 desired/host/zenbook/etc/tmpfiles.d/arch-guest-sockets.conf /etc/tmpfiles.d/arch-guest-sockets.conf
sudo systemd-tmpfiles --create /etc/tmpfiles.d/arch-guest-sockets.conf
sudo /usr/local/libexec/arch-guest-session verify
```

Drive, vault/backup, GitHub/SSH, administrasi database, maintenance repository serta aggregate PC/AI operator tidak masuk guest. HOME operator harus tetap miliknya dengan 0700. Tabel nft khusus `inet arch_guest` menolak UID guest menuju alamat lokal host, IPv4/IPv6, termasuk localhost dan IP LAN host. Internet/layanan remote tetap tersedia. Tabel lain tidak di-flush. Direktori Unix socket database mendapat ACL deny khusus guest, diterapkan tanpa restart oleh tmpfiles saat boot untuk MariaDB/PHP-FPM dan oleh ExecStartPre saat service berjalan. Sintaks mengikuti [nft](https://man.archlinux.org/man/nft.8.en) dan [JSON schema](https://man.archlinux.org/man/libnftables-json.5.en).

**Keputusan pemilik:** guest tidak boleh pair/trust/remove Bluetooth. System-bus policy juga menolak agent registration, property writes dan direct connect yang dapat memulai pairing. Kontrol sementara menggunakan action Polkit khusus dan helper pkexec dengan argumen terbatas: on/off atau connect/disconnect ke device yang sudah paired. Hanya guest lokal aktif yang mendapat action tersebut. Tidak ada grant sudo atau systemd manage-units; operator memakai jalur semula. Pairing/credential Bluetooth operator tetap utuh.

## Bukti

Pada 12 Desember 2026, autentikasi dan pengecekan akun melalui PAM `login` berhasil. Dua sesi pada TTY8 memakai profil login terpasang dan backend headless labwc. Tangkapan layar guest cocok dengan wallpaper gunung, dan file penanda dari sesi pertama hilang sebelum sesi kedua. Setelah pengujian, disk HOME kembali kosong dan tersegel. Pemeriksaan langsung pada panel dan touchpad fisik belum dilakukan untuk migrasi ini.

Bukti X11 lama, prosedur provisioning awal, dan pengujian isolasi historis tercatat di [PR #180](https://github.com/Asyraf2003/arch-blueprint/pull/180) dan [issue #174](https://github.com/Asyraf2003/arch-blueprint/issues/174).
