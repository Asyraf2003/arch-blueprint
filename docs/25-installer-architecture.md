# Installer rekonstruksi UM3406GA

Keputusan operator 2026-10-08: satu entry point Arch ISO, otomatisasi konfigurasi yang diterima, reboot/resume, tes aman dan audit public. Ini memperluas runbook manual menjadi implementasi; aturan ownership dan bukti tetap berlaku. Izin menulis implementasi tidak berarti izin memformat workstation development.

## Ownership dan keputusan

- `install.sh` memilih fase. Bash + checkpoint file biasa + flock cukup; tidak ada reconciler terus-menerus atau reverse-sync.
- pacstrap/pacman/makepkg/yay memiliki lifecycle paket; systemd memiliki boot/service/user manager; mkinitcpio/ukify/sbctl memiliki UKI/signature. Installer menggunakan mekanisme native tersebut.
- Konfigurasi user disalin dari `desired/` ke file biasa, dengan pemeriksaan bytes, mode dan owner. Installer tidak mengganti implementasi GREEN.
- Reconciler input/gesture/SSH tetap pemilik specialisasi. Mode `apply-independent` baru mencoba semua komponen; mode `apply`/`verify` lama tetap strict. DMI bukan gate; topology touchpad, IR, TPM dan interface aktual menjadi gate.
- Native manifest menambahkan `acpid`, `zram-generator`, `systemd-ukify`: dua capability pertama sudah diwajibkan dokumen; ukify diperlukan untuk UKI dan policy PCR signed native. Tidak ada paket ASUS generik berdasarkan merek.
- Layout eksplisit: GPT, ESP 1 GiB `/boot`, sisa disk LUKS2/ext4 `/`, home di root, tanpa swap disk. ESP diperbesar untuk dua UKI dan fallback, bukan menyalin ukuran ESP historis. Zram memakai setengah RAM, zstd, priority 100. Ukuran/algoritma lama tidak tercatat sebagai kontrak exact; default native ini merupakan keputusan implementasi dalam misi yang diotorisasi.
- Password root/user melalui `passwd`, LUKS melalui `cryptsetup`. Tidak ada plaintext password di checkpoint, argv atau log installer.
- Static DNS 8.8.8.8/1.1.1.1 dan NetworkManager mengikuti kontrak; koneksi Wi-Fi dibuat ulang melalui nmtui pada first boot. SSID/PSK tidak diimpor dari workstation development.
- Bluetooth daemon boot-enabled, `[Policy] AutoEnable=false`, dan oneshot boot `rfkill block bluetooth` sesudah restore rfkill native. `bt on/off` tetap pemilik operasi manual. Tidak ada auto `bt on`.
- Black wallpaper yang semula hanya berada di folder personal diregenerasi sebagai PNG hitam. Tidak ada asset Windows yang disalin.
- Timer Drive Sync tidak enabled secara permanen oleh installer. Wrapper session canonical tetap menjalankan `ds on` ketika Openbox dimulai; tanpa private rclone, transfer gagal dan dilaporkan sebagai GAP. Transfer bulk tidak menjadi gate workstation.
- Akun tetap `asyraf` 1000:1000 sesuai canonical; username bukan prompt kebijakan baru. Sudo NOPASSWD unrestricted tetap keputusan operator yang diterima.

## Checkpoint dan batas crash

ISO menulis GUID/UUID fresh ke journal `/mnt/boot/arch-blueprint/` sebelum LUKS/ext4. `pending` dicatat dan disinkronkan sebelum write, `done` sesudah exact identity proof. Jika proses mati sesudah write tetapi sebelum `done`, identity yang cocok dapat diadopsi tanpa mengulang write.

`--resume` tidak memiliki jalur pemanggilan sfdisk, luksFormat atau mkfs. Ia hanya memilih ESP bertag, membaca journal sebagai data tervalidasi (bukan `source`), mencocokkan GPT/partition/filesystem identity, unlock dan mount. Jika LUKS/ext4 belum selesai, ia STOP; format yang ambigu harus dipulihkan eksplisit. Rerun `bash install.sh` pada disk bertag juga ditolak.

**Batas nyata:** crash sebelum ESP/journal siap atau pada format yang tidak menyisakan identity valid memerlukan recovery manual dari ISO. Installer tidak dapat menjamin format atomik terhadap power loss. Resume otomatis tidak menebak dan tidak mengulangi operasi destruktif. Jangan menghapus checkpoint untuk memaksa format.

Sesudah bootstrap, snapshot committed dari `git archive` berada di `/opt/arch-blueprint`, root-owned. Resume service mengeksekusi snapshot tersebut, bukan repo user yang mutable. Journal target `/var/lib/arch-blueprint` berada di root terenkripsi. Repo maintenance user disediakan di path canonical dengan origin HTTPS tanpa credential. Jika kandidat diinstal dari work branch, local `main` menunjuk snapshot kandidat; update-pc perlu kandidat tersebut benar-benar diterima di origin/main sebelum fast-forward normal dapat berjalan. Installer tidak memalsukan release atau mendorong branch ke remote.

Fase nondestruktif berstatus `running`/`failed` boleh diulang; `done` dilewati. Retry optional mencoba yang belum selesai, bukan redeploy payload sukses di atas perubahan user. Verifikasi terkini tetap membaca keadaan aktual. Flok menolak dua proses installer target.

Service first boot mengambil tty9, bukan autologin root. Tty1 tetap login biasa. nmtui hanya dibuka bila internet belum tersedia. Tidak ada restart loop: setelah semua fase independen dicoba dan report selesai, service dinonaktifkan; kegagalan kritis mempertahankan gate resume. Root report mode 0600. Journal ESP harus dianggap private metadata, bukan bahan public.

## Security closure

Fresh ISO mensyaratkan Secure Boot disabled untuk boot UKI unsigned pertama. Baseline lama yang meminta Secure Boot enabled tetap kontrak akhir; disabled pada tahap bootstrap dilaporkan GAP, bukan GREEN. Installer tidak mengubah firmware secara otomatis.

`--secure-boot` hanya berlaku pada target bertanda/identity cocok, membutuhkan TTY, konfirmasi `ENROLL` dan firmware Setup Mode. Ia membuat key hierarchy baru native sbctl, menandatangani artifact sebelum enrollment, dan menyertakan Microsoft trust. Firmware enable + reboot proof tetap eksplisit.

Jika systemd menyediakan `--tpm2-public-key-policyref`, native ukify membuat policy signed PCR11 hanya untuk fase `enter-initrd` dengan `PolicyRef=initrd`. Key lokal bukan source public. mkinitcpio membaca `/etc/kernel/uki.conf`, dan sbctl tetap menandatangani UKI. `--enroll-tpm` setelah reboot Secure Boot menguji recovery passphrase lalu meminta `TPM` untuk policy PCR7 + signed PCR11 initrd. Kernel update menggunakan regenerasi/signing native. Tanpa interface policy tersebut, TPM convenience STOP/GAP dan password boot dipertahankan. Jangan memakai PCR kosong atau claim TPM bekerja hanya karena token tersedia. Token lama dipertahankan, bukan dihapus tanpa keputusan.

Perilaku initrd/signature ini berdasar [ukify manual](https://man.archlinux.org/man/ukify.1) dan [systemd-cryptenroll manual](https://man.archlinux.org/man/systemd-cryptenroll.1). Keduanya membuktikan capability upstream, bukan boot workstation. UKI preset/generation mengikuti [mkinitcpio manual](https://man.archlinux.org/man/mkinitcpio.8); zram config mengikuti [zram-generator.conf manual](https://man.archlinux.org/man/zram-generator.conf.5).

PAM memvalidasi **kedua** file package-owned sebelum write; hanya menambah Howdy sufficient pada anchor yang unik, sesudah pam_nologin dan sebelum password include. Kontradiksi anchor/aktivasi mengakhiri fase critical. File original disimpan private untuk recovery; tidak menyalin keseluruhan PAM dari snapshot historis. IR `/dev/video2` harus dibuktikan sebelum aktivasi; kamera berbeda memerlukan adaptasi eksplisit.

## Proof dan batas validasi

`tests/check.sh`: mock fase first boot/resume, error propagation Bash, checkpoint, pending write, identity adoption, locking, dry-run traps, parser data dan semantic PAM. Bash syntax, ShellCheck, XML/JSON/static payload dan unit systemd turut diperiksa. Tidak menjalankan pacman target, block-device mutation, TPM atau firmware di development host.

Mock PASS tidak membuktikan hardware fresh install. Proof target mencakup report per package/config/service, source identity, boot entry/current path, kernel/UKI, private recovery dan explicit GAP behavior. `--verify-session` menambah bukti process/service/DPMS/display saat X11 berjalan. Face/password, speaker/mic, UX gesture/NumberPad, workload GPU/video/NPU, private remote dan security reboot tetap memerlukan proof real.
