use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct InfoPcOptions {
    pub help: bool,
    pub features: bool,
    pub full: bool,
    pub json: bool,
    pub open: bool,
}

pub fn parse_info_pc_args(args: &[String]) -> DomainResult<InfoPcOptions> {
    let mut opts = InfoPcOptions::default();
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" | "help" => {
                opts.help = true;
                return Ok(opts);
            }
            "--features" => opts.features = true,
            "--full" => opts.full = true,
            "--json" => opts.json = true,
            "--open" => opts.open = true,
            other => {
                return Err(DomainError::InvalidArgument(format!(
                    "info pc: opsi tidak dikenal `{other}` (gunakan `--features`, `--full`, `--json`, atau `--open`)"
                )));
            }
        }
    }
    Ok(opts)
}

/// Formats `path` using a leading `~` when inside `home` (never `file:///home/...`).
pub fn tilde_path(path: &str, home: &str) -> String {
    let home_trimmed = home.trim_end_matches('/');
    if home_trimmed.is_empty() {
        return path.to_string();
    }
    if path == home_trimmed {
        "~".to_string()
    } else if let Some(rest) = path.strip_prefix(home_trimmed) {
        if rest.starts_with('/') {
            format!("~{rest}")
        } else {
            path.to_string()
        }
    } else {
        path.to_string()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CleanPcMode {
    Help,
    Preview,
    Interactive,
    Apply,
}

pub fn parse_clean_pc_args(args: &[String]) -> DomainResult<CleanPcMode> {
    let mut saw_preview = false;
    let mut saw_apply = false;
    for arg in args {
        match arg.as_str() {
            "-h" | "--help" | "help" => return Ok(CleanPcMode::Help),
            "--preview" | "--dry-run" => saw_preview = true,
            "--yes" | "-y" | "--apply" => saw_apply = true,
            other => {
                return Err(DomainError::InvalidArgument(format!(
                    "clean pc: opsi tidak dikenal `{other}` (gunakan `--preview`, `--yes`, atau tanpa argumen untuk konfirmasi interaktif)"
                )));
            }
        }
    }
    match (saw_preview, saw_apply) {
        (true, true) => Err(DomainError::InvalidArgument(
            "clean pc: tidak bisa menggabungkan `--preview` dan `--yes`".into(),
        )),
        (true, false) => Ok(CleanPcMode::Preview),
        (false, true) => Ok(CleanPcMode::Apply),
        (false, false) => Ok(CleanPcMode::Interactive),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaintenanceRoute {
    Help(&'static str),
    UpdatePc(Vec<String>),
    InfoPc(Vec<String>),
    CleanPc(Vec<String>),
    RamAudit(Vec<String>),
    HardwareSnapshot(Vec<String>),
    Hostname(Vec<String>),
}

pub fn parse_maintenance_args(command: &str, args: &[String]) -> DomainResult<MaintenanceRoute> {
    match command {
        "update" => match args.first().map(String::as_str) {
            Some("pc") => Ok(MaintenanceRoute::UpdatePc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: update pc [--git-only | --packages-only | --dry-run]\nDetails: update-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: update pc [options]".into())),
        },
        "update-pc" => Ok(MaintenanceRoute::UpdatePc(args.to_vec())),
        "info" => match args.first().map(String::as_str) {
            Some("pc") => Ok(MaintenanceRoute::InfoPc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: info pc [--features | --full | --json | --open]\nDetails: info-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: info pc [options]".into())),
        },
        "info-pc" => Ok(MaintenanceRoute::InfoPc(args.to_vec())),
        "clean" => match args.first().map(String::as_str) {
            None => Ok(MaintenanceRoute::CleanPc(vec!["--preview".to_string()])),
            Some("pc" | "system") => Ok(MaintenanceRoute::CleanPc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: clean pc [--preview | --yes]\nDetails: clean-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: clean pc [options]".into())),
        },
        "clean-pc" => Ok(MaintenanceRoute::CleanPc(args.to_vec())),
        "ram-audit" => Ok(MaintenanceRoute::RamAudit(args.to_vec())),
        "laptop-hardware-snapshot" => Ok(MaintenanceRoute::HardwareSnapshot(args.to_vec())),
        "hostname" => Ok(MaintenanceRoute::Hostname(args.to_vec())),
        other => Err(DomainError::NotFound(format!(
            "maintenance: unknown command `{other}`"
        ))),
    }
}

/// Returns a reason string if `path` or `content` looks like private/secret material
/// that must never be published to Git.
pub fn detect_secret(path: &str, content: &str) -> Option<&'static str> {
    let lower_path = path.to_ascii_lowercase();
    let file_name = lower_path.rsplit('/').next().unwrap_or(&lower_path);

    if file_name.starts_with(".env")
        || file_name.ends_with(".key")
        || file_name.ends_with(".pem")
        || file_name.ends_with(".p12")
        || file_name.ends_with(".kdbx")
        || file_name.contains("privatekey")
        || file_name.contains("presharedkey")
    {
        return Some("private/credential filename blocked from Git publication");
    }

    // PEM private keys & known token prefixes (constructed via concat! so this file never self-triggers)
    for needle in [
        concat!("-----BEGIN ", "PRIVATE KEY-----"),
        concat!("-----BEGIN RSA ", "PRIVATE KEY-----"),
        concat!("-----BEGIN OPENSSH ", "PRIVATE KEY-----"),
        concat!("-----BEGIN EC ", "PRIVATE KEY-----"),
        concat!("-----BEGIN PGP ", "PRIVATE KEY BLOCK-----"),
        concat!("AGE-SECRET-", "KEY-1"),
        concat!("gh", "p_"),
        concat!("gh", "o_"),
        concat!("github_", "pat_"),
        concat!("sk-", "ant-"),
    ] {
        if content.contains(needle) {
            return Some("literal private key or API token detected");
        }
    }

    // Embedded basic-auth credentials in URLs: http(s)://user:pass@host
    for scheme in ["http://", "https://"] {
        let mut rest = content;
        while let Some(idx) = rest.find(scheme) {
            let after = &rest[idx + scheme.len()..];
            let end = after
                .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ')' | '>' | '/'))
                .unwrap_or(after.len());
            let authority = &after[..end];
            if let Some((userinfo, host)) = authority.split_once('@') {
                let is_doc_host = host.eq_ignore_ascii_case("example.com")
                    || host.eq_ignore_ascii_case("example.org")
                    || host.eq_ignore_ascii_case("example.net");
                if !is_doc_host {
                    if let Some((u, p)) = userinfo.split_once(':') {
                        if !u.is_empty() && !p.is_empty() {
                            return Some("embedded URL credentials detected");
                        }
                    }
                }
            }
            rest = &after[end..];
        }
    }

    // Key=value / JSON secret fields with literal non-template values.
    // Skip Rust/Python/Shell source code files where field names appear in parser logic.
    let is_code = lower_path.ends_with(".rs")
        || lower_path.ends_with(".py")
        || lower_path.ends_with(".sh")
        || lower_path.ends_with(".md");
    if !is_code {
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with(';') {
                continue;
            }
            let sep = trimmed.find('=').or_else(|| trimmed.find(':'));
            let Some(pos) = sep else { continue };
            let key = trimmed[..pos]
                .trim()
                .trim_matches(|c| matches!(c, '"' | '\'' | '{' | '[' | ' '))
                .to_ascii_lowercase();
            let is_secret_key = matches!(
                key.as_str(),
                "password"
                    | "passwd"
                    | "secret"
                    | "api_key"
                    | "access_token"
                    | "refresh_token"
                    | "oauth_token"
                    | "client_secret"
                    | "private_key"
                    | "privatekey"
                    | "presharedkey"
            ) || key.ends_with("_password")
                || key.ends_with("_secret")
                || key.ends_with("_token")
                || key.ends_with("_private_key");
            if !is_secret_key {
                continue;
            }
            let val = trimmed[pos + 1..]
                .trim()
                .trim_end_matches([',', '}', ']', ';'])
                .trim()
                .trim_matches(['"', '\'', ';']);
            let is_placeholder = val.is_empty()
                || val.starts_with('$')
                || val.starts_with('%')
                || val.starts_with('<')
                || val.starts_with('{')
                || matches!(val, "null" | "None" | "false" | "true" | "basic");
            if !is_placeholder {
                return Some("literal secret/password field value detected");
            }
        }
    }

    None
}

/// Compare two `infopc.md` documents ignoring volatile per-second ticks
/// (`Diperbarui`, uptime/load, battery live draw/percent, RAM/Swap, live sensors/free/wpctl)
/// so files are rewritten only when actual machine state/config/packages/services change.
pub fn infopc_semantically_equal(existing: &str, candidate: &str) -> bool {
    fn normalize(text: &str) -> Vec<&str> {
        let mut out = Vec::new();
        let mut skip_section = false;
        for line in text.lines() {
            if let Some(heading) = line.strip_prefix("### ") {
                skip_section = matches!(
                    heading.trim(),
                    "Baterai (sysfs)"
                        | "Memori (free -h)"
                        | "Sensor (sensors)"
                        | "Audio (wpctl status)"
                );
                out.push(line);
                continue;
            }
            if line.starts_with("## ") {
                skip_section = false;
            }
            if skip_section {
                continue;
            }
            if line.starts_with("> Diperbarui:")
                || line.starts_with("<!-- updated:")
                || line.starts_with("| Uptime / Load |")
                || line.starts_with("| Lama Menyala / Load |")
                || line.starts_with("| Baterai |")
                || line.starts_with("| Perkiraan Durasi |")
                || line.starts_with("| RAM Terpakai / Total |")
                || line.starts_with("| RAM |")
                || line.starts_with("| Swap |")
                || line.starts_with("| VRAM GPU |")
            {
                continue;
            }
            out.push(line);
        }
        out
    }
    normalize(existing) == normalize(candidate)
}

/// Renders `~/documents/infopc-sistem.md`: penjelasan sistem Personal Arch v2
/// (tujuan, arsitektur, otomatisasi/auto, fitur utama & AI, keamanan, dan perawatan)
/// agar operator dapat membacanya kapan saja lewat `cat ~/documents/infopc-sistem.md`.
pub fn render_infopc_system_guide_md(
    hostname: &str,
    ts: &str,
    bin_tilde: &str,
    os_logs_tilde: &str,
    tech_md_tilde: &str,
) -> String {
    format!(
        "# Panduan Sistem & Fitur PC — {hostname}\n\n\
> Diperbarui: {ts} · Mesin: **Arch Blueprint Rust Engine** (`{bin_tilde}`) · Teknis mesin: `{tech_md_tilde}` · Log: `{os_logs_tilde}`\n\n\
## 1. Tujuan & Prinsip Sistem (Personal Arch v2)\n\n\
- **Tujuan utama:** satu sistem komputasi pribadi yang dipahami dan dikendalikan secara vertikal dari hardware sampai desktop, dengan kompleksitas permanen serendah mungkin dan siap direkonstruksi bersih dari Git + input pemulihan terpisah.\n\
- **Arch-native base:** `pacman` dan `systemd` tetap memegang siklus hidup paket/layanan; tidak ada lapisan manajemen distro paralel.\n\
- **Rust-only custom CLI:** seluruh perintah kustom, shortcut, dan daemon lokal berada di satu biner Rust multi-call (`{bin_tilde}`), dengan library native C/C++ dimuat *on-demand* via `dlopen` agar eksekusi CLI tetap sub-milidetik.\n\
- **Git sebagai sumber intent:** konfigurasi kanonik tersimpan di repo `arch-blueprint` dan dimaterialisasi satu arah (`canonical -> live`), sedangkan rahasia/kredensial tetap berada di luar Git.\n\n\
## 2. Otomatisasi & Perilaku Cerdas (Auto)\n\n\
### Daya & Baterai (`bat auto` di dalam `bat idle-daemon`)\n\
- **Harian & idle:** tetap di **`bat 2` (`balanced` + `epp 2`)** — saat diam CPU AMD otomatis turun ke `~0,62 GHz` / C-states dalam dan kipas berhenti, sementara layar OLED mati otomatis sesuai `bat .N` (default 3 menit) lalu suspend sesuai `bat ..N`.\n\
- **Baterai rendah tanpa charger (`<= 10%`):** otomatis masuk **`bat 1` (`quiet` + `epp 1` + layar SDR hemat OLED)**, keluar kembali ke `bat 2` saat baterai `>= 15%` atau begitu charger dicolok.\n\
- **Kunci keras baterai kritis (`<= 5%`, tidak dicas):** terkunci keras di **`bat 1`** (menolak `bat 2/3`, `bat power2/3`, dan `epp 2/3`) untuk mencegah *voltage sag* mati mendadak. Begitu charger dicolok, kunci langsung batal, mode kembali ke `bat 2` bila sebelumnya di `bat 1` (5–15%), dan kontrol manual di charger bebas penuh.\n\
- **Aplikasi berat & beban tinggi AC:** saat **`GTA V`**, **`llama-server` (AI Local)**, atau **`OBS`** aktif (selama tidak di kunci baterai rendah), atau saat colok charger dengan beban **CPU/GPU `>= 70%` selama `>= 15 detik`** (cooldown `< 45%` selama `>= 20 detik`), sistem otomatis naik ke **`bat 3` (`performance` + `epp 3`)** dan kembali ke `bat 2` setelah selesai.\n\
- **Pengaman cas penuh (`FullChargeGuard`):** jika charger masih tercolok pada **`100%`** dengan batas isi `> 80%` terus-menerus selama **5 menit**, batas pengisian otomatis diturunkan ke **`80%`** untuk menghentikan *trickle top-up* (batas yang sudah `<= 80%` tidak diubah).\n\
- **Override manual:** menjalankan `bat 1|2|3` atau `bat power1|2|3` langsung menjeda auto untuk sesi aktif (`AUTO_BAT=PAUSED`); jalankan `bat auto on` untuk mengaktifkan kembali atau `bat auto off` untuk mematikan permanen.\n\n\
### Layar OLED, HDR10 Zero-Blink & Mode Malam\n\
- **HDR10 Zero-Blink (`F12`):** panel OLED tetap pada kontainer 10-bit PQ sejak login (0 kedip modeset). Tekan **`F12` polos** untuk siklus **`SDR / auto / HDR`** (`Fn + F12` tetap `F12` standar / Inspect browser). Mode `auto` otomatis naik HDR10 400-nit saat film/game aktif (deteksi PQ surface, media/game window, idle-inhibit, AMD VCN/GPU).\n\
- **Proteksi OLED:** *pixel shift* `±1 px / 60 detik` (`oled`), *soft-dim* otomatis setelah 3 menit idle di HDR `ON`, dan kurva kecerahan perseptual Vulkan yang sinkron dengan `F5`/`F6`/`light`.\n\
- **Warna malam (`malam auto` / `Copilot + M`):** hangat otomatis `19.00–05.00` (4500 K) via `gammastep`.\n\n\
### Lampu Keyboard (`F4`)\n\
- **`F4`** mensiklus 5 tahap: **`× → 1 → 2 → 3 → auto → ×`**. Mode **`auto`** membaca sensor cahaya ALS (gelap level 3, terang mati) dan otomatis mati setelah 30 detik tidak mengetik, lalu menyala lagi saat mulai mengetik.\n\n\
### Jaringan, Clipboard & Sinkronisasi\n\
- **Wi-Fi Smart & Captive Portal:** deteksi portal login Wi-Fi publik otomatis; `wifi pass` menampilkan sandi Wi-Fi aktif atau profil tertentu.\n\
- **Clipboard (`Super + V`):** `wl-paste` + `cliphist` terisolasi per `WAYLAND_DISPLAY` (0 MiB idle RAM).\n\
- **Drive Sync (`ds` / `Copilot + G`):** sinkronisasi terarah untuk direktori kerja/dokumen sesuai mode PC (`ai` / `default`).\n\n\
## 3. Fitur Utama & Ekosistem AI\n\n\
- **Launcher AI (`Copilot`) & Profil (`sai`):** akses cepat aplikasi AI termasuk **AI Local** (`llama-server` lokal yang otomatis berhenti saat jendela ditutup) dengan isolasi profil.\n\
- **Kamera AI (`Copilot + C` / `Copilot + Ctrl + C`):** kamera virtual `Camera AI` (`v4l2loopback`) dengan siklus blur `RAW → 1 (Halus) → 2 (Brutal)` serta mode bagi layar Wayland 16:9 tanpa memutus panggilan video.\n\
- **Dikte Suara AI (`Copilot + D`):** transkripsi lokal `whisper-large-v3-turbo` berakselerasi Vulkan Radeon 840M langsung ke form aktif.\n\
- **Audio & Mic AI (`F9`, `F10`, `Copilot + A`):** mute/unmute deterministik (`F9`), Mic AI ANC (`F10`), serta spatial & AI audio tuning (`Copilot + A`).\n\
- **Desktop Wayland (Labwc) & Sesi Tamu:** 4 workspace, tiling dinamis `Super + Panah`, mode baca grayscale (`Copilot + R`), fokus (`Copilot + F`), integrasi HP (`Copilot + H`), GTA V (`Super + G`, tutup paksa `Super + Shift + G`), serta sesi tamu terisolasi (`guest`) tanpa akses fitur/data pribadi pemilik.\n\n\
## 4. Keamanan & Privasi\n\n\
- **Enkripsi & Boot:** partisi root terenkripsi **LUKS2** dengan **Secure Boot** (UKI ditandatangani `sbctl`).\n\
- **Kunci Layar & Biometrik:** pengunci layar level compositor (`zenbook-lock` via `ext-session-lock-v1`) dan **Howdy (IR Face)** dengan fallback password PAM.\n\
- **Proteksi Aplikasi (`secure-launch`):** browser & aplikasi komunikasi pribadi dilindungi autentikasi PAM/IR dan dompet KWallet milik operator.\n\
- **Jaringan & Isolasi:** firewall **`nftables`** aktif, isolasi firewall/layanan untuk akun tamu, kontrol **`vpn`** (`Copilot + V`), dan pembatasan SSH.\n\
- **Privasi Data:** rahasia, token, kunci pribadi, dan backup Vaultwarden tidak pernah dipublikasikan ke Git (dijaga `detect_secret` di `update pc`).\n\n\
## 5. Perawatan, Shortcut & Diagnostik\n\n\
- **`info pc`**: tampilkan ringkasan PC yang ringkas di terminal sekaligus menyinkronkan `{tech_md_tilde}` (teknis mesin mentah) dan `~/documents/infopc-sistem.md` (panduan ini). Gunakan `cat {tech_md_tilde}` untuk detail teknis atau `info pc --full` untuk mencetak seluruh rincian + daftar paket.\n\
- **`update pc`**: tangkap perubahan konfigurasi yang disetujui ke Blueprint dan perbarui paket sistem.\n\
- **`clean pc`**: bersihkan cache aman & log lama tanpa menghapus cookie/login browser, model AI, atau arsip pemulihan.\n\
- **`blueprint logs` / `{os_logs_tilde}`**: log error harian terpadu dari mesin Rust dan kernel/systemd.\n\
- **`helpme`**: daftar shortcut aktif (`helpme shortcuts`) dan panduan perintah (`helpme commands`).\n"
    )
}
