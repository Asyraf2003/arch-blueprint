# Public readiness audit — 2026-10-08

**Disposition: jangan mengubah repository lama menjadi public.** Pertahankan original private; siapkan repository public baru dari tree yang telah disanitasi dengan histori awal baru. Ini rekomendasi, bukan tindakan publikasi/rewrite yang telah dilakukan.

`scripts/audit-public.py` memeriksa tracked, untracked, ignored working files, semua blob refs/reflog dan object lokal termasuk unreachable/unmapped, Git config serta jumlah varian author/committer. Output hanya category/path/object/counts; nilai yang match tidak dicetak. Raw report mode 0600 di luar repo (`/tmp/arch-blueprint-public-audit.json`), bukan artifact public.

Initial full-object scan: 152 working files, 617 historical blobs, tiga varian author identity (sebelum commit implementasi). Tidak ditemukan match kategori private-key, provider-token, password-hash, secret-assignment atau credential-URL pada scan tersebut. Ini heuristik; false negative dan pola baru tetap mungkin. Test fixtures/regex scanner sendiri dan nama email dalam SSH URL adalah contoh false positive yang harus dibedakan saat review. Jumlah berubah ketika implementasi baru ditambahkan/di-commit; gunakan script untuk snapshot terakhir.

## Temuan material

| Kategori | Path/batas | Disposition |
|---|---|---|
| MAC Bluetooth | CURRENT_STATE dan historinya | Hapus nilai spesifik dari current handoff; cukup controller hci0/behavior. Histori private tetap memuat nilai lama |
| UUID filesystem lama | core/etc-snapshots/00-baseline/fstab, core/storage/00-baseline/lsblk-f.txt, docs/41-etc-fstab.md serta history | Historical private evidence; jangan ekspor ke public. Installer selalu membuat UUID fresh |
| SSH fingerprint/private-artifact hashes | docs/19-private-recovery.md, docs/22-clean-reconstruction-checkpoint-2026-10-06.md dan history | Bukan secret private key, tetapi metadata personal yang tidak diperlukan public. Recovery path/template boleh public; identity specifics tetap private |
| Author/host/dev metadata | Git history, historical home/etc evidence, docs/46-etc-host-identity.md | Review identity/contact/domain/IP dan path pribadi sebelum ekspor. Akun `asyraf` dalam desired adalah canonical operator intent; keputusan public account policy harus jelas |
| Generated binary | ignored __pycache__ | Bukan source; di-ignore dan tidak dikomit |
| Proprietary Windows reference | repo pc/raw EXE/SCR/SYS/ICC, OEM Dolby XML | Tidak ada import ke arch-blueprint. Lisensi redistribusi belum proven; XML juga memiliki security-key OEM. Jangan ekspor reference repo/raw berdasarkan lisensi MIT blueprint |

Tidak ada Wi-Fi profile, rclone.conf, SSH private key, biometric model, provider authentication state atau credential runtime yang sengaja diimpor. `.gitignore` diperluas untuk nama runtime sensitif, tetapi ignore bukan boundary keamanan: force-add dan histori tetap harus diaudit.

## Cara mengulang

```bash
python3 scripts/audit-public.py --output /tmp/arch-blueprint-public-audit.json
```

Review report lokal tanpa mempaste matched credential. Jika credential nyata ditemukan, lakukan provider revocation/rotation melalui owner; jangan menganggap menghapus working file menghapus secret dari histori. Jangan otomatis rewrite history, garbage-collect object atau mengubah GitHub visibility.

## Tree public yang disarankan

NumberPad upstream v7.2.3 menggunakan GPLv2. Patch derivative dan source terpasang mempertahankan lisensi/notice tersebut; lihat THIRD_PARTY_NOTICES.md. Lisensi MIT top-level tidak mengganti lisensi pihak ketiga.

Candidate allowlist: install.sh, installer/, desired/, pilot/, tests/, scripts/audit-public.py, .github/workflows/, LICENSE, THIRD_PARTY_NOTICES.md, .gitignore, README, docs/25-installer-architecture.md, docs/26-hardware-feature-parity.md dan prosedur recovery public yang hanya berisi target/mode/template. Dokumen internal handoff/evidence/ADR perlu sanitation tersendiri; tidak otomatis ikut allowlist.

Exporter belum membuat repo baru/publish karena operator belum mengotorisasi keputusan publikasi. Sesudah sanitation, audit tree kandidat, review license/dependency/source attribution, buat commit awal baru di repository public terpisah hanya dengan persetujuan operator. Original tetap private sebagai evidence archive. Jangan membawa `.git` original atau raw Windows payload ke repo baru.

Private runtime tetap di filesystem root terenkripsi dan vault eksternal. Public template tidak memerlukan token/fingerprint per operator untuk menjalankan installer. Credential target selalu dipulihkan interaktif, tidak melalui source default.
