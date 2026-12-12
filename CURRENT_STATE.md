# CURRENT_STATE — Personal Arch v2

## Current checkpoint — 12 December 2026 · Codex maintenance

- Rust `update pc` now runs package upgrades before inventory and publication.
  npm/NVM owns the CLI. A managed package or running server mismatch selects
  the CLI package via `daemon update --from-cli --yes`. A missing/refused
  control socket triggers native start and a new probe. No scheduled updater
  or unconditional stop/start was added. The user Bash updater was removed.
- Native proof used a separate prefix and CODEX_HOME for 0.172.0 → 0.177.3,
  a deliberately mismatched managed daemon, and a stopped daemon. Repeated
  live checks left PID 91299 unchanged. A real remote Unix socket turn and
  resume of its UUID returned the requested context-dependent responses.
  Doctor reported historical rollout index discrepancies and optional MCP
  configuration warnings. No history rewrite or authentication reset was done.
- Workspace tests, Clippy with warnings denied and release build passed.
  Both installed binaries match the release. All 66 cutover links and shell
  dry-run passed. The full yay transaction was exercised through the Rust
  test runner only. The next genuine upgrade can restart an active daemon.

## Current checkpoint — 12 December 2026 · Guest Wayland and native media delivery

- **Guest login deployed.** On the provisioned guest account, PAM `login` authenticated the operator-selected password and accepted the account. The root-owned seed in `/usr/local/share/arch-blueprint/guest-home` starts labwc directly from the login profile. Guest uses its own keybindings, XKB files and mountain wallpaper. Its ephemeral `~/bin/wp` points to the system Rust CLI. Three/four-finger gestures are handled by the installed `labwc-blueprint 0.20.3-10`.
- **Guest proof.** The installed PAM helper initially refused login because package tmpfiles created MariaDB and PHP-FPM socket directories before their services applied the guest ACL. A native tmpfiles ACL now covers both directories at boot. The existing service hooks still cover startup. On unused TTY8, PAM opened the real guest HOME and the login profile launched headless labwc. A 1280×720 capture differed from the fitted canonical wallpaper by 0.19 intensity levels per channel on average. A second session discarded a marker from the first. After the final smoke test the guest runtime verifier passed and the disk HOME was empty, root-owned, mode 000. The operator remained on VT1.
- **Session lifecycle.** `tailscaled.service` was enabled at discovery. Boot enablement was removed on the host and in the captured manifest. The existing operator `start` launcher starts/stops it with the graphical session. The current service remained active. Guest starts its own compositor directly. `Super + E/F/P` select Thunar, Firefox and rotation. `Super + U` and vertical `Ctrl + Alt` bindings are absent. The shortcut regression runs in a separate process so its dummy runner cannot toggle the operator's compositor.
- **Repository ownership.** Twelve removed domain files were compared byte for byte to the retained `desired/host/zenbook/etc/` sources. Guest feature policy now has one source at `etc/arch-blueprint/guest-features.json`. The shortcut adapter is named labwc, the obsolete Openbox session command is retired, and the session CLI reports the actual Wayland launcher. Docs 29, 40 and 41 have lettered suffixes. Retired touchpad/Touchegg and guest startup files were removed live only where their bytes matched the recorded source. Installed packages and the XWayland application path were preserved.
- **Native media deployed.** Rust validates the OCR alphabet and decodes Unicode before inference. Overflow returns an empty output and its required capacity. Against the shipped detector/recognizer, a one-byte buffer returned `-2` and a 19-byte retry returned the complete result. Cutover from a copied executable installed its bundled library, verified ABI 2 and all 66 links. An old unstamped library failed verification. The user and system CLI match the release binary. Seven standalone filter graphs, including both noise-reduction backends, registered their input/output nodes against an isolated PipeWire server. The installed `media test-dsp` passed and the user media service is active.
- **Automated proof.** Workspace tests, Clippy with warnings denied and the release build passed on Arch. Publication is tracked in [issue #470](https://github.com/Asyraf2003/arch-blueprint/issues/470).
- **Physical acceptance open.** The guest wallpaper was verified on a headless output. Viewing the physical panel and trying the three/four-finger gestures in the guest session remain hands-on checks. The Tailscale boot change was checked through systemd enablement without rebooting the workstation.
- **Alt+Tab diagnostic open.** The active Zenbook `~/.config/labwc/rc.xml` matched the repository. In an isolated session using installed `labwc-blueprint 0.20.3-10` and two Alacritty windows, Alt+Tab moved focus with either release order, and Alt+Shift+Tab also moved focus. Holding Ctrl on a separate virtual keyboard kept the selection uncommitted until Ctrl was released. Labwc 0.20.3 checks the combined modifier state across physical and virtual keyboards before it closes the switcher. A 50-second physical-input sample contained a Ctrl+Tab sequence and no Alt event, so the trigger of the reported incident remains open. The desktop session was left running with its existing configuration.
- **Super+R launcher restored.** Desktop Trash records show that `~/bin/zenbook-shortcut` and 16 other `~/bin` entries were moved to Trash together at 12:24:59 WIB on 12 December. The records identify the original paths and time. The triggering app or command is unknown. The live Labwc binding matched canonical `~/bin/zenbook-shortcut _exec systemctl reboot`. `blueprint cutover verify` unexpectedly invoked installation because `cutover` is an alias for `install`. It reapplied the 66 managed links and bundled user camera library using the installed Blueprint binary. The read-only `blueprint verify-cutover` passed (66/66), the launcher dispatched a temporary marker command, and logind `CanReboot` returned `yes`. A physical reboot remains unverified.
- **Bash startup restored.** Restored `~/bin/bash-init.bash`, the final one of 17 trashed links, to the original canonical `desired/host/zenbook/bin/bash-init.bash` target recorded in Trash. `bash -n` passed, and a fresh interactive Bash loaded `update` and `nvim` as functions via `~/.bashrc`. The Bash link is outside the Rust cutover manifest.

## Live evidence — 11 December 2026 (Wayland Floating PiP & Video-Call Omnipresent + Selective 60 Hz Parent Frame Pacing)

- **Protocol-Level Floating PiP / Document PiP DNA Detection (`labwc-blueprint 0.20.3-9`, `desired/host/zenbook/wayland/labwc-package/{0001-blueprint-zenbook-ctl-and-gestures.patch,PKGBUILD}`, `crates/cli/tests/wayland_migration.rs`)**:
  - Live post-reboot diagnosis exposed why real Brave TikTok Document PiP (`id:9`, `app_id="brave-browser"`, `title="TikTok - Make Your Day"`) did not match title-only PiP rules: Document PiP copies the page `<title>` without `"Picture in picture"`, and our prior mock test had hardcoded `"Picture in picture"`.
  - Replaced title-only promotion with fundamental Wayland/X11 protocol-level floating DNA (`view_has_floating_pip_dna`, `struct view_size_hints.{max_width,max_height}`): promotes any non-modal, non-maximized, non-tiled, non-regular-tab auxiliary toplevel that has a mapped same-PID sibling and declares bounded resizable size hints (`max_width > min_width && max_height > min_height`, `has_parent == false`) — matching Chromium/Brave Document PiP & Video PiP for *any* site/PWA (TikTok, WhatsApp Web VC, Meet, YouTube) without site hardcoding — plus parent-tab prefix fallback & explicit PiP/call titles for Firefox/Telegram, and commit-time promotion in `src/xdg.c` when `max_size` arrives after map. Also exposed geometry/hints (`width`, `height`, `min_w`, `min_h`, `max_w`, `max_h`, `has_parent`, `modal`) in `labwc-ctl list-windows`.
  - **Verified against REAL `/usr/bin/brave` (no mocks!)**: regular Brave (`Any Random Site - Brave` → Document PiP `min 240×86`, `max 992×534`) AND `--app=` PWA Brave (WhatsApp-style `brave-127.0.0.1__-Default`, `App Call Room` main `max 0×0` stays `omnipresent=false` on WS4 while Document PiP `max 992×534` auto-promotes `omnipresent=true, always_on_top=true` and moves WS4 → WS3); real Blink `requestAnimationFrame` measured **`parent: 31, pip: 31`** over 500 ms (locked 60 Hz!) on WS3 with PiP open and **`parent: 0, pip: 0`** after PiP closed (`REAL_BRAVE_PWA_DOC_PIP_AND_60HZ_RAF_PROOF=PASS`); `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **10/10 PASS**, `labwc-blueprint 0.20.3-9` installed live (`cap_sys_nice=ep`; active after next Wayland session restart/reboot).

- **Alt+Tab Live Preview, `#ffffff,#000000` Window Outline, & Cleaned Compact Title (`desired/host/zenbook/wayland/labwc/{rc.xml,themerc-override}`, `labwc-package/{0001-blueprint-zenbook-ctl-and-gestures.patch,PKGBUILD}`, `crates/cli/tests/wayland_migration.rs`)**:
  - Enabled native `preview="yes"` (temporary Z-order raise while cycling, restoring original stack until `Alt` release) and `outlines="yes"` (`2px` `#ffffff,#000000` border) with a `380px` 3-column classic OSD (`icon 10%` + `desktop_entry_name 32%` + `title 58%`) so identical windows (multiple Alacritty CLIs / browsers) are immediately distinguishable by both position and content.
  - Upgraded `labwc-blueprint` to **`0.20.3-8`** (`cap_sys_nice=ep`) with `add_clean_short_title()` in `src/cycle/osd-field.c` (strips terminal `user@host:` prefixes, compacts deep paths to the last two segments, removes redundant browser/app suffixes like `- Brave`/`— Mozilla Firefox`, suppresses exact duplicate titles, and normalizes `Mozilla Firefox` → `Firefox`).
  - **Verified**: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **10/10 PASS**, `labwc-blueprint 0.20.3-8` installed live (`cap_sys_nice=ep`), `blueprint session apply-configs` + `labwc --reconfigure` OK, and operator confirmed live (`"pas"`).

- **Firefox (`Super + F`) & Thunar (`Super + E`) Shortcuts + `secure-launch` / `helpme` Integration (`desired/host/zenbook/wayland/labwc/rc.xml`, `crates/domain/src/{security,ai,helpme}.rs`, `crates/cli/tests/wayland_migration.rs`)**:
  - Added `ProtectedApp::Firefox` (`secure-launch firefox`, `/usr/bin/firefox`, scope `firefox`) alongside `brave`/`chromium`, mapped `W-e` → Thunar (`Super + E → File manager`) and `W-f` → `secure-launch firefox` (`Super + F → Firefox`) in `labwc/rc.xml`, and updated `helpme` labels (`exact_command_label` + `app_label`) and `known_gui_scope`.
  - **Verified**: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **10/10 PASS**, `cargo build --release`, `CUTOVER_INSTALL=PASS (66/66)`, `/usr/local/bin/blueprint` updated, `WAYLAND_CONFIGS=APPLIED`, `labwc --reconfigure` OK, live `helpme shortcuts` shows `Super + E → File manager` and `Super + F → Firefox`, and `secure-launch --help` lists `firefox`.

- **Floating PiP / VC Omnipresent & Always-on-Top (`desired/host/zenbook/wayland/labwc/rc.xml`, `labwc-package/{0001-blueprint-zenbook-ctl-and-gestures.patch,PKGBUILD}`, `crates/cli/tests/wayland_migration.rs`)**:
  - Added exact case-insensitive `<windowRule>` entries in `labwc/rc.xml` (`Picture in picture`, `Picture-in-Picture`, `Gambar dalam gambar`) with `ToggleOmnipresent` + `ToggleAlwaysOnTop` so floating PiP windows (TikTok, YouTube, WhatsApp Web VC, Telegram) follow across all workspaces (1–4) and stay on top without matching normal browser tabs (`* - Brave`/`* - Chromium`).
  - Upgraded `labwc-blueprint` to **`0.20.3-7`** (`cap_sys_nice=ep`):
    - Added idempotent late-title floating PiP/VC promotion (`blueprint_ctl_maybe_promote_pip` in `view_impl_map` + `view_set_title`, guarded by `view->pip_promoted` so manual unpins are respected and regular browser tabs are excluded).
    - Added strictly scoped **60 Hz VSync-locked `wl_surface.frame` pacing** (`blueprint_ctl_after_frame_done`, `blueprint_ctl_on_hidden_view_commit`, `blueprint_ctl_kick_pip_parents`) ONLY for hidden same-PID/parent surfaces of currently active floating omnipresent+always-on-top views (`view_is_active_floating_pip` / `view_is_hidden_pip_parent`), preventing Chromium/Brave Ozone Wayland `BeginFrame`/video/WebRTC stuttering when switching from Workspace 3 to Workspace 1 while keeping unrelated hidden windows and closed-PiP states at `0` frames/wakeups (no global browser flag generalization in `brave-flags.conf` / `chromium-flags.conf`).
    - Extended `blueprint-ctl` IPC (`list-windows` adds `omnipresent`/`always_on_top`, plus `workspace <name>` switch command).
  - **Verified**: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **10/10 PASS**, headless Wayland E2E proof **`FLOATING_PIP_E2E_PROOF=PASS`** (exact `28:28` 60 Hz frame lock over 450 ms for both Brave TikTok PiP and late-titled `WhatsApp - Video call` parents on Workspace 3 while active on static Workspace 1; `0` frames to unrelated Workspace 3 window; `0` frames to both parents after PiP closed), live `labwc-blueprint 0.20.3-7` installed (`cap_sys_nice=ep`), `blueprint session apply-configs` (`WAYLAND_CONFIGS=APPLIED`, 11 files), and live `labwc --reconfigure` OK (new compositor binary active after next session restart/reboot).

## Live evidence — 10 December 2026 (Security Hardening: Rust `howdy on|off`, `helpme` KEAMANAN, `sysctl`, `sshd`/`touchegg` cleanup, and Secure Boot/TPM2+PIN readiness)

- **Rust `howdy [status|on|off|help]` & `helpme` / `info pc` Integration (`crates/domain/src/{security,machine,helpme}.rs`, `crates/ports/src/security.rs`, `crates/app/src/security_service.rs`, `crates/adapters/src/native/{security,maintenance}.rs`, `crates/cli/src/cutover.rs`, `crates/cli/tests/hexagonal_engine.rs`)**:
  - Added pure-Rust `howdy` CLI in `DomainId::Security` (`~/bin/howdy -> ~/.local/bin/blueprint`, 66/66 cutover links verified, `/usr/local/bin/blueprint` updated): `howdy off` immediately sets `disabled = true` in `/etc/howdy/config.ini` (instant password-only fallback), `howdy on` strictly verifies the `root` password via PAM `system-auth` (`pamtester system-auth root authenticate`, bypassing `pam_howdy.so` and `10-asyraf-nopasswd`; fail-closed for non-TTY/guest), `howdy status` reports `HOWDY=ON|OFF`, and all other args pass through cleanly to `/usr/bin/howdy`.
  - Updated `helpme` (`GUIDES`) with dedicated `KEAMANAN` section (`howdy [on|off|status] · howdy help · zenbook-lock help · secure-launch help`) and added `Howdy (Face)` to `info pc`, `~/documents/infopc.md`, and `--json` (`security_howdy`).
- **Lightweight Host Hygiene (`desired/host/zenbook/etc/sysctl.d/99-blueprint-hardening.conf`, `capture-map.json`, `system-enabled-units.json`)**:
  - Installed and applied `/etc/sysctl.d/99-blueprint-hardening.conf` (`kernel.kptr_restrict = 1`, `net.ipv4.conf.all.rp_filter = 1`, `net.ipv4.conf.default.rp_filter = 1`), registered in `capture-map.json`.
  - Disabled and stopped `sshd.service` (on-demand only) and obsolete Wayland-replaced `touchegg.service` live and removed both from `system-enabled-units.json`.
- **Secure Boot & TPM2+PIN Verified GREEN on Cold Reboot**:
  - Enrolled custom `sbctl` keys + Microsoft vendor keys (`sbctl enroll-keys --microsoft`), rebooted cleanly with UEFI **`Secure Boot: ✓ Enabled`**, **`Setup Mode: ✓ Disabled`**, and `info pc` reporting `Secure Boot → ON` (PCR7 `22D7AB926801D4EC912B2F0857877AD98DC4E587BFC10D94F6CECD8E741050FB`).
  - Enrolled LUKS2 `/dev/nvme0n1p2` Slot 3 (`tpm2`, `PCR 7+12 + signed PCR 11`, **`tpm2-pin: true`**, **`tpm2-argon2id: true`**, **`tpm2-salt: true`**) while wiping legacy PIN-less TPM2 slots 1 & 2 and preserving Slot 0 (`password` recovery). Verified live reboot unlock via TPM2+PIN and removed temporary pre-enroll header backup.
  - Optional operator step remaining if desired: set a UEFI Administrator Password in ASUS BIOS.
- **Verified**: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **9/9 PASS**, `howdy_toggle_policy_helpme_guides_and_security_hygiene_work` PASS, `CUTOVER_INSTALL=PASS`, `CUTOVER_VERIFY=PASS (66/66)`, live `sysctl` active, `sshd`/`touchegg` disabled & inactive (`systemctl --failed` = 0), live `howdy off` → fail-closed `howdy on </dev/null` (`HOWDY_NONINTERACTIVE_ON_FAIL_CLOSED=PASS`) → restored `HOWDY=ON`, live `helpme commands` & `info pc` verified.

## Live evidence — 10 December 2026 (home/storage audit, shortcuts, notifications, pure-black UI, and 21 GiB cleanup)

- **Shortcuts, Sleep, Notifications & Pure-OLED Alacritty UI (`labwc/rc.xml`, `ai.rs`, `daemons.rs`, `helpme.rs`, `maintenance.rs`, `desktop/{rofi,gtk-4.0}/`, `system-enabled-units.json`)**:
  - Disabled and stopped `remote-awake-persistent.service` (and removed it from `desired/host/zenbook/maintenance/system-enabled-units.json`), clearing the root `sleep:handle-lid-switch` `block` inhibitor so `Super + Shift + Q` (`zenbook-shortcut sleep`) suspends cleanly and notifies with the exact reason + `~/.os-logs/today.log` on failure.
  - Unpaused live Dunst (`dunstctl is-paused = false`), wrapped `Super + Shift + N` in `zenbook-shortcut notif-toggle` (notifies before pausing and immediately on resume), added instant `"Mengganti mode..."` + result/error feedback to `Super + Copilot` (`daemons.rs`), and added error notifications pointing to `~/.os-logs/today.log` across `zenbook-shortcut` handlers.
  - Cleaned magnifier bindings in `labwc/rc.xml` to physical level-0 keycodes (`W-equal` `ToggleMagnify`, `W-S-equal` `ZoomIn`, `W-S-minus` `ZoomOut`), removed obsolete `W-u` (`xfce4-accessibility-settings`), and verified live `helpme shortcuts` + `labwc --reconfigure`.
  - Applied pure-OLED `#000000` Alacritty-style themes to `Super + V` (`desired/host/zenbook/desktop/rofi/clipboard.rasi`, `-display-columns 2`), `Super + Space` (`rofi/{config,launcher}.rasi`), and `Super + K` (`gtk-4.0/{settings.ini,gtk.css}` + `gsettings org.gnome.desktop.interface color-scheme 'prefer-dark'`).
  - Capped Spotify cache at 2 GiB (`storage.size=2048` in `~/.config/spotify/prefs`), expanded `clean pc` allowlist (`maintenance.rs`) to include Trash, Spotify cache, yay build cache, and Puppeteer cache while preserving browser logins/storage, freed ~21 GiB live (`87 GiB → 66 GiB`, `823 GiB` free), removed 5 nested skill leftovers + `.bak`/old backup snapshots, and relocated 7 CLI/app data dirs (`.codegraph`, `.grok`, `.qwen`, `.wrangler`, `.traycer`, `.traycer-bootstrap`, `.history`) to `~/projects/.tools/` with symlinks.
  - Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **8/8 PASS**, `cargo build --release`, `CUTOVER_INSTALL=PASS (65 links)`, `WAYLAND_CONFIGS=APPLIED`, `ROFI_CONFIG=OK`, `labwc --reconfigure` OK, and live operator confirmation.
- **Unified Compact Centered Pure-OLED UI (Alt+Tab language across all pickers/prompts)**:
  - Standardized all interactive popups/prompts to centered, ultra-compact `#000000` OLED boxes (`1px #262626` border, `0px` corners, `#1f1f1f` + `1px #ffffff` active highlight, `JetBrainsMonoNL Nerd Font Mono 10`): `Copilot` (`blueprint-ai-launcher` `34×6` floating centered in `daemons.rs`/`ai.rs`/`rc.xml`), `blueprint-auth` (`42×4` floating centered in `security.rs`/`rc.xml`), `Super + Space` (`rofi/launcher.rasi` `340px × 7`), `Super + V` (`rofi/clipboard.rasi` `380px × 7`), `F8` (`rofi/emoji-{grid,named}.rasi` `394px` 8×6), `Super + K` (`org.gnome.NetworkDisplays` `360×300` centered + `gtk-4.0/gtk.css`), and `Super + H` (`captions.rs` unanchored centered `layer-shell` pill + canonical `gtk-3.0/{settings.ini,gtk.css}`).
  - Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **8/8 PASS**, `CUTOVER_INSTALL=PASS (65 links)`, `WAYLAND_CONFIGS=APPLIED`, `ALL_ROFI_THEMES=OK`, `labwc --reconfigure` OK, `copilot-mode-watch` restarted (`pid 233080`), and operator confirmed live.
- **GTK Font Isolation, ZRAM (`7.4 GiB zstd`), Concise `vram`, `info pc` Security/VRAM/ZRAM, Host `nftables` Firewall (`inet arch_host`), and `labwc-blueprint 0.20.3-6` 1px OLED Edge Mask**:
  - Restored global `~/.config/gtk-{3.0,4.0}/settings.ini` to dark-mode-only (removed `gtk-font-name` and global `gtk.css` overrides so normal PC GTK apps keep system `Adwaita Sans`), isolating compact OLED monospace styling strictly to `Super + H` Dikte (`GtkCssProvider` in `captions.rs`) and `Super + K` Cast (`XDG_CONFIG_HOME` wrapper in `ops.rs` + `desired/host/zenbook/desktop/cast/gtk-4.0/`).
  - Installed & activated `zram-generator` (`desired/host/zenbook/etc/systemd/zram-generator.conf` → `/etc/systemd/zram-generator.conf`, `/dev/zram0` `7.4 GiB` `zstd` prio 100, added to `pacman.explicit.txt` and `capture-map.json`).
  - Upgraded `vram` (`power.rs`, `power_service.rs`, `native/power.rs`) with `vram [status]`, `vram <1..5>` / `vram ubah <1..5>` / `vram set <1..5>`, `VRAM_USED`/`GPU_GTT`, and concise to-the-point output; live firmware UMA set by operator to preset `3 (2048 MiB)` (`PENDING_REBOOT`).
  - Added `VRAM GPU`, `Swap (zram0 zstd)`, and dedicated `KEAMANAN` section (LUKS, Secure Boot efivar, host/guest firewall, SSH) to `info pc`, `~/documents/infopc.md`, and `--json`.
  - Installed & enabled non-destructive host inbound firewall `arch-host-firewall.service` (`desired/host/zenbook/security/{host.nft,arch-host-firewall.service}`, `table inet arch_host`, `input policy drop`, preserving `inet arch_guest`, Docker, Tailscale, Hotspot `ap0`, KDE Connect, mDNS, and Miracast/Cast).
  - Patched & installed `labwc-blueprint 0.20.3-6` (`cap_sys_nice=ep`) with 1px opaque `#000000` `oled_mask_x`/`oled_mask_y` scene rects + `direct_scanout` suppression & whole-output damage while shifted (eliminates 1px wallpaper bleed on live `eDP-1` OLED shift; takes effect after next session restart/reboot).
  - Hardened `Alt Gr + 8/9/0` media shortcuts (`crates/domain/src/ai.rs`, `crates/adapters/src/native/ai.rs`): ranked MPRIS fallback (`rank_media_players`, prioritizing dedicated music players over browser MPRIS stubs when idle, skipping broken/non-controllable `brave.instance*` stubs that fail with `No player could handle this command`, and persisting `last-media-player` only after success), plus smooth MPRIS volume fade (`100→90→…→0` on Pause with original-volume restore, faster `50→60→…→100` on Play/Resume, double-tap cancellation token, and direct `play-pause` fallback if volume is unsupported).
  - Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **9/9 PASS**, `power_domain_parses_bat_epp_vram_and_validates_um3406_uma` PASS, `altgr_media_shortcuts_helpme_selection_and_smart_prev_work` PASS, `CUTOVER_INSTALL=PASS`, `CUTOVER_VERIFY=PASS (65/65)`, live `arch-host-firewall.service` active + `inet arch_host`/`arch_guest`/`ip filter` coexisting, live `zram0 7.4G [SWAP]`, live `vram` & `info pc`, and headless Vulkan `OLED_EDGE_MASK_PROOF=PASS`.


- Operator directed relocation of vendor directories containing only global skill symlinks. Moved 47, including `.hermes`, to `~/projects/ai/skill-aliases/` and verified each rebased symlink resolves to the canonical store through `~/.agents/skills`. No HOME aliases were recreated. Vendor directories holding other application data stayed in place.

- Root is one ext4 filesystem on the LUKS mapper `frankenstein-root`; `df` showed 91 GiB used and 798 GiB available. The roughly 48 GiB gap between free and user-available ext4 blocks is reserved space. Unprivileged `du` accounted for about 83 GiB; protected directories were inaccessible.
- Operator home measured 60 GiB. Largest paths were `.cache` (18 GiB), `projects` (17 GiB), `.local` (9.5 GiB), `.traycer` (6.5 GiB), `downloads` (4.5 GiB), and `.config` (4.1 GiB). `clean pc --preview` listed 190.79 MiB of user cache, while `yay`, Spotify and Puppeteer were the largest measured cache trees. Trash held 1.8 GiB. No cleanup was applied.
- Operator approved removing `~/skills` and `~/data/skills`. All ten symlinks were verified against `~/.agents/skills` before removal. The empty directories, including `~/data`, and the stray `o journalctl ...` text file were removed. All five canonical `SKILL.md` targets still exist. The operator also approved removing `~/skills-lock.json`, and `~/text.md` is explicitly retained.
- Operator authorized renaming the LUKS mapper to `zenbook-root`. Live and canonical `/etc/kernel/cmdline` match; both Arch UKIs were rebuilt, checked for the expected command line and signed PCR 11 policy with the existing public key, installed and verified signed by `sbctl`. Compatibility loader entries were updated and `/etc/fstab` still mounts root by filesystem UUID. Secure Boot reported disabled before the change. The running mapper still shows the old name until reboot; verify `findmnt -no SOURCE /` and actual TPM unlock on the next boot.
- Operator authorized removal of superseded package archives. Removed 58 from pacman and 11 from yay after comparing package metadata against the installed versions, totaling 3,792,846,686 archive bytes. Kept the only locally cached archives for `dbus` and `tailscale`, which were older than the installed versions. Removed five zero-byte `.bash_history-*.tmp` files and retained `.bash_history`. Sampled vendor skill directories were created together on 3 December and link to `.agents/skills`; their names match the locally cached `skills` CLI agent registry.
- Operator confirmed live maintenance fixes (1A/2A/3A): restored `~/.history` (`280 MiB`) and `~/.traycer-bootstrap` (`16 KiB`) from `~/projects/.tools/` symlinks back to real `0700` directories (keeping `6.5 GiB` `~/.traycer` symlink intact; `traycer data status` → `Traycer can start: yes`), recreated missing `~/documents/templates/.mypc-access` (`0600`) for empty `MYPC:templates`, and removed all 13 top-level pacman orphans plus transitive deps + newly exposed `python-keyring` chain (61 packages total, `519.08 MiB`). Verified: `drive-sync.service` **7/7 PASS** (`media`, `music`, `pictures`, `documents`, `videos`, `downloads`, `templates`), `ai.traycer.host.service` clean `0/SUCCESS`, `systemctl --user --failed` = `0`, `systemctl --failed` = `0`, `pacman -Qdt` = `0`. Audited `Vulnerability Tsa: Vulnerable: No microcode`: `amd-ucode 20261124-1` and `mkinitcpio` `microcode` hook are already active (`Updated early from: 0x0b608038`, `Current revision: 0x0b608038` matches latest upstream `microcode_amd_fam1ah.bin` for `Fam 1Ah Model 68h` Krackan2 on BIOS `UM3406GA.305`); no `/boot` defect.
- Fixed `Alt Gr + 9` (`media-play-pause`) Pause fade full-volume pop (`crates/domain/src/ai.rs`, `crates/adapters/src/native/ai.rs`, `crates/cli/tests/hexagonal_engine.rs`): after fading to `0.000` and sending `playerctl pause`, polls `playerctl -p <player> status` until the player leaves `Playing` (`25 ms` × up to 24 polls) and sleeps `220 ms` (`MEDIA_PAUSE_RESTORE_SETTLE_MS`, interruptible on rapid resume) to let the player/PipeWire audio buffer drain completely before restoring volume silently. Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `altgr_media_shortcuts_helpme_selection_and_smart_prev_work` PASS, release build installed live (`CUTOVER_INSTALL=PASS`, `CUTOVER_VERIFY=PASS`).

## Active checkpoint — 6 December 2026 (Interactive `clean pc`, Rich `helpme`-Style `info pc`, Pure-OLED F8 Emoji Picker, and Rollback/Two-Slot Recovery Retired — Remaining Media Acceptance OPEN)

DECISION (6 December 2026): operator directed four UX & simplification deliveries:
1. **Interactive `clean pc`** (`crates/domain/src/maintenance.rs`, `crates/adapters/src/native/{maintenance,posix}.rs`): bare `clean pc` previews disposable caches, old `~/.os-logs`, `paccache -dk2`, and `journalctl --disk-usage`, then renders an inline raw-terminal arrow-key menu (`OK, bersihkan sekarang` / `Cancel`) directly below without clearing scrollback (`--preview` & `--yes` non-interactive flags preserved; fixed `read_tui_key` to use unbuffered POSIX `read(0)` so `poll(0)` stays in sync with CSI/SS3 arrows).
2. **Rich `helpme`-style `info pc` with `~/` paths & no `INFO_FOLDER`** (`crates/domain/src/maintenance.rs`, `crates/adapters/src/native/maintenance.rs`, `crates/cli/src/main.rs`): restored complete raw hardware/system probes (`lscpu`, `free -h`, `lsblk`, `df -hT`, `lspci`, `lsusb`, `nmcli`/`ip`, `wpctl status`, `sensors`, battery sysfs Wh/design/health/duration, `pacman -Qu`, `systemctl --failed`, `--features`, `--full`, `--json`, `--open`), formatted in `helpme`'s aligned `Label → Value` layout; retains `~/documents/infopc.md` sync without `INFO_FOLDER`, and formats paths with `~/` (no `file:///home/...`) in terminal, `infopc.md`, and `blueprint logs`.
3. **Pure-OLED F8 Emoji Picker (`emoji-grid.rasi`)** (`desired/host/zenbook/desktop/rofi/emoji-grid.rasi`, symlinked at `~/.config/rofi/emoji-grid.rasi`): pure `#000000` background across window, search input, and all emoji tiles; hovered/selected tile keeps `#000000` background with a jitter-free `2px` `#ffffff` white border only.
4. **Rollback & two-slot generation recovery permanently removed**: operator confirmed never using rollback/two-slot generation features and directed full removal across code, docs, and live OS while preserving real backups (Vaultwarden/Domain 4, MYPC Drive sync, Secure Boot/LUKS, guest) and internal runtime error guards (CPU/Wi-Fi):
   - Removed `blueprint rollback`, `cutover-backup.tsv` generation, and `recovery` (`CURRENT`/`PREVIOUS-GREEN`) CLI/domain/port/adapter code (`crates/cli/src/{cutover,main}.rs`, `crates/domain/src/{machine,maintenance}.rs`, `crates/ports/src/ops.rs`, `crates/app/src/ops_services.rs`, `crates/adapters/src/native/{ops,system_ops,maintenance}.rs`).
   - Deleted `docs/74-ext4-recovery.md` and updated `README.md`, `AGENTS.md`, `PROJECT_DOCTRINE.md`, `docs/{21,29,60,75,76}-*.md`, and `desired/` READMEs.
   - Cleaned live rollback/pre-deploy artifacts in `~/.local/state/arch-blueprint/` (`cutover-backup.tsv`, `recovery*`, old Nov pre-deploy backup dirs) and `/var/lib/arch-blueprint/` (`hostname-before-*`, `recovery-20261108`, `vaultwarden-*-before*`), preserving Vaultwarden, Secure Boot/LUKS, guest, and active runtime state.
5. **Detached Copilot AI Picker, Rofi `_drun`, `zenbook-shortcut _exec`, and `secure-launch` fix** (`crates/domain/src/ai.rs`, `crates/adapters/src/native/{posix,ai,daemons,security}.rs`, `crates/cli/tests/hexagonal_engine.rs`):
   - Fixed PTY `SIGHUP` kill when launching Claude Desktop, Antigravity Desktop, ChatGPT (`secure-launch chatgpt`), or Traycer from Copilot's fullscreen Alacritty (`ai-launcher`) or an interactive Alacritty shell by detaching launches into a new POSIX session (`setsid()`) and isolated `systemd --user` per-app scopes (`--collect --slice=app-blueprint-<scope>.slice`, unique `<ts>-<pid>-<seq>` units).
   - Restored `app-lifecycle _drun` shell-word parsing, nested `app-lifecycle` unwrapping (for `com.anthropic.Claude.desktop` / `traycer.desktop`), and known GUI scope routing (`claude`, `chatgpt`, `antigravity`, `alacritty`, etc.) for Rofi (`Super+Space`).
   - Hardened `copilot-mode-watch` to resolve stable `~/.local/bin/blueprint` and reap Alacritty picker children (zero `<defunct>` zombies), and restored `--class Alacritty,blueprint-auth --title blueprint-auth` on `secure-launch` password prompts.
   - Verified `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `cargo test --workspace` (31/31 PASS), `CUTOVER_VERIFY=PASS (64/64)`, `COPILOT_KEYS=VERIFIED`, live PTY teardown survival into `app-blueprint-claude.slice`, and 0 failed app scopes.
6. **Vaultwarden Boot-Blocking Fix & `startx`-Only Sync/AI Lifecycle** (`desired/host/zenbook/vaultwarden/vaultwarden-backup.path`, `desired/host/zenbook/audio/blueprint-media.service`, `desired/host/zenbook/systemd/user/drive-sync.timer`, `desired/host/zenbook/maintenance/{system,user}-enabled-units.json`, `crates/adapters/src/native/{vaultwarden,daemons,ai,switch}.rs`, `crates/cli/tests/hexagonal_engine.rs`):
   - **Root cause of `2min 8.638s` userspace boot**: live `/etc/systemd/system/vaultwarden-backup.path` was enabled at `multi-user.target` with `Wants=vaultwarden-backup.service` and still invoked legacy Python `/usr/local/libexec/arch-blueprint-vaultwarden-backup` (`time.sleep(120)`), so Docker Vaultwarden startup at boot triggered a 120s blocking backup inside the boot transaction.
   - **Operator policy (6 December 2026)**: Vaultwarden (`vaultwarden-backup.path`, `docker.service`, `tailscaled.service`), GDrive sync (`drive-sync.timer`/`drive-sync-watch.service`), HP sync (`kdeconnectd`), and PC AI (`blueprint-media.service`, `zenbook-camera`) run strictly in the `startx` phase, not during boot/TTY.
   - Removed `Wants=vaultwarden-backup.service` and `[Install] WantedBy=multi-user.target` from `vaultwarden-backup.path` (preserving path watches + non-blocking 120s `vaultwarden-backup-check.timer`), removed boot/TTY enablement for `docker.service`, `tailscaled.service`, `blueprint-media.service`, and `drive-sync.timer`, wired non-blocking `startx` startup & full TTY-clean teardown in `openbox-session-start` (`daemons.rs`), and updated `pc vault on|off` to `start|stop`.
   - Hardened Rust `vaultwarden-backup run` (`vaultwarden.rs`) and installed root-owned `/usr/local/bin/blueprint`: `FileLockGuard` concurrency protection, SQLite WAL `NotFound` tolerance, non-blocking 120s batching (`BATCH_WAITING` in ~3 ms) preserving `first_seen` across coalesced edits, outage-retry ciphertext reuse (`archived: true` in `pending.json`, zero duplicate archives), follow-up edit queuing (`PUBLISHED_AND_QUEUED`), and unset-`HOME` fallback in `FileSwitchConfigAdapter::load_modes` (`switch.rs`) for root system units.
   - Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `cargo test --workspace` (33/33 PASS), `systemd-analyze verify` PASS (system + user), live `systemctl restart vaultwarden-backup.path` -> `NO_IMMEDIATE_BACKUP_ON_WATCHER_START=PASS`, isolated end-to-end proof with real `/usr/local/bin/blueprint` + `backup.sh` + `sqlite3` + `age` (unchanged, DB mod + decrypt integrity, nested attachment, outage retry ciphertext reuse), `CUTOVER_VERIFY=PASS (64/64)`. Cold-reboot `systemd-analyze` measurement awaits next reboot. Separately recovered `MYPC:documents` (`mypc-sync recover documents`, baseline `snapshot.json` restored after 2 Dec `rclone bisync` quota abort) and verified full `drive-sync.service` **7/7 PASS** (`Result=success`).
7. **Copilot Toggle Fixes, Rust `kbd` Auto-ALS Watcher, `Copilot+T` Removal & Shortcut Cleanup (7 December 2026)** (`crates/adapters/src/native/{ai,display,captions}.rs`, `crates/domain/src/{display,ai,helpme}.rs`, `crates/ports/src/display.rs`, `crates/app/src/display_service.rs`, `desired/host/zenbook/openbox/rc.xml`, `crates/cli/tests/hexagonal_engine.rs`):
   - Fixed `zenbook-shortcut` toggle bug across `Copilot+R` (`baca`), `Copilot+M` (`malam`), `Copilot+F` (`fokus`), `Copilot+K` (`kbd`), `Copilot+B` (`bluetooth`), `Copilot+G` (`sync`), `Copilot+J` (`hotspot`), and `Copilot+S` (`server`) which previously queried status without toggling ON/OFF.
   - Restored full pure-Rust background `kbd _watch` daemon (IIO ALS `<=10 lux -> 3 / >=30 lux -> 0`, `libXi.so.6` XI2 30s typing-idle timeout, `brightness_hw_changed` instant F4 manual override preserving user level; default Auto ON at `startx`, `Copilot+K` toggles Auto ON/OFF).
   - Removed `Copilot+T` (`teks` / live captions) feature & shortcut while preserving `ai dikte` (`Super+H`) pending operator decision.
   - Removed dead/duplicate shortcuts from `rc.xml` (`Super+A` AppFlowy, `Super+E` Thunar, `Super+P` layar, `Super+I` XFCE Settings, `Super+Ctrl+Enter` Orca, `Super+Ctrl+Q` Remmina) and hid firmware alias `W-period` (`Super+.`) from `helpme` while keeping `W-period` active in `rc.xml` for physical `F8`.
   - Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `cargo test --workspace` (34/34 PASS), `CUTOVER_INSTALL=PASS (64 links)`, `openbox --reconfigure`, and live round-trip toggles for `baca` (`OFF→ON→OFF`), `fokus` (`OFF→ON→OFF`), `malam` (`AUTO→OFF→ON→AUTO`), `kbd` (`AUTO ON 5.6 lux→AUTO OFF→AUTO ON`), `teks` rejected, and clean `helpme shortcuts`.
8. **`Copilot+H` / HP Face-Scan & PAM Password Auth Gate (8 December 2026)** (`crates/adapters/src/native/{security,hp,ai}.rs`, `crates/cli/tests/hexagonal_engine.rs`):
   - Exposed reusable pure-Rust `authenticate_operator()` in `security.rs` (silent Howdy IR face scan + fullscreen Alacritty `blueprint-auth` PAM password fallback under X11, or masked TTY prompt without `DISPLAY`; fail-closed for `guest` and non-interactive shells).
   - Gated `Copilot+H` (`zenbook-shortcut hp` / `hp_wireless_toggle` when `!scrcpy_running()`), `hp on`, `hp toggle`, `hp-wireless on|toggle`, and `hp-kde on` with `authenticate_operator()` plus a non-blocking `hp-auth.lock` `FileLockGuard` so double-pressing never stacks prompts; turning HP OFF (`scrcpy` active / `hp off`) stays instant without auth.
   - Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `cargo test --workspace` (35/35 PASS, including `hp_copilot_h_auth_gate_requires_face_or_password_on_enter_only`), `CUTOVER_INSTALL=PASS (64 links)`, and fail-closed live binary test (`env -u DISPLAY blueprint hp on </dev/null` -> `HP_AUTH=DENIED`, exit `1`). Operator manual live `Copilot+H` face-scan / password test pending.
9. **`Alt Gr + 8 / 9 / 0` Media Playback Shortcuts & `helpme` Integration (9 December 2026)** (`crates/domain/src/{ai,helpme}.rs`, `crates/adapters/src/native/{ai,daemons}.rs`, `desired/host/zenbook/openbox/{rc.xml,autostart-shared}`, `crates/cli/tests/hexagonal_engine.rs`):
   - Isolated physical right-hand `Alt Gr` (`keycode 108` / `Alt_R`) from `mod1` into dedicated `mod5` inside `copilot-mode-watch` (`--setup`, `--verify`, live XKB auto-repair) and `autostart-shared` fallback, preserving all Left `Alt` (`Alt_L` in `mod1`) shortcuts untouched.
   - Added Openbox bindings `Mod5-8` (`zenbook-shortcut media-prev`), `Mod5-9` (`zenbook-shortcut media-play-pause`), and `Mod5-0` (`zenbook-shortcut media-next`), and routed `XF86Audio*` through the same pure-Rust `playerctl` controller with active-`Playing` priority, pause→resume `last-media-player` memory, and smart restart-at-0:00 (`>3.0s`) vs previous-track (`<=3.0s` or double-tap within `3s` / non-seekable fallback).
   - Mapped `Mod5` to physical keyboard label `Alt Gr` in `helpme` (`Alt Gr + 8`, `Alt Gr + 9`, `Alt Gr + 0` under `APLIKASI DAN FITUR`), while continuing to omit absent `XF86Audio*` keys.
   - Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `altgr_media_shortcuts_helpme_selection_and_smart_prev_work` + 35/36 workspace tests PASS (1 pre-existing unrelated failure in `startx_lifecycle_unit_contracts_decouple_boot_and_tty` after operator commit `6c022c4` enabled `tailscaled.service`), `CUTOVER_VERIFY=PASS (64/64)`, `COPILOT_KEYS=VERIFIED`, live `xmodmap -pm` (`mod1` = `Alt_L` only, `mod5` = `ISO_Level3_Shift, Alt_R`), `blueprint-copilot.service` active, `openbox --reconfigure` OK, and live `helpme shortcuts` verified. Operator physical press check of `Alt Gr + 8/9/0` pending.
10. **Clean Modifier-Grouped `helpme` Layout (9 December 2026)** (`crates/domain/src/helpme.rs`, `crates/cli/tests/hexagonal_engine.rs`):
    - Regrouped `helpme` shortcuts dynamically by modifier family (`FUNCTION KEYS (F1–F12)`, `SUPER`, `SUPER + SHIFT`, `SUPER + CTRL`, `COPILOT`, `ALT GR`, `ALT`, `CTRL + ALT`, `SHIFT + ALT`, `LAINNYA`) with `Super + Copilot` under `SUPER` and standalone `Copilot` under `COPILOT`.
    - Added deterministic per-group sorting (numeric `F1–F10`, named/alpha/symbol/range/arrow ordering, `Alt Gr + 8/9/0` top-row order), dynamic consecutive desktop range collapsing (`Super + 1–4`, `Super + F1–F4`, `Super + Shift + 1–4`), tighter column alignment (`21`-char minimum key column), clean `F1–F10` labels, and concise descriptions (`Integrasi HP + layar Wi-Fi`, `Dev stack lokal`, `Jendela ke belakang / fokus`, `Pindah desktop ke <arah>`, `Kirim jendela ke desktop <arah>`) while preserving `BUKA PANDUAN` unchanged.
    - Verified: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `helpme_renders_grouped_sorted_layout_with_super_copilot_in_super` + 31/32 `hexagonal_engine` tests PASS (same pre-existing `tailscaled.service` failure), `cargo build --release`, `CUTOVER_INSTALL=PASS (64 links)`, and live `~/bin/helpme` output verified.
11. **Side-by-Side Wayland Backend (`labwc-blueprint 0.20.3-1` + Pure-Rust Adapters) — X11/Openbox Default Preserved Pending Physical Cutover (9 December 2026)** (`desired/host/zenbook/wayland/**`, `crates/adapters/src/native/{wayland,wayland_lock,display,oled_shift,power,daemons,lock,security,ai,captions,emoji,media,audio,wifi_smart,openbox,posix}.rs`, `crates/domain/src/{display,helpme,machine}.rs`, `crates/ports/src/display.rs`, `crates/app/src/{display_service,security_service}.rs`, `crates/cli/src/{main,cutover}.rs`, `crates/cli/tests/wayland_migration.rs`, `docs/80-wayland-labwc-migration-matrix.md`):
    - **Hardware capability baseline verified**: AMD Ryzen AI 7 445 / Radeon 840M (`Krackan2` `1002:1902`, RADV Vulkan `1.4.363`, VA-API `1.24` `radeonsi`), Samsung `ATNA40CT06-0` 14" 16:10 OLED (`1920x1200@60Hz`, 10-bit, BT.2020/DCI-P3, HDR10 ST2084 `616.88 cd/m²` peak / `0.0005 cd/m²` min).
    - **Compositor (`labwc-blueprint 0.20.3-1`, `cap_sys_nice=ep`, `provides=('labwc=0.20.3')`)**: packaged cleanly from upstream `labwc 0.20.3` + `wlroots 0.20.2` with owner-only (`0600` + `SO_PEERCRED`) `blueprint-ctl` UNIX IPC (Vulkan 3×3 CTM grayscale + HDR auto-pause/restore, `layar hdr`, integer `±1px` OLED pixel-shift with real frame-commit ACK, native scene-graph `fokus` dim layer, 1-based `active-window`/`list-windows`/`focus-view`, DPMS) and built-in 3/4-finger libinput swipe gestures (replacing Picom & Touchegg).
    - **Canonical Wayland & XKB configs**: materialized side-by-side into `~/.config/{labwc,xkb,xdg-desktop-portal/labwc-portals.conf,chromium-flags.conf,brave-flags.conf}` without altering `~/.config/openbox/` or `~/.xinitrc`. Native XKB (`zenbook:um3406`) verified via `xkbcli`: `Mod1={LALT}`, `Mod3={FK23}`, `Mod5={RALT}` (`ISO_Level3_Shift`). Installed `python-pywayland 0.4.19-1` for Wayland `asus-numberpad-driver` compatibility.
    - **Pure-Rust Wayland adapters & safe `startx` launcher**: zero external Cargo crates (`ldd blueprint` remains `libc`/`libm`/`libgcc_s` only; `0.75–0.81 ms` cold CLI). Implemented `wayland.rs` (`labwc-ctl`, `SO_PEERCRED`, `EvdevKeyboardWatcher` at `0` idle wakeups/sec), `wayland_lock.rs` (pure-Rust `ext-session-lock-v1` + `memfd_create` `#000000` OLED `wl_shm` + `libxkbcommon`), backend-aware `layar` (`wlr-randr --json` + `layar hdr`), `wp` (`swaybg`), `malam` (`gammastep`), `baca` (`ctm`), `fokus`, `oled-shift` (`LABWC_NATIVE`), `kbd` (evdev), `bat` (`swayidle`+`wlopm`), `ocr`/`screenshot` (`grim`/`slurp`/`satty`), `clipboard` (`cliphist`+`rofi`), `emoji-sticky` (`focus-view`+`wtype`), `ai dikte` (`gtk-layer-shell`+`wtype`+evdev `Esc`), `media` (`list-windows`), `helpme` auto-selection, `blueprint session [status|backend|apply-configs|doctor]`, and `~/bin/startx` compatibility launcher (**default `x11`**, `startx --wayland` / `startw` opt-in).
    - **Verified**: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **6/6 PASS** (including byte-for-byte Openbox↔Labwc `helpme` shortcut parity) + 31/32 `hexagonal_engine` PASS (same pre-existing `tailscaled.service` failure), `CUTOVER_VERIFY=PASS (67/67)`, `SESSION_DOCTOR=PASS`, `STARTX_BACKEND=x11`, and full 16-step live headless RADV Vulkan E2E (`158.1 ms` startup / `10.6 ms` shutdown, `61.96 MiB` core Wayland stack PSS vs `199.29 MiB` X11 replaced stack = **`-137.33 MiB` / -68.9%**, `baca`, `fokus`, `wp`, `malam`, `grim`, `cliphist`, `OLED_9POS_COMMIT_ACK=PASS (9/9)`, `DPMS_TOGGLE=PASS`, `WAYLAND_LOCK_SELF_TEST=PASS`, and 2-window native Alacritty `focus-view` hop `PASS`).
    - **Live Wayland UX Polish & Max-Efficiency Pass (`labwc-blueprint 0.20.3-2` → `0.20.3-4`, 9 December 2026)**:
      - **Alacritty pixel-identical font parity**: aligned `alacritty.toml` (`size = 10.0`) + `openbox/xinitrc` (`WINIT_X11_SCALE_FACTOR=1`) — verified exact `Cell size: 8 x 18` on both Wayland and X11.
      - **Pure Floating-Square Workspace OSD (`src/workspaces.c`)**: 100% transparent ARGB canvas (`CAIRO_OPERATOR_CLEAR`) drawing ONLY 4 floating squares (`■ □ □ □`, active solid `#ffffff` with subtle contrast halo, inactive crisp `#ffffff` outline) — zero outer box, zero border, zero numbers/text.
      - **Smart Placement & Windows 11-Style Dynamic `Super + Arrow` Tiling (`src/placement.c`, `src/view.c`, `labwc/rc.xml`, `openbox.rs`, `helpme.rs`)**:
        - New windows open centered in the opposite half when a single half-screen window is present; otherwise follow Center → Top-Right → Top-Left → Bottom-Right → Bottom-Left priority before falling back to overlap minimization.
        - Replaced static `Super + Arrow` + `Super + Shift + Arrow` with dynamic Windows 11-style `SnapToEdge` (`combine="yes"`) on `Super + ←/→/↑/↓` only (half, quarter, maximize, restore, minimize), saving 4 shortcuts.
      - **Alacritty-Matched Face-Check / Lock Screen Font (`crates/adapters/src/native/wayland_lock.rs`)**: renders `ext-session-lock-v1` text (`Verifying face...` / password prompt) via lazy `dlopen` PangoCairo using `JetBrainsMonoNL Nerd Font Mono 10` (Regular, same family/size/style as Alacritty, same centered position, with automatic 8×8 bitmap fallback).
      - **Headerless Tight `[Logo] AppName` Alt+Tab (`src/cycle/{osd-classic,osd-field}.c`, `src/desktop-entry.c`, `labwc/rc.xml`, `themerc-override`)**: removed top workspace header row (`show_workspace = false`), configured `<icon>breeze-dark</icon>` + `<fallbackAppIcon>application-x-executable</fallbackAppIcon>`, tightened icon column advance to exact `icon_size` (eliminating dead blank column), normalized Chromium/Brave PWA names & icons (e.g. `brave-web.whatsapp.com__-Default` → `WhatsApp`), and stripped verbose `.desktop` suffixes (`Spotify`, `Thunar`, `Brave`, `Telegram`, `Alacritty`).
      - **Instant, Flicker-Free `baca` & `fokus` (`src/{blueprint-ctl,desktop,magnifier}.c`, `src/common/scene-helpers.c`, `src/cycle/cycle.c`, `crates/adapters/src/native/ai.rs`)**: added `lab_wlr_scene_output_damage_whole()` updating both `damage_ring` and `pending_commit_damage`, disabled `direct_scanout` while `ctm_gray` is active (preventing maximized single-window apps from bypassing Vulkan CTM until window switch), hooked `fokus` updates into `desktop_focus_view_internal` + `cycle_finish` + workspace/minimize/fullscreen transitions, eliminated mouse-move scene-damage storms in `blueprint_ctl_fokus_set_hit_test()`, and kept direct in-process `zenbook-shortcut` IPC (`1.47 ms` `baca` / `2.30 ms` `fokus`).
      - **Live Wayland Service Fixes (`crates/adapters/src/native/{oled_shift,emoji}.rs`, `crates/cli/tests/wayland_migration.rs`)**:
        - Fixed Wayland `oled_shift` `snapshot()` (`filter: String::new()` instead of `"bilinear"`, which previously tripped `oled_is_neutral()`). Verified live on bare-metal `eDP-1`: `oled test` → `OLED_NATIVE_API=PASS`, `oled on` → `OLED_SHIFT=ACTIVE; BACKEND=LABWC_NATIVE`, `blueprint-oled-shift.service` `active`.
        - Fixed `emoji-sticky` (`F8` / `Super+.`) on Rofi 2.1.2 Wayland: runs sticky `-normal-window` popup via XWayland (`DISPLAY=:0`) while preserving `EMOJI_WAYLAND_DISPLAY` for `labwc-ctl` focus-hop + `wl-copy` + `wtype` pasting (avoiding Rofi 2.x exclusive layer-shell focus lock).
        - Verified live Wayland `kbd on` (`KBD=AUTO ON` via `EvdevKeyboardWatcher`), `asus-numberpad-driver` (`Wayland session detected and connected`), `dunst`, `gammastep`, `swaybg`, `swayidle`, `cliphist`, `blueprint-copilot.service`, `blueprint-lock.service`, `blueprint-media.service`, and `xdg-desktop-portal-wlr`.
      - **Zero-wakeup & media efficiency**: materialized `~/.config/mpv/mpv.conf` (`vo=gpu-next`, `gpu-api=vulkan`, `hwdec=vaapi`, `target-colorspace-hint=yes`), switched `zenbook-kbd-osd-watch` (`10 Hz → 0 Hz` via `POLLPRI` on `brightness_hw_changed`) and Wayland `bat idle-daemon` (`0.2 Hz → 0 Hz` via `inotify` on `power-idle.conf`). Live Wayland battery draw observed at `6.55 W` (vs `6.8–7.2 W` X11 baseline).
      - **Verified**: `cargo clippy --workspace --all-targets -- -D warnings` (0 warnings), `wayland_migration` **7/7 PASS**, `CUTOVER_VERIFY=PASS (65/65)`, live `labwc-blueprint 0.20.3-5` installed (`cap_sys_nice=ep`), live `helpme` verified.
    - **Wayland Cutover, Openbox Retirement, `start` Launcher & `Super + P` Screen Rotation (9 December 2026)**:
      - **Openbox retired & `start` launcher active**: uninstalled `openbox`, removed `desired/host/zenbook/openbox/`, `desired/portable/openbox/`, live `~/.config/openbox/`, `~/.xinitrc`, `~/bin/startx`, `~/bin/startw`, and `~/.local/bin/openbox-session-start`; replaced with single `~/bin/start` launcher directly starting Wayland (`labwc-blueprint`), `DEFAULT_BACKEND=wayland`, and `blueprint session doctor` updated for Wayland-only.
      - **90° Screen Rotation (`layar rotate` / `Super + P`)**: added `LayarAction::Rotate` + `next_rotation_transform()` (`normal → 90 → 180 → 270 → normal`) using `wlr-randr --json` & `--transform`, wired `zenbook-shortcut rotate` with dunst notification, bound to `Super + P` (`W-p`) in `labwc/rc.xml`, and exposed in `helpme` (`Super + P → Putar layar 90°`).
    - **NEXT STEP**: Wayland (`labwc-blueprint 0.20.3-5`) via `start` is now the sole graphical desktop. Optional cleanup of unused X11-only helper packages (`picom`, `touchegg`, `feh`, `redshift`, `copyq`, `flameshot`, `xorg-xinit`) awaits operator go-ahead. Full matrix in `docs/80-wayland-labwc-migration-matrix.md`.

---

## Previous checkpoint — 6 December 2026 (Camera AI Blur/Framing/Eye Contact & `helpme` ACCEPTED, DeepFilterNet3 ANC & Pure-Rust Desktop Tools deployed — Remaining Media Acceptance OPEN)

DECISION (5 December 2026): operator directed full pure-Rust management of
camera, microphone, and audio (`docs/79-rust-smart-media-architecture.md`),
followed by live-feedback upgrades to Camera AI (sharp hands/gestures + 6/10
optical bokeh without edge aura), Mic AI/Speaker ANC (full-band semantic neural
suppression via DeepFilterNet3), and restoration of pure-Rust F8 emoji picker,
sleep/lid screen lock, `ocr layar`, Thunar associations/`~/bin/` inspector, and
`Copilot+H` wireless phone/KDE Connect auto-heal.

Completed & verified in this delivery:
- **Camera AI RVM MobileNetV3 ONNX + Zero-Aura 6/10 Optical Bokeh**
  (`crates/adapters/csrc/camera_ml.cpp`, `crates/adapters/src/native/camera.rs`,
  `crates/adapters/build.rs`, `desired/host/zenbook/camera/rvm_mobilenetv3_fp32.onnx`
  SHA256 `88d4531297118f595bf2fd60f6f566aec2e559393802d1f436c380f0cbbd2828`,
  `desired/host/zenbook/camera/rvm-model.json`):
  - Upgraded from 256×144 `selfie_segmenter_landscape.tflite` to **Robust Video
    Matting (`rvm_mobilenetv3_fp32.onnx`)** via lazy `dlopen("libonnxruntime.so.1")`
    (`extra/onnxruntime-cpu 1.29.0-3`, 0 MiB ML RAM when RAW/idle; works cleanly
    at both 500 MB default and 2 GB VRAM; local `xrt 2.25.0-2` vs
    `xrt-plugin-amdxdna 2.21.75-2` has an upstream ABI mismatch preventing XDNA
    NPU webcam inference).
  - Real-time matting at `480×270` (`ds_ratio=0.75`) + fast single-channel
    `guidedFilter(4, 0.0002)` snapping alpha directly onto body/hand/hair edges
    with zero outward dilation (eliminating the ~1 cm sharp aura halo),
    symmetric cubic S-curve `[0.12..0.88]`, and foreground-excluded 6/10 optical
    disc bokeh (`r=6`).
  - Fixed blur checksum verification (`verify_blur_model_sha`) and best-effort
    `/dev/video4` loopback adoption so `Copilot+C` toggles smoothly even while
    an app holds the virtual camera open.
  - **Center-Stage Auto-Framing (`ai bingkai`)** (`crates/adapters/csrc/camera_ml.cpp`):
    rewritten to eliminate the old zoom-in/zoom-out hunting loop (`h / 0.28`)
    and twitchy velocity limits; uses a fixed crisp `1.22x` pan-headroom crop
    (`0.82`, `cv::INTER_CUBIC`, widening gently only if face exceeds `44%` height),
    two-state hysteresis FSM (`LOCKED` deadzone `±6.5% X / ±8.5% Y` + `0.38s`
    dwell ↔ `GLIDING` critically-damped `max 0.14/s` ease), YuNet threshold
    `0.52`, and `5.0s` occlusion hold.
  - **Iris-Relocation Eye Contact (`ai mata`)** (`crates/adapters/csrc/camera_ml.cpp`):
    rewritten from the invisible ~1–2 px whole-lid warp to MediaPipe 5-point
    iris-relocation (`center + radius`), keeping eyelids/lashes 100% stationary,
    reconstructing shaded sclera behind the old iris, compositing the real
    iris + pupil + catchlight toward the top-bezel lens (up to `55%` eye-height
    upward for screen reading, `±32%` horizontal), with smooth blink fade.
  - **`helpme` Camera AI guide & package manifest** (`crates/domain/src/helpme.rs`,
    `crates/cli/tests/hexagonal_engine.rs`, `core/packages/pacman.explicit.txt`):
    added dedicated `KAMERA AI` section (`ai kamera [on|off] · ai bingkai [on|off] · ai mata [on|off] · ai help`)
    and captured `deepfilternet-ladspa` + `onnxruntime-cpu` in `pacman.explicit.txt`.
  - **Operator confirmed**: `"udah ok kamera"` (RVM blur/bokeh/hands/zero-aura)
    and `"bisa saya suka"` (`helpme` KAMERA AI, Center-Stage `ai bingkai`, and
    iris-relocation `ai mata`).
- **Pure-Rust Smart Media Engine (`blueprint-media.service`) + DeepFilterNet3 48 kHz ANC**
  (`crates/domain/src/media.rs`, `crates/adapters/src/native/media.rs`,
  `desired/host/zenbook/audio/blueprint-media.service`):
  - Upgraded Mic AI & Received-Voice ANC from RNNoise to **DeepFilterNet3
    full-band 48 kHz** (`extra/deepfilternet-ladspa 0.5.6-1` →
    `/usr/lib/ladspa/libdeep_filter_ladspa.so`, `deep_filter_stereo`,
    `natural` 45 dB / `strong` 100 dB, Speaker ANC 60 dB, RNNoise kept only as
    automatic fallback), with `0.0 MiB` DSP RAM when idle (`15s` output / `10s`
    mic auto-reclaim) and `4.7 MiB` daemon RSS.
  - Preserves 5-class output (`SPEAKER`, `JACK`, `BLUETOOTH_A2DP`,
    `BLUETOOTH_HFP`, `RAW_EXTERNAL`) + 3-class mic classification, X11
    `_NET_CLIENT_LIST` call detection, per-stream simultaneous split routing
    (Spotify Spatial/OEM + Call RAW), and session-scoped manual overrides.
- **Restored Pure-Rust Desktop Tools (100% Rust, zero Python/Bash)**:
  - **F8 / `Super+.` Emoji Picker (`emoji-sticky`)**
    (`crates/domain/src/emoji.rs`, `crates/adapters/src/native/emoji.rs`,
    `desired/host/zenbook/desktop/rofi/emoji-grid.rasi`): pure OLED black
    `#000000` theme, centered on screen (`prompt=emoji` matching Openbox
    `title="*emoji*"`), frozen session layout (`keep-selection` + `keep-filter`),
    separate top Fav block (up to 20 slots, migrated from
    `~/.local/share/rofimoji/frecency`) + duplicated full 1,913-entry catalog,
    per-emoji skin-tone memory (`Shift+Enter` to change), native `libX11` +
    `libXtst` fast paste (~11 ms), and background hold-Enter spam monitor
    pulsing opposite Enter key (`KP_Enter`↔`Return`).
  - **Screen Lock on Sleep / Lid-Close / DPMS Idle (`zenbook-lock` / `blueprint-lock.service`)**
    (`crates/adapters/src/native/lock.rs`, `crates/adapters/src/native/security.rs`,
    `crates/app/src/security_service.rs`, `crates/ports/src/security.rs`):
    lazy `dlopen` of `libX11.so.6`, `libXext.so.6`, `libdbus-1.so.3`; holds
    `systemd-logind` `sleep` delay inhibitor (`PrepareForSleep`), handles
    `Session.Lock` and Xorg DPMS idle lock, fullscreen `override-redirect` black
    cover + grabs, silent Howdy face scan, lazy embedded Alacritty PAM fallback,
    stable `~/.local/bin/blueprint` path. **Operator confirmed**: `"lock sudah berfungsi"`.
  - **`ocr layar` & `ocr <file>`** (`crates/adapters/csrc/camera_ml.cpp`,
    `crates/adapters/src/native/{camera,ai}.rs`): OpenCV5 PP-OCRv3 DB +
    PP-OCRv5 Latin ONNX (`~/bin/.ocr/`) + Tesseract `eng+ind` fallback +
    `xfce4-screenshooter --region` + `xclip` UTF8_STRING clipboard
    (`OCR=READY (MANUAL; CPU; eng+ind; PP-OCRv5+Tesseract)`).
  - **Thunar File Associations, Open With & `~/bin/` Click Inspector**
    (`desired/host/zenbook/desktop/thunar/*`, `crates/cli/src/main.rs`):
    clean canonical handlers (`alacritty-nvim.desktop`, `alacritty-read.desktop`,
    `feh-viewer.desktop`, `blueprint-open.desktop`, hidden broken `nvim.desktop`,
    `mimeapps.list`, `uca.xml`, `helpers.rc`) plus `blueprint open-file <path>`
    and `launched_directly_from_thunar()` so clicking any symlink/executable in
    `~/bin/` opens Alacritty displaying symlink target, `--help`, and
    `[r]/[f]/[q]` actions. **Operator confirmed**: `"thunar ok"`.
  - **`Copilot+H` (`hp` / `hp-wireless` / `hp-kde`) + HyperOS Clipboard Auto-Heal**
    (`crates/adapters/src/native/{hp,ops,ai}.rs`): discovers POCO F6 via Avahi
    `_adb-tls-connect._tcp` / KDE LAN IP:5555 / saved endpoint / USB, manages
    `kdeconnectd`, launches `scrcpy`, restores `hp recover`, and auto-grants
    Android KDE Connect permissions (`READ_LOGS`, `SYSTEM_ALERT_WINDOW`,
    `READ_CLIPBOARD`, HyperOS `10008`/`10021`, Doze whitelist,
    `adb_allowed_connection_time=0`). **Operator confirmed**: `"kde ok"`.
    Live-verified Android 16 + HyperOS 3.0 OS boundary: PC → HP sync over KDE
    Connect remains active even after closing `scrcpy` (`Alt+F4`), whereas
    background HP → PC auto-sync via official KDE Connect `1.37.5` is blocked
    by Android 16 `logd`/`ClipboardService` (use `scrcpy` open, the 1-tap KDE
    Connect Quick Settings "Send Clipboard" tile, or `kdeconnect-android-shizuku`).
- **Live verification (Zenbook UM3406GA)**:
  - `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings**
  - `cargo test --workspace`: **28/28 PASS** (`0.18s`)
  - Release binary linked solely to `libc`/`libm`/`libgcc_s` (0 external crates);
    `libbp_camera_ml.so` built cleanly with 0 C++ warnings.
  - `media test-dsp`: **PASS** (`DEEPFILTER_LADSPA: PASS`, KEMAR/OEM SHA-256,
    LSP LV2, `FILTER_GRAPHS: PASS (5/5 valid)`); live PipeWire 1.6.12
    `blueprint_mic_ai` & `blueprint_speaker_ai` spawned cleanly at `48000Hz`.
  - `zenbook-camera _verify-model`: **PASS** (`CAMERA_MODEL=PASS (RVM-ONNX+Bokeh)`);
    live 35-frame real capture `/dev/video0 -> /dev/video4` verified `state=READY`,
    `fps=14.5` on 15 fps low-light sensor, zero crashes, clean return to RAW.
  - `emoji-sticky --check`: **PASS** (`catalog=1913 fav=20 spacer=0`, migrated
    frecency to `~/.local/state/arch-blueprint/emoji-state.json`).
  - `blueprint-lock.service`: `LOCK_INHIBITOR=HELD`, `LOCK_DAEMON=READY`.
  - `ocr`: `OCR=READY (MANUAL; CPU; eng+ind; PP-OCRv5+Tesseract)`.
  - Thunar `xdg-mime` defaults & `blueprint open-file /home/asyraf/bin/audio`
    verified; `Copilot+H` live wireless `scrcpy` + Android permission heal on
    POCO F6 (`192.168.11.39:5555`) verified.
- **Operator Manual Acceptance — PARTIAL PASS / REMAINING MEDIA ITEMS OPEN (must NOT be claimed PASS without live proof)**:
  - **Operator ACCEPTED**: Full Camera AI suite — RVM blur/bokeh/hands/zero-aura
    (`"udah ok kamera"`), Center-Stage `ai bingkai` + iris-relocation `ai mata` +
    `helpme` KAMERA AI (`"bisa saya suka"`), Sleep/lid screen lock
    (`"lock sudah berfungsi"`), Thunar associations & `~/bin/` click inspector
    (`"thunar ok"`), `Copilot+H` / KDE Connect wireless (`"kde ok"`), core media
    routing plumbing.
  - **Bluetooth A2DP/HFP (KZ AZ15)**: **PENDING** — physical A2DP music ↔ HFP call transition untested.
  - **Simultaneous real call routing**: **PENDING** — only synthetic `paplay` split-routing verified technically; real Zoom/Meet/WhatsApp/Telegram + Spotify test still open.
  - **Mic AI / Speaker ANC subjective quality (DeepFilterNet3)**: **PENDING** — upgraded from RNNoise to full-band 48 kHz DeepFilterNet3 (technical PipeWire PASS), awaiting operator voice/call listening test.
  - **OEM Speaker & Spatial AI quality optimization**: **PENDING** — tracked in Issue `#433` for measured, level-matched A/B evaluation (not blindly boosting effects).
  - **Full `pc ai` / `pc ai off` round-trip sync**: **PENDING** — live udev RGB/IR switch + broker stop/start + media override reset + reboot/resume not yet verified by operator.
  - **Tracking Issues**: `#432` (Rust Smart Media Engine & open manual acceptance), `#433` (OEM Speaker & Spatial AI measured A/B optimization).
- **Next valid step**:
  - Await operator manual acceptance tests on the remaining open audio/sync gates
    (DeepFilterNet3 Mic AI voice test, Bluetooth KZ AZ15 A2DP/HFP, simultaneous
    real call + Spotify, full `pc ai`/`pc ai off` sync, and `#433` OEM/Spatial
    A/B measurement).

---

## Previous checkpoint — 5 December 2026 (Total Rust migration complete: 0% Python, 88.8% Rust, duplicates & legacy `tests/` purged)

DECISION (5 December 2026): operator directed total migration of all remaining
custom Python helpers/tools into the root Rust engine and removal of duplicated
runtime snapshots (`desired/host/zenbook/usr-local/`, duplicate `home/` script
copies) and legacy Python `tests/` / `scripts/` / non-Rust CI workflows so the
repository cleanly contains the Arch C foundation configs + full Rust engine.

Completed & verified in this delivery:
- **Migrated all remaining custom helpers & operational tools into pure Rust (`crates/`)**:
  - `oled-shift` (`crates/domain/src/display.rs`, `crates/adapters/src/native/oled_shift.rs`):
    Picom XRender pixel-shift worker (`status|ready|probe|run|active-session|recover`),
    `xrandr --current --verbose` + kernel DRM EDID fallback, X11 `_NET_WM_CM_S0` via `DlLib`,
    `busctl` repaint, atomic `lease.json`/`native-probe.json`, RAII cleanup guard.
  - `wifi-smart`, `wifi-portal`, `auto-portal` (`crates/domain/src/network.rs`,
    `crates/adapters/src/native/wifi_smart.rs`): trust-gated MT7922 Wi-Fi selector
    (`gate|tick|inspect|recover|record-throughput`), captive-portal worker (`link|open|skip|event`),
    and `nmcli monitor` auto-portal daemon using native `nmcli`/`curl`/`dunstify`/`systemd-run`
    (zero Python / PyGObject).
  - `taskfirst` (`crates/domain/src/network.rs` `TaskfirstFeedback`,
    `crates/adapters/src/native/taskfirst.rs`): CAKE + IFB QoS feedback daemon (`status|recover|run`).
  - `vaultwarden-backup` & `domain4` (`crates/adapters/src/native/vaultwarden.rs`):
    120s batching SHA-256 fingerprint backup watcher (skipping volatile caches, rejecting symlinks)
    and off-GitHub Domain 4 recovery kit (`status|enroll|recover`).
  - `recovery`, `hostname`, `dev-db`, `guest-session` (`crates/adapters/src/native/system_ops.rs`):
    ext4 two-slot recovery manifests (`CURRENT`/`PREVIOUS-GREEN`), Xauthority-safe `zenbook`
    hostname tool, local-only MariaDB/PHP-FPM/Nginx/phpMyAdmin verifier/applier, and root PAM
    ephemeral tmpfs guest lifecycle controller.
- **Purged all remaining Python scripts, duplicate snapshots, and legacy Python tests**:
  - Removed `tests/` (8 legacy Python test files), `scripts/` (8 legacy Python/wrapper scripts),
    `.github/workflows/{domain4-recovery,local-dev-db}.yml` (`.github/workflows/rust.yml` is the sole CI),
    `desired/host/zenbook/usr-local/` (duplicate `/usr/local` & `guest-home{,.previous}` snapshots),
    duplicate `desired/host/zenbook/home/{bin/.wifi-smart/{helper,portal,auto-portal},.local/libexec/arch-blueprint/oled-shift}`,
    and all 19 migrated `.py`/`.sh` reconcilers & workers under `desired/`.
  - Code composition after cleanup: **Rust 88.8% (933.7 KiB), Python 0.0% (0 files)**.
- **Verification & live Zenbook cutover**:
  - `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings**
  - `cargo test --workspace`: **22/22 PASS** (`0.17s`), covering all 12 machine domains +
    `TaskfirstFeedback`, `oled-shift` xrandr parser, `wifi-smart` scoring/confirmation scans,
    `vaultwarden` fingerprint, `mypc-sync`, `zenbook-captions`, `zenbook-camera`, and `~/.os-logs`.
  - Release binary: `target/release/blueprint` (`3.0 MiB`, 0 external Cargo crates, linked solely
    against `libc.so.6`, `libm.so.6`, `libgcc_s.so.1`; `blueprint domains` median latency **`0.98 ms`**).
  - Live host cutover: `CUTOVER_VERIFY=PASS (63/63 links -> Rust blueprint)` including
    `~/.local/libexec/arch-blueprint/oled-shift` and `~/bin/.wifi-smart/{helper,portal,auto-portal}`;
    `OLED_NATIVE_API=PASS`, `OLED_SHIFT=ACTIVE` (`PASS_FOR_THIS_SOURCE_AND_PANEL`),
    all 5 user services (`blueprint-oled-shift`, `blueprint-wifi-smart.timer`, `blueprint-copilot`,
    `blueprint-lock`, `drive-sync-watch`) verified `active`; temporary cutover backups removed.
  - Physical root files (`/etc/pam.d/*`, `/usr/local/libexec/*`) left untouched per safety boundary.
- **Next valid goal**:
  - Fresh Arch reconstruction proof (`#393`) directly from `main` using the root Rust `blueprint` engine.

---

## Previous checkpoint — 5 December 2026 (`~/.os-logs` daily Rust + Arch/C error logs, `clean pc` retention, `helpme` entry, and permanent Rust-only PC script mandate)

DECISION (5 December 2026):
1. All future PC scripts and custom automation MUST be Rust-based inside the
   root Cargo workspace (`crates/`), NOT Python (recorded permanently in
   `AGENTS.md`).
2. Centralized daily OS error logging lives at `~/.os-logs/YYYY-MM-DD.log`
   (with `~/.os-logs/today.log` symlinked to today's file), capturing both
   Rust engine errors (`[RUST/*]`) and Arch/C base errors (`[ARCH-C/*]` from
   kernel/systemd `journalctl -p err..emerg` and failed units).
3. `clean pc --apply` prunes yesterday-and-older daily log files (`< today`)
   while preserving today's log; `helpme` (`PERAWATAN PC`) lists
   `blueprint logs --help`; `info pc` syncs Arch/C errors and links
   `~/.os-logs/today.log`.

---

## Previous checkpoint — 5 December 2026 (100% Rust control plane + native C++ camera ML + legacy cleanup complete)

DECISION (5 December 2026): completed full migration of the last remaining
custom Blueprint worker (`zenbook-camera`) into the root Rust hexagonal engine
with native OpenCV 5.1.0 + MediaPipe C API kernels, and purged obsolete legacy
pilots, superseded scripts, superseded Python tests, and dead CI workflows.

Completed & verified in this delivery:
- **`zenbook-camera` migrated to Rust + native C++ ML backend**
  (`crates/domain/src/ai.rs`, `crates/adapters/src/native/camera.rs`,
  `crates/adapters/csrc/camera_ml.cpp`, `crates/adapters/build.rs`):
  - Rust owns the full CLI (`zenbook-camera`, `ai kamera`, `ai bingkai`,
    `ai mata`), `pc-mode` gating, SHA-256 verification of all 3 model assets,
    `udevadm` unique ASUS RGB source discovery (no IR fallback), `v4l2loopback`
    RAII lifecycle + `node.json` recovery receipt, V4L2 ioctls
    (`VIDIOC_S_CTRL`/`VIDIOC_G_CTRL`, `CLIENT_USAGE = 0x10E00001` with
    compile-time `size_of::<V4l2Event>() == 136` assertion), `LatestCapture`
    `ffmpeg` pipe thread with `PR_SET_PDEATHSIG`, and private
    `blueprint-camera` group isolation.
  - Native C++17 kernel (`camera_ml.cpp`, compiled via zero-crate `build.rs`
    into an on-demand `libbp_camera_ml.so` installed to
    `~/.local/lib/blueprint/libbp_camera_ml.so` and loaded lazily via `DlLib`
    only when `zenbook-camera` executes — keeping `blueprint` linked solely
    against `libc`/`libgcc_s` with zero OpenCV/OpenGL/LAPACK `DT_NEEDED`
    overhead on CLI commands or daemons): OpenCV 5.1.0 TFLite portrait blur +
    `ximgproc::guidedFilter` + halo-free background blur, OpenCV 5.1.0 YuNet
    ONNX speed-adaptive framing, and MediaPipe C API (`libmediapipe.so` loaded
    with `RTLD_NODELETE`, `file_descriptor = -1`) 478-landmark binocular
    eye-contact warp.
- **Obsolete legacy cleanup**:
  - Deleted entire `pilot/` directory (18 historical pilot files).
  - Deleted replaced camera & maintenance Python scripts
    (`desired/host/zenbook/bin/zenbook-camera`, `eye_contact.py`,
    `desired/host/zenbook/maintenance/{manage,navigation}.py`).
  - Deleted 14 one-off historical migration scripts in `scripts/`, 16 dead
    legacy `.github/workflows/*.yml`, and 94 superseded legacy tests in
    `tests/`.
  - Preserved intentionally: `bash-init.bash` (Bash shell init), `nvim-help`
    (static manual), personal helpers (`auth`, `idn/*`, `project/school`),
    declarative configs/models under `desired/`, and the 8 recovery/guest/
    dev-db scripts + tests (`domain4-recovery`, `setup-guest`,
    `setup-local-dev-db`, Vaultwarden backup/restore, hostname recovery).
- **Verification & live Zenbook cutover**:
  - `csrc/camera_ml.cpp`: **0 warnings** (`-Wall -Wextra`)
  - `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings**
  - `cargo test --workspace`: **17/17 PASS** (16 integration + 1 unit,
    including real end-to-end OpenCV5 TFLite blur + YuNet ONNX framing +
    MediaPipe C API eye-contact + `BGR2YUV_I420` kernel probe in `0.15s`)
  - Release binary: `target/release/blueprint` (`2.3 MiB`, 0 external Cargo
    crates)
  - Live cutover: `CUTOVER_VERIFY=PASS (59/59 links -> Rust blueprint)`,
    `zenbook-camera _verify-model` -> `CAMERA_MODEL=PASS`, resident services
    (`blueprint-copilot`, `blueprint-lock`, `drive-sync-watch`) all `active`;
    temporary `cutover-backup.tsv` removed.
- **Next valid goal**:
  - Fresh Arch reconstruction proof (`#393`) directly from `main` using the
    root Rust `blueprint` control plane.

---

## Previous checkpoint — 5 December 2026 (Rust promoted to main repo root + mypc-sync & zenbook-captions migrated)

DECISION (5 December 2026): operator promoted Rust from sidecar `engine/` to
the **primary root workspace** of `Asyraf2003/arch-blueprint` (`main` branch,
local checkout cleanly on `main`) and directed full migration of remaining
custom Python automation into Rust (`mypc-sync`, `zenbook-captions`, then
`zenbook-camera`) while keeping Bash shell init (`bash-init.bash`), static
manual (`nvim-help`), and native Linux applications intact.

Completed & verified in this delivery:
- **Rust promoted to repo root**: moved Cargo workspace out of `engine/` to
  root `Cargo.toml`, `Cargo.lock`, and `crates/{domain,ports,adapters,app,cli}`
  (`rust 1.100.1`, `0` external Cargo dependencies, offline compilable).
  Updated `discover_repo_root()` (`Cargo.toml` + `crates/cli/Cargo.toml`),
  `.gitignore` (`/target/`), Rust-first `README.md`, and added
  `.github/workflows/rust.yml` (`cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace`, `cargo build --release`).
- **Legacy CLI/daemon duplicates removed**: deleted 55 already-replaced legacy
  Bash/Python scripts (`51` in `desired/host/zenbook/bin/*` + `mypc-watch` +
  `openbox-session-start` + `mypc-sync` + `zenbook-captions`), preserving
  `bash-init.bash`, `nvim-help`, personal project helpers (`auth`, `idn/*`,
  `project/school`), and `zenbook-camera` pending its ML backend migration.
- **`mypc-sync` migrated to pure Rust** (`crates/domain/src/sync.rs`,
  `crates/adapters/src/native/mypc_sync.rs`, `crates/adapters/src/native/json.rs`):
  full 7-folder Google Drive asymmetric sync policy (PC new upload, Drive new
  download, PC delete tombstone `(0,5)`, Drive delete archive to
  `~/.history/mypc` + local delete `(0,0)`, simultaneous edit `.conflictN`
  preservation), legacy `.path1.lst`/`.path2.lst` upgrade support, atomic
  `0o600` `snapshot.json`, `rclone.conf` INI validation, `FileLockGuard`
  single-instance locking, and direct in-process `watch_paths` inside
  `mypc-watch` (zero Python subprocess).
- **`zenbook-captions` migrated to pure Rust** (`crates/domain/src/ai.rs`,
  `crates/adapters/src/native/captions.rs`): live playback captions (`ai teks`),
  8s clipboard dictation (`ai dikte on`), and Win+H toggle voice typing
  (`ai dikte toggle`/`off`) using native PipeWire (`pw-dump`/`pw-record`),
  RAII `libfvad.so.0` WebRTC VAD via `DlLib`, `whisper-cli` with pure-Rust
  RIFF/WAVE encoding, native `libgtk-3.so.0` floating overlay via `DlLib`, and
  `libX11.so.6` Escape grab; also wired `ai teks`/`ai dikte`/`ai kamera` and
  fixed `ai voice|mic` false-success in `crates/adapters/src/native/ai.rs`.
- **Verification & live Zenbook cutover**:
  - `cargo clippy --workspace --all-targets -- -D warnings`: **0 warnings**
  - `cargo test --workspace`: **16/16 PASS** (15 integration + 1 cutover unit,
    including `mypc-sync` asymmetric policy/snapshot round-trip and live
    `libfvad.so.0` FFI parity tests)
  - Release binary: `target/release/blueprint` (`2.1 MiB`, 0 external deps)
  - Live cutover: `CUTOVER_VERIFY=PASS (58/58 links -> Rust blueprint)`
    including `~/.local/bin/mypc-sync` and `~/bin/zenbook-captions`;
    `blueprint-copilot.service`, `blueprint-lock.service`,
    `drive-sync-watch.service` all `active`; temporary `cutover-backup.tsv`
    removed.
- **Remaining migration queue**:
  1. `zenbook-camera` (Rust broker/V4L2/v4l2loopback + native OpenCV/ML backend
     preserving blur, YuNet framing, and MediaPipe eye-contact parity)
  2. Final legacy repository cleanup (`pilot/`, superseded `scripts/` and
     superseded Python `tests/`/`.github/workflows/`)
  3. Fresh Arch reconstruction proof (`#393`) using root Rust `blueprint`.

---

## Previous checkpoint — 5 December 2026 (Rust Hexagonal Engine priority shift)

DECISION (5 December 2026): operator shifted active priority to building a
side-by-side full-Rust Hexagonal Architecture engine inside one dedicated folder
(`engine/`, no docs clutter, `helpme` included) while temporarily pausing P0
#393 fresh reconstruction and preserving all 78 live links / existing GREEN
baseline intact.

Scaffolded, ported, and release-built `engine/` Cargo workspace (`rust 1.100.1`,
zero external crate dependencies, offline compilable, `1.3M` release binary
`engine/target/release/blueprint`) with **ALL 12/12 machine boundaries running
100% pure Rust native adapters (ZERO Python/Bash script delegation inside any
native adapter)** while preserving `LegacyScriptAdapter` solely on the `legacy`
hexagonal rollback slot:
- `engine/crates/domain`: pure-Rust domain logic for all 12 boundaries
  (`helpme`, `power`, `audio`, `display`, `network`, `ai`/shortcuts, `security`,
  `dev`, `sync`, `maintenance`, `phone`, `guest`), `AdapterMode` (`native` |
  `legacy` | `experimental`), and structured `LogEvent`/`LogLevel`.
- `engine/crates/ports`: hexagonal port traits (`OpenboxConfigPort`, `PowerPort`,
  `AudioPort`, `DisplayPort`, `NetworkPort`, `AiPort`, `SecurityPort`, `DevPort`,
  `SyncPort`, `MaintenancePort`, `PhonePort`, `GuestPort`, `LogPort`,
  `SwitchConfigPort`, `DomainAdapter`, `CommandRunner`, `FileSystem`,
  `SystemdPort`).
- `engine/crates/adapters`: 100% pure-Rust native Linux adapters across all 12
  domains + zero-crate `posix.rs` (FIPS SHA-256, `/proc` identity, X11 server
  identity, POSIX `SIGTERM`, raw `termios` masked `*` password reader & TUI
  menu, runtime `dlopen` `libX11`/`libXrandr` CTM grayscale engine) +
  `FileSwitchConfigAdapter` (`~/.config/arch-blueprint/engine-switches.conf`) +
  `FileLogAdapter` (`~/.local/state/arch-blueprint/engine.log`) +
  `LegacyScriptAdapter` rollback bridge + in-memory test adapters.
- `engine/crates/app`: `BlueprintEngine` hexagonal router (per-domain
  `native`/`legacy`/`experimental` switch, automatic error logging, safe
  rollback) + all 12 native Rust domain services.
- `engine/crates/cli`: multi-call `blueprint` binary (`status`, `domains`,
  `switch`, `logs`, `helpme`, `<command>`, plus `argv[0]` symlink dispatch) and
  integration test suite (`engine/crates/cli/tests/hexagonal_engine.rs`, 8/8 PASS,
  0 warnings, `target/release/blueprint` 1.3M verified on `info pc`, `clean pc`,
  `guest verify`, `update pc --dry-run`).

LIVE CUTOVER COMPLETED & VERIFIED (5 December 2026 — Pure-Rust Engine + Daemons):
- Operator approved full switch to pure-Rust engine with legacy adapters and
  temporary cutover backups cleaned up.
- Installed release binary at `/home/asyraf/.local/bin/blueprint` (`0755`,
  1.5M, 0 external deps, 8/8 tests PASS, `LegacyScriptAdapter` removed).
- Atomic symlink cutover: `CUTOVER_VERIFY=PASS (56/56 links -> Rust blueprint)`
  covering all CLI/shortcut/daemon entrypoints in `~/bin/*` and
  `~/.local/bin/{ds,secure-launch,openbox-session-start,mypc-watch}`.
- Live resident user services restarted directly onto Rust binary:
  `blueprint-copilot.service` (`active`, `COPILOT_KEYS=VERIFIED`),
  `blueprint-lock.service` (`active`, `FACE_AUTH=READY`),
  `drive-sync-watch.service` (`active`).
- Temporary `cutover-backup.tsv` and `~/bin/__pycache__` / `~/.local/bin/__pycache__`
  cleaned up per operator instruction.
- Intentionally preserved untouched: shell config (`.bashrc`, `bash-init.bash`),
  personal Google Drive 7-folder sync engine (`~/.local/bin/mypc-sync`), ML
  OpenCV/ONNX workers (`zenbook-camera`, `zenbook-captions`), and static manual
  (`nvim-help`).

RUST ENGINE HARDENING & BENCHMARK PASS (5 December 2026):
- P1 false-success eliminated: `set_mic_ai` verifies `systemctl` start/stop and
  `is-active`, `sync_ai_mic_mute` propagates `pactl` errors (including from
  `mic mute`/`unmute` and `zenbook-osd`), `HotspotAction::Setup` applies
  `nmcli connection modify` before saving `hotspot.conf`, `bt_power_off` fails
  when both `bluetoothctl`/`pkexec` and `rfkill` fail, `run_idle_daemon` only
  marks `suspended_for_idle` after `systemctl suspend` succeeds, and
  `rollback_cutover` reports real removal errors instead of discarding them.
- P1 verified rollback: `set_epp` and `set_vram` roll back on write, status, or
  readback mismatch and verify readback after rollback (`ROLLBACK=VERIFIED` vs
  `ROLLBACK=FAILED`); `BatAction::SetPowerMode` verifies thermal rollback on
  EPP failure.
- P1 FFI & terminal RAII: added `DlLib` RAII loader with mandatory null-pointer
  checks before function-pointer cast and automatic `dlclose` (`posix.rs`,
  `daemons.rs`), `X11DisplayGuard` + null-checked `modifiermap`, `FileLockGuard`
  RAII for `flock`, `Termios` compile-time 60-byte ABI assertion, and
  `RawTerminalGuard` (`Drop` restoration, `ISIG` cleared for safe Ctrl-C,
  checked restore, and `poll()` 25ms Escape disambiguation).
- P2 reliability: transactional cutover auto-rollback on mid-flight symlink
  error (`cutover.rs`), bounded 90s default (configurable) subprocess timeout
  with pipe-reader threads + kill/reap in `OsCommandRunner::run` (`system.rs`),
  and failure-injection tests (`14/14 PASS`: 13 integration + 1 unit).
- P3 cleanup: removed dead `AdapterMode::Legacy` contract (keeping `Native` and
  `Experimental`).
- Verification & live Zenbook metrics: `cargo test` **14/14 PASS**,
  `cargo clippy --all-targets -- -D warnings` **0 warnings**, release binary
  `1.59 MiB` (`1,664,584` bytes, 0 external deps), `CUTOVER_VERIFY=PASS (56/56)`,
  median latency (10 runs): `blueprint domains` `0.79ms`, `bat` `0.81ms`,
  `helpme shortcuts` `1.31ms`, `vol` (`wpctl`) `22.24ms`, `info pc` `878.34ms`;
  resident daemons (`active`): `blueprint-copilot.service` `PSS 0.75 MiB`,
  `blueprint-lock.service` `PSS 0.56 MiB`, `drive-sync-watch.service`
  `PSS 0.56 MiB` (total `1.87 MiB` PSS).

---

## Previous checkpoint — 16 November 2026

GOAL: finish relevant Arch Blueprint work and close PR/Issue backlog until v2 is
independently GREEN, stable, recoverable and reconstructable. PHASE: finish
reconstruction implementation first, then one consolidated acceptance run. **The
whole project is NOT GREEN.** GitHub is the remaining-work backlog.

Operator intent: **Arch + Arch Blueprint**, with native package/system/application
owners. The Frankenstein runtime/MVP is retired. Nix/Gentoo names in the doctrine
remain design references, not runtime dependencies. Boot-generation menu work is
explicitly deferred. Preserve accepted features, private data and recovery.

Publication: authenticated **Asyraf2003**, one file per commit/push, with
`Co-authored-by: Enliani <349168006+enliani01@users.noreply.github.com>`.
This supersedes older Liya-publisher wording. Do not rewrite published history.

## Resolved operator correction — inactive KWallet dependency

15Nov operator rejects KWallet as an unrequested feature and asks for removal;
report apparently-unused features before enabling/promoting them. The explicit
KWallet choice was made only in the fresh VM from historical policy, not newly
installed on the host by this work. That choice is withdrawn. The active guest
package download was stopped before any ALPM transaction/installation; cache
retained; KWallet had not yet been installed in VM at that checkpoint. Independent reviewed AUR source
prefetch subsequently completed successfully; do not repeat it.

Host native dependency proof: `kwallet6.31.0-1` was already a transitive package,
required by kio and qtkeychain-qt6. Ordinary removal is refused; native cascade
would remove kdeconnect, kmag and copyq plus their kio/qtkeychain dependencies.
These accepted applications were not silently removed or bypassed with nodeps.
Native KConfig now disables Wallet.Enabled, KSecretD.Enabled and
org.freedesktop.secrets.apiEnabled; all false read back, no wallet/secret daemon
running. No wallet data was present in either native storage directory; no
credentials were deleted or browser storage changed. Exact scoped proof:
`proof/operator-kwallet-removal-boundary.json` in the existing private VM task.

DECISION received15Nov: preserve KDE Connect/KMag/CopyQ; KWallet may remain only
as a non-active transitive dependency. Conflict CLOSED, no application removal.
The disabled native configuration is deployed before guest dependency installation;
KWallet is installed with `--asdeps`, never promoted to the explicit manifest.
Stopping our prior download left a stale native db.lck; it was removed only
with all package processes absent and the old unit terminal. Cache/DB preserved.
The resumed native unit is
`blueprint-native-workstation-accepted-dependencies-resume`.
Exact decision is in `proof/operator-kwallet-decision.json`. Do not re-ask this
choice or enable the wallet/secret-service feature on either target.

## Zenbook update pc — CPU-only python-dlib

The active `~/bin/update` → `~/bin/update-pc` route uses
`desired/host/zenbook/maintenance/manage.py`. Its regular yay upgrade skips
both dlib variants. An installed `python-dlib` is checked against a fresh AUR
checkout, where the CPU-only switch and package metadata are validated before
makepkg can build a newer version. The AUR cache edit is no longer required.
The dlib build uses existing build dependencies and retains package archives
under the yay cache. Howdy continues to depend on the CPU package.

On 22 November, the operator's native `update pc` ended with `UPDATE_PC=PASS`.
Yay skipped dlib and completed the regular upgrades. The fresh CPU-only build
and pacman transaction upgraded `python-dlib` and `python-dlib-debug` to 20.1-1.
Live import from the system package reports dlib 20.1.0 and
`DLIB_USE_CUDA=False`. Pacman confirms that `python-dlib-cuda`, `cuda`,
`cudnn` and `ccache-ext` are absent. The dlib step then reported
`PYTHON_DLIB_CPU=UP_TO_DATE 20.1-1` against a fresh AUR checkout.

Maintenance and publication suites passed (40 tests). The rollout and updated
package manifest are on remote main at `a5058dc8`. Post-update capture,
input/gesture checks and feature refresh passed. `PREVIOUS-GREEN` was preserved
and `CURRENT` awaits its independent recovery attestation.

## Completed automatic update pc capture — Issue #398 CLOSED

Operator goal for explicit update pc is implemented/deployed/tested/natively
verified: centralized native-root discovery captures new/nested/hidden settings,
scripts and non-executable companions without per-file enrollment. Operator live
configuration is latest intent. Existing component destinations/native lifecycles
stay compatible; modes/deletions/package removals and interrupted-push order are
preserved. No continuous unattended capture was added.

Actual operator shell route `source ~/bin/.bashrc; update pc --git-only` exits0:
CONFIGURATION_DISCOVERY=PASS files208, NATIVE_CAPTURE=PASS,78 managed links,
UPDATE_PC_GIT_ONLY=PASS. Independent projected live/canonical comparison has0
mismatches; source and remote main both298d7f69195e747784d88d2eefa48ecbcde8ba8f,
worktree CLEAN. All133 delivery commits are one file each, authored Asyraf with
Enliani co-author. Primary credential/profile/cache/runtime/model stores remain
outside publication; mixed JSON/INI snapshots omit secret fields while preserving
non-secret preferences, external credential references and byte-identical live
files. Existing native app config was not overwritten or reverted.

Proof:20 focused maintenance regressions,22 CLI,3 presentation,4 native-entry
PASS; Update PC CI43585484981 PASS (including native Copilot routing). Private
native logs/readback: `~/projects/maintenance/update-pc-capture-20261114/`.
An externally terminated intermediate push left an unpublished commit; exact
sequential resume completed without reset/rewrite. Native transient proof units
avoid losing this task's process during chat steering; they are not product daemons.

Guest integration exposed an obsolete exhaustive script-registration gate after
the new non-executable shell companion was captured (CI43585710373). The guest
owner now keeps every unlisted operator file private automatically; only explicit
shared intent enters its baseline. Missing/overlapping declared entries still
fail.40 guest regressions PASS, including new executable/non-executable/hidden
files and invalid sharing policy. Fix/test commits d908efa/416d883 were published
by the actual operator shell `update pc --git-only`, exit0,208 captured files,
78 links PASS. Full guest CI43586124643 then passed these regressions but exposed
the legacy script pilot's fixed0755 assumption. The pilot now discovers nested/
hidden companion files and preserves each canonical file mode throughout native
staging, rollback capture and verification. Its real temporary-HOME materialization
regression and all21 maintenance tests PASS; canonical pilot validation PASS.
Full guest CI43586323574 at bd78dad PASS, including real Linux namespaces,
tmpfs/PAM/UID/nft proof and operator regressions. Native pilot content/mode
identity matches the actual workstation; generated receipt refreshed only after
that equality proof. Operator shell `update pc --git-only` republished the fixes
successfully, one file per commit with the required author/co-author.

## Current proof and closed boundaries

- **Final workstation manual acceptance CLOSED (#364,15Nov):** operator answered
  the consolidated speaker/microphone/ANC, camera/captions/dictation and relevant
  Wi-Fi/Bluetooth/jack/AZ15 checklist with “sudah lulus semuaa”. Accepted as actual
  operator use/quality proof, alongside already-persisted native component tests.
  Previously accepted boot/Copilot checks were not repeated. No precise codec
  value or unobserved external-network handover is invented. OLED natural startup
  subsequently passed (#397); fresh reconstruction, physical Secure Boot and
  second-PC gates remain.


- **Accepted kernel/TPM boot:** the accepted `linux 7.3.4-arch1-1` matched installed
  `linux 7.3.4.arch1-1`; installed LTS then was `6.18.63-2`. Operator explicitly confirms
  this restart unlocked SSD automatically and reached normal desktop. Native boot
  owner `verify` passes content/PCR signatures for BOTH UKIs and canonical inputs/
  TPM policy. `BootCurrent=0000` matches the owned direct Arch Blueprint UKI;
  native `cryptsetup open --test-passphrase --token-only` succeeds on slot2.
  No boot/LUKS/enrollment/firmware changes or agent-triggered reboot were made.
  Later read-only observation on boot12933848 shows current/installed
  `linux7.3.4-arch1-2`, LTS6.18.63-3, SecureBoot=false/SetupMode=false. Earlier
  signing proof is not silently carried over to those updated image bytes; the
  grouped continuation checks CURRENT signatures/native inputs before firmware.
- **Secure Boot physical transition OPEN, specifically APPROVED15Nov:** operator
  accepted `~/projects/maintenance/blueprint-secureboot-20261115/PLAN.md`, including
  local password validation, private backup, signing, supervised firmware/reboots
  and PCR rebind; stop if firmware only offers clearing all trust. Actual masked
  password-slot0 test PASS, LUKS metadata unchanged. Fresh HOST-only sbctl keys now
  generated; both UKIs and both fallback EFI applications signed and registered.
  Both UKIs actually rebuilt with the native sbctl post hook; content/PCR/input/
  token-policy verify and current automatic token-only unseal PASS. All LUKS and
  firmware PK/KEK/db/dbx bytes remain unchanged; Secure Boot OFF, SetupMode OFF.
  Private header/UKIs/inputs/PCR keys/receipt/trust backups retained under
  `/var/lib/arch-blueprint/secureboot-transition-20261115/before-signing`.
  Factory certificate negative serials make default sbctl trust export incomplete;
  upstream native `GODEBUG=x509negativeserial=1` restores PK1/KEK3/db6 exactly equal
  to raw firmware fingerprints. Apply only to explicit trust commands, no global
  environment/TLS change. All6 db and3 KEK originals staged as native custom DER;
  original PK/dbx raw retained. Physical signing receipts under the same task:
  `password-recovery-proof.json`, `host-signing-proof.json`,
  `factory-trust-native-export.json`. First physical signed-image reboot ACCEPTED:
  operator reports “berhasil oto masuk di reboot”; current boot ID
  c8ac1499-3bd7-4e4b-b73d-06a9f468a8b0 differs from pre-signing
  ac8dafc1-39b7-4d54-94ba-2392760c8529, linux7.3.4-arch1-1, BootCurrent0000 and
  primary order unchanged. SecureBoot=false, SetupMode=false, sbctl installed.
  Exact scoped receipt `physical-first-signed-boot.json` retained in the private
  task. The one operator-terminal batch then returned native post-boot PASS:
  both UKI/PCR/input/token policy checks, automatic slot2 unseal and all four
  expected EFI signatures. Exact `physical-post-reboot-native.json` confirms the
  same new boot and owned BootCurrent0000. Current agent session is
  workspace-write/restricted network: sudo reports
  no-new-privileges and user D-Bus is denied. These are sandbox boundaries, not a
  broken host sudo policy or read-only physical root. The prepared
  `verify-after-reboot.sh` completed successfully in the operator terminal.
  Firmware enrollment is
  still pending; approval remains valid. Never repeat RSA repair or wipe slots.
- **Frankenstein runtime removed:** pacman removed only `frankenstein-core` and
  `frankenstein-openbox` `0.2.0-1`; native Arch dependencies remain. Before removal,
  both legacy services were disabled/inactive, no runtime consumer was found,
  and xinitrc/Openbox/vol/mic resolved to Blueprint. All77 managed links still
  match. Installed snapshot equals actual package inventory after removal;
  provider coverage PASS. Releases retained in pacman cache for historical
  recovery generations. Old private archive directory names/hostname migration
  compatibility are historical input layouts, not runtime dependencies.
- **Fresh session executable fixed:** xinitrc directly executes
  `~/.local/bin/openbox-session-start`; main now retains its required executable
  bit (`e8dd6ab`). Existing normal desktop operation is preserved.
- **Native package intent:** current manifests, installed.json, providers.json,
  toolchains.json and five local PKGBUILDs own their existing classes. Signed
  vendor `chatgpt-bin` is explicitly retained by the14Nov operator override;
  historical AUR chatgpt-desktop/retired hotkeys remain excluded. NPU XRT packages
  are installed; prior real GEMM PASS proves only the diagnostic workload, not
  NPU ASR/camera acceleration.
- **Copilot accepted:** all physical letter shortcuts work while held (operator
  report). Current all-level F23 mapping, XKB reset recovery and native systemd
  restart supervision preserve standalone Copilot/Super+Copilot and normal
  Super. Native private-display48-action proof and real G OFF/ON proof are valid.
  Use physical labels in helpme; absent UM3406 media keys remain omitted.
- **Fullscreen Alacritty auth/Copilot UI & sleep/resume lock (3 December):**
  `secure-launch` now replaces its centered `rofi` fallback with fullscreen
  Alacritty (default `alacritty.toml` font/colors/style, `Face not recognized.
  Enter password: ` with `*` masking) while preserving Howdy-first
  `browser-auth`, operator `$USER` `system-auth` verification (`root` account
  is locked `L`), guest bypass, non-empty nonce verification (immune to
  Alacritty exit-0), and `app-lifecycle` routing. Copilot single-tap picker
  (`copilot-mode-watch` + `ai-launcher` + Openbox `rc.xml`) now runs in
  fullscreen Alacritty with default font/style, concise Linux-style header
  (`Select AI application:`) and only the 4-item keyboard list (no usage guide
  footer), suppressing triggers while screen-locked. Added native `zenbook-lock`
  + `blueprint-lock.service` (auto-started by Openbox `autostart`, registered
  in `manage.py`) using `systemd-logind` `PrepareForSleep` + `delay` sleep
  inhibitor, X11 `override_redirect` fullscreen cover with active
  keyboard/pointer grabs, embedded Alacritty renderer (masked `*` prompt with
  core-X11 fallback), `dunst` pause/restore, Howdy `compare.py` face scan on
  wake (avoiding `pam_faillock` pollution) and `pamtester system-auth` password
  fallback. Also locks automatically when Xorg DPMS turns the display off
  during idle (following `bat` `OFF_MINUTES`, e.g. 3 min), keeping the display
  physically off (`DPMSForceLevel(DPMSModeOff)`) and running silent face scan
  on a pure-black `#000000` cover with invisible cursor before ever launching
  Alacritty; Alacritty appears only on face failure and scrolls retries
  line-by-line (`Authentication failed.` -> next prompt). `secure-launch` also
  prefers Howdy `compare.py` directly before `browser-auth` fallback so missed
  face scans no longer fall through `system-auth` with `/dev/null` and trigger
  `pam_faillock` lockouts, and both invoke `compare.py` with `DISPLAY`/
  `WAYLAND_DISPLAY`/`XAUTHORITY` unset and `PATH=/nonexistent` so `howdy-gtk`
  never spawns its floating hat-logo auth popup. Proof: 14 focused
  auth/lock/Xvfb cases (`tests/test-auth-lock-ui.py`),
  40 guest, 14 lifecycle, 22 CLI, 19 publication, 64 OLED, and 48-event native
  Copilot proof PASS; live `blueprint-lock.service` active with `LOCK_INHIBITOR=HELD`
  and `FACE_AUTH=READY`. Physical suspend/resume and idle-DPMS cycles await operator observation.
- **Alacritty-style Dunst notifications & Wi-Fi portal-only click (4 December):**
  Replaced the temporary resident `blueprint-notify-click.service` with a 0-daemon
  native Dunst setup per operator refinement. `desired/host/zenbook/dunst/dunstrc`
  now renders pure-black (`#000000`) Alacritty-style notifications at `top-center`
  (`offset = (0, 4)`), `DejaVu Sans Mono 10` (matching Alacritty `size = 6.0` scaled
  by the 14" 1920x1200 OLED's ~162 physical DPI), plain text without bold headers
  (`format = "%s\n%b"`, `[zenbook_osd]` `format = "%s"`), `icon_position = off`,
  `show_indicators = false`, `corner_radius = 0`, max width ~5 cm (`width = (0, 304)`,
  ~318 px outer), and max 2 lines (`height = (0, 48)`).
  Left-click uses `open_url, close_current` with `browser = /usr/bin/brave --password-store=basic --new-tab`
  so only Wi-Fi portal notifications (sending `<a href="http://neverssl.com/">...</a>`
  from `desired/host/zenbook/wifi-smart/portal`, its `home/bin/.wifi-smart/portal`
  mirror, and `home/bin/.wifi-smart/auto-portal`) open the login portal on click, while
  all other notifications simply close; right-click closes current, middle-click closes all.
  Zero resident background daemon (0 KB RAM idle). Proof: `tests/test-notify-click.py`
  (real `Xvfb`+D-Bus+Dunst geometry/click checks) + 27 Wi-Fi portal tests PASS (30/30 OK);
  live `~/bin/.wifi-smart/auto-portal` + `~/bin/.wifi-smart/portal` deployed (`0755`),
  `wifi-auto-portal.service` restarted, and `dunstctl reload` applied. Live click on the
  Wi-Fi portal notification awaits operator confirmation before `update pc`.
- **Super + Copilot camera startup restored (22 November):** the live journal
  confirmed the shortcut reached `pc`, which rolled back because OpenCV 5.1.0
  lacked the classic DNN engine. The live-linked `zenbook-camera` now selects
  the explicit built-in CPU engine when classic is absent. The pinned model
  produced foreground/background masks and portrait blur on a public fixture.
  Broker and framing suites passed (51 tests). The live `pc` device transition
  reached AI with Camera AI ready and idle, then restored and verified Default
  with native RGB and protected IR. The live test called the device transition
  directly and did not exercise the physical chord or the mode's background jobs.
- **Shortcut and AI diagnostics (23 November):** the EasyEffects upgrade from
  8.3.2-1 to 8.3.3-1 left the owned user service on
  `/usr/bin/easyeffects (deleted)`. Its IPC executable check blocked PC mode
  recovery. The audio owner now replaces that stale process and reads back the
  saved preset. Live `update pc --features-only` passed audio, the synthetic
  Camera AI model check and Copilot service/keymap readback. The simulated
  Super + Copilot chord in the live session completed recovery to Default.
  The device transition then reached AI with Camera AI ready and the saved
  audio preset loaded, and returned to verified Default. Background jobs were
  outside this second check.
  Private X11/Openbox proof passed all 14 Copilot letter bindings, tap and mode
  chord with 48 action invocations. The live Copilot + H chord reached mirroring
  and logged `KDE_ADB_DISCOVERY_MISSING`: the bound POCO was reachable in KDE,
  and ADB and Avahi returned no TLS advertisement. Direct Wi-Fi connectivity
  passed (three replies, zero packet loss), and Avahi resolved the POCO's own
  KDE service on that interface. The saved ADB port returned connection
  refused at the current phone IP. Live mirroring still needs a working ADB
  endpoint. The operator asked to diagnose the wireless path directly.
  Keyboard command failures, AI provider failures and post-update check errors
  are in the user journal. See the commands in `docs/76-command-reference.md`.
  The operator's earlier trace exposed a separate reproducible false-negative:
  KDE reported the gateway while the POCO's authorized ADB transport used
  another IP. The bound ADB serial now follows fresh advertisements from both
  native providers throughout retry, with authorization still required. All
  19 wireless discovery and 10 KDE cases pass. Current ADB discovery remains
  empty. Tailscale POCO is offline and its Termux LAN SSH port refuses
  connections. See `docs/77-hp-kde-lifecycle-2026-11-17.md` for the two cases.
- **CLI regression resolved:** the Antigravity installer added an absolute
  duplicate of the user bin path already loaded by `bash-init.bash`. The Bash
  entry point now uses that portable initializer alone. All 22 CLI cases pass.
  Wireless discovery and camera framing fixtures read isolated settings.
- **Maintenance accepted:** operator's update/clean/info PASS; native managers
  had0/0 failed units at closure. Explicit update captures approved live intent;
  no unattended reverse reconciliation. Cleanup preserves browser cookies/site
  storage/tokens/sessions, runtimes/models and actual recovery generations while
  clearing allowlisted disposable caches. Native655.8MiB expanded cleanup and
  prior8.15GB cleanup proof remain valid; do not rerun cleanup for confirmation.
- **Home and services:** canonical main is `~/projects/arch-blueprint`; developer
  state resides under `projects/.tools` with accepted HOME aliases. Vaultwarden
  production data is `~/projects/infrastructure/vaultwarden/data`; native move,
  same Compose identity/mount/image/health and restored backup activation PASS.
  Temporary completed-cutover backups were removed; actual recovery preserved.
- **Audio implemented/deployed/tested:** PipeWire+EasyEffects, OEM Dynamic/Balanced
  with final limiter, measured four-path KEMAR HRTF, native route descriptions,
  unknown endpoints flat. Conversation ANC stays in existing AI owners: RNNoise
  standard model, VAD off, wet65%, no added gate. Native synthetic DSP/routing,
  AI audio lifecycle and F9/F10 dispatch PASS. Operator accepted the manual
  quality/use checklist15Nov (#364); no specific codec value is claimed.
- **Drive/phone:** MYPC normal7/7 native sync and archive-before-delete/Trash
  proof accepted; timers/watchers run in AI AND default modes. Preserve seven
  remote IDs, listings, exclusions and histories; no resync/force/reset/pruning.
  Copilot G fix and actual H wireless ON/OFF PASS, restored original mode.
  Avahi/ADB discovered the existing trusted phone after a simulated stale endpoint;
  physical cross-network handover remains unproven. Do not send private messages.
- **Daily AI proof:** native post-VAD global dictation17 cases and26 units PASS,
  speech/noise rejection/focus guard/clipboard cleanup proven on private public
  fixtures. Source is deployed; no automatic listener or saved personal audio.
  Camera/IR/OCR/captions/TaskFirst/OLED have their existing native owners and
  scoped proof. Manual camera/caption/dictation acceptance CLOSED15Nov (#364).
- **OLED startup CLOSED (#397):** missing RandR EDID was repaired with validated
  current-kernel EDID, retaining the transform/identity guards. Exact deployed
  source passed native probing and subsequent natural startup; see proof below.

## Recovery facts and limits

- **Independent Google recovery CLOSED (#395,14Nov):** operator independently
  downloaded the COMPLETE12Nov kit and entered its off-device passphrase locally;
  bundled restorer exit0 and operator Restore PASS. Manifest hashes/sizes and
  SQLite integrity PASS in the new encrypted VM. A fresh native Arch
  bitwarden-cli2026.2.0 profile authenticated the recovered OLD account against
  Vaultwarden1.37.4 at the existing canonical image digest; native sync/list/get
  decrypted a real original item. Client locked and locked state read back.
  Temporary plaintext recovered login removed after success. Native Rocket TLS
  with a guest-local trusted cert verified HTTPS; API/identity/vault only loopback.
  No host vault/key/session or private GitHub login was used by the recovery chain;
  no item values/IDs/passwords/session keys logged. Private scoped evidence:
  `~/projects/maintenance/blueprint-fresh-20261114/proof/cloud-kit-inbound.json`,
  `domain4-data-restore.json`, `domain4-client-complete.json`,
  `vault-local-tls-proof.json`. Production unchanged; encrypted kit and actual
  recovered generation retained. This is independent client recovery proof,
  not fresh workstation parity or second-PC hardware acceptance.


- Five original recovery domains were accepted12Nov; this is **not** whole-project
  or fresh-device parity. Ext4 CURRENT/PREVIOUS-GREEN manifests, immutable proofs,
  rollback history and exact prior kernel archive remain preserved. Current source/
  packages changed since the old GREEN; never carry that attestation forward.
- Domain4 Google kit: native encrypted upload/readback/decrypt, SQLite checks,
  passphrase seal and COMPLETE publication PASS. The operator independently saved
  Gmail/password/eight unused Google2FA backup codes/recovery passphrase without
  disclosing them. The restorer is bundled and needs no private GitHub access.
  It is a **point-in-time snapshot**. Independent fresh client/item proof is now closed above; the kit remains
  a point-in-time snapshot, not a continuously refreshed mirror.
- Domain3 Vaultwarden automatic encrypted backups are AI-mode only; manual backup
  stays available. MYPC auto-sync is independent of that policy.
- Keep `arch-blueprint`, `vault`, `arch-credentials` separate and private. Raw age
  identity exists in private credential history. Public Blueprint publication
  requires current-tree/history privacy review and separate authorization; no key
  rotation, visibility change or history rewrite is approved.
- Legacy SSH passphrase remains unrecovered, autoload disabled. Accepted GitHub
  HTTPS works. Do not repeat credential probes or generate/rotate keys. Root/user
  rclone private configs remain distinct. Fresh replay found that host composition
  still unconditionally ran SSH setup/strict verify despite captured autoload
  being disabled. It now delegates reconstruct/verify-intent to the existing SSH
  owner, consuming captured user-enabled-units.json: disabled means native
  inactive/not-enabled proof without key/TPM probes; enabled retains strict
  setup/verify prerequisites. Active/enabled drift and failed native queries are
  refused, never silently stopped or reported GREEN. Ten isolated CLI regressions
  and Bash syntax PASS; existing guest CI includes them. Disabled autoload is not proof of enabled SSH. Keys/backups and explicit setup/reenroll are retained.
  Actual subsequent host AND fresh-VM native verify-intent PASS; source was
  published and clean at4a8f492. Do not repeat the disabled-agent proof.
- Offline package archives were incomplete; captured provider intent alone cannot
  certify offline restoration. Do not download/rebuild the whole cache for a new
  audit without a concrete reconstruction dependency.

## Remaining backlog and proof gates

- #393 P0: fresh reconstruction remains OPEN on the SAME
  `~/projects/maintenance/blueprint-fresh-20261114`64GiB qcow2/private OVMF/vTPM,
  2vCPU/4GiB, loopback SSH22293 and readonly9p source. Official Arch2026.11.01
  ISO SHA256/signature proof retained. Existing1GiB ESP/LUKS2/ext4 were resumed
  without formatting. Native base installation and source clone PASS. Original
  source2f4ff46, capture revision298d7f6 and reviewed upgradee7e3999 retain exact
  provenance in `proof/source-transition.json`/`source-upgrade-after-base.json`.
  `arch-chroot` offline mode creates a PID namespace; its children report
  container-other and TPM partial although ISO TPM is full. Native `arch-chroot -S`
  preserves the real context: TPM/root/efivars PASS, both fresh UKIs' actual content
  and PCR signatures PASS. No boot-owner guard was bypassed. Bootstrap umask077
  left `/etc` and `/var/cache/pacman`0700; native package modes0755 restored,
  operator read/sudo and native sandboxed age install PASS. Future fixture
  bootstrap uses umask022; private synthetic inputs remain0600.
  First native direct UKI boot now PASS on linux7.3.4 with real encrypted root,
  fresh SSH identity, NetworkManager and full TPM support. Fixture keyfile's
  newline issue was proven: original binary key works, trimmed input fails;
  a second terminal-usable synthetic slot was added while original stayed intact.
  Both recovery credentials PASS. Existing ISO recovery was actually exercised;
  no reformat, TPM setup/clear or new target was used.
  Real native owner enrollment PASS (only zenity input replaced by a synthetic
  fixture response; all cryptsetup/cryptenroll/PCR checks real). Activation found
  a fresh-install defect: bootctl requires LoaderInfo by default but direct UKI
  only exposes StubInfo. The owner now explicitly uses native `--variables=yes`
  for its fallback variables, including rollback;17 safety regressions PASS.
  Candidate deployed ONLY in VM, native activate/verify and token-only unseal PASS.
  BOTH native kernels now actually boot and automatically unlock: linux7.3.4
  and LTS6.18.63-2-lts, changed boot IDs, no agent password input, encrypted ext4,
  native owner verify/token-only unseal PASS and no failed units. LTS was a
  one-shot firmware choice with the primary linux boot order preserved.
  `proof/automatic-unlock.json`, `first-boot-enrollment.json`, `boot-candidate.json`
  and fixture-repair evidence retain exact scope. Original password slots0/1 and
  new TPM slot2 remain. Host boot/security were not changed. The current VM unit
  was `blueprint-fresh-iso-recovery-second-20261114.service`; it was cleanly powered
  off15Nov before the approved physical reboot. QEMU and software TPM units both
  inactive/MainPID0/Result=success; disk/private NVRAM/TPM state preserved. Resume
  ONLY that existing target using private task `resume-existing-vm.py` after the
  host returns; never recreate its TPM/firmware/disk. Exact evidence:
  `proof/clean-shutdown-before-host-reboot.json`.
  Signed vendor bootstrap PASS, chatgpt-bin26.1111.21308-1 installed with required
  package/database signatures. Fresh canonical78 links and actual SSH/PAM/logind
  login shell/update/non-executable companion PASS. Native manifest207 targets
  resolved;570.7MiB/47 matching public native archives reused, not host configs.
  First install refused a real Node conflict: temporary recovery CLI required
  Node LTS. After completed recovery/locked-client proof, only that test CLI was
  removed and native pacman switched to the manifest's Node, preserving semver.
  Unit `blueprint-native-workstation-packages-resolved` was stopped safely
  during download after the explicit operator KWallet rejection above; no ALPM
  commit occurred and cache was retained. The operator then selected preserving
  applications with the wallet subsystem disabled and package dependency-only.
  The accepted-dependencies unit above completed successfully15Nov: all207 native
  manifest targets present, full native upgrade/signature lifecycle and both UKIs'
  content/PCR/input/token-policy verification PASS. Exact readback is
  `proof/native-workstation-packages.json`. No alternative
  credential-store feature is selected. No failed
  install is treated as GREEN. Eight foreign/AUR repos cloned as operator, exact
  revisions recorded. All eight PKGBUILDs/install/launcher files were reviewed;
  three matching public AUR archives (440MiB) were verified/reused. Source
  checksum prefetch under
  `blueprint-reviewed-aur-source-prefetch` completed; all five selected source checksum
  sets now PASS and the unit completed successfully. The upstream python-dlib CUDA split
  switch is disabled for this AMD/CPU target; exact revision/one-flag change is
  recorded in `proof/python-dlib-cpu-build-intent.json` and the canonical package
  runbook. No NVIDIA/CUDA provider is part of the accepted baseline. This VM cannot
  certify physical peripherals or second-PC hardware.
- #394 P1: specific plan APPROVED15Nov; password recovery and physical native
  signing/rebuild and first normal physical signed-image boot PASS as above.
  Grouped continuation's current preflight/export now natively PASS15Nov on
  linux7.3.4-arch1-2; PK-only setup → trust-preserving enrollment → enable →
  explicit PCR rebind and actual reboot/acceptance. No all-key deletion approved.
  Actual18:56 Expert Key Management photos now establish all-key reset wording;
  inspected PK dialogs show certificate/list details without a PK-only delete
  control. The approved PK-only route is blocked on this observed UI; do not ask
  for an identical BIOS visit. A db-only import/append is not established either.
- #396 P1 — HARDWARE BLOCKED: operator confirms15Nov that no second physical
  PC is available. Do not ask for its identity/access again unless the operator
  reports new hardware. VM portability checks cannot certify a second physical
  PC; adapt host facts rather than copying Zenbook UUIDs/TPM/EDID/security state.
  This external gate blocks only physical portability acceptance, not VM work.
- #99 optional: Miracast needs an available compatible receiver; no receiver proof.
- #397 CLOSED15Nov: kernel-EDID identity fix deployed at117444c,64 focused tests,
  real native probe/runtime and subsequent natural physical startup PASS. New boot
  12933848-b8d8-4b7d-b386-29af777fb3d7, new renderer8884, exact helper/plugin and
  accepted panel/frame match, fresh request/ack and no startup errors. Previous
  session also ran >1hour with actual ~60s cadence. Exact private proof:
  `~/projects/maintenance/blueprint-secureboot-20261115/oled-natural-startup-complete.json`.

All52 historical PRs were reviewed against current main and **closed as
superseded**, with original body/history retained and explicit current-owner/
remaining-gate rationale. GitHub now reports0 open PRs. This does not certify
unperformed acceptance. All62 obsolete Issues were disposed with explicit evidence/remaining-owner
links; four active Issues remain decided and concretely blocked or pending. Boot menu selection stays deferred.

Active independent toolchain reconstruction: host interactive shell actually
resolves Codex to `projects/development/nvm/versions/node/v24.20.0/bin/codex`,
Nodev24.20.0/npm11.19.0, matching captured npm Codex0.169.0 inventory. Native
Git origin is https://github.com/nvm-sh/nvm.git. This supersedes the stale
standalone-only instruction in docs15/runbook, now repaired. Guest unit
`blueprint-recorded-user-toolchain` cloned the exact captured NVM revision and
installed Node with matching upstream checksum; complete captured global npm
inventory and Codex0.169.0 now PASS. The real fresh login shell resolves the
recorded NVM Codex path, Node/npm versions and update dispatcher correctly.
`proof/fresh-toolchain-proof.json` is read back; no host toolchain, credentials
or API/model calls were changed or used.

Reviewed debtap/Brave repack builds completed. Their first .BUILDINFO generation
exposed initial fixture local DB directory0700/version-marker0600; only those two
native-generated modes were corrected to755/644. Package entries were already
normal, private GnuPG untouched, user pacman query PASS. Existing payloads were
repackaged with native BUILDINFO/MTREE successfully under
`blueprint-native-aur-receipts`; no source redownload or runtime dependency bypass
at package install. Current approved wallet package is dependency-only, three
native subsystem flags false and no daemon in VM; proof read back to
`proof/kwallet-inactive-dependency-verified.json`.

The same guest first replayed published source95d06c8, with ancestry/provenance retained
in `proof/source-upgrade-accepted-home-intent.json`. All75 additional canonical
HOME files match:74 absent files materialized, the existing disabled-wallet file
preserved including its stricter0600 mode. No other existing file overwritten;
78 existing component links retained. Guest receipt:
`~/.local/state/arch-blueprint/home-mirror-materialization.json`. All five existing
Blueprint recipe source sets also pass native checksum verification; no new
feature or hardware capability is inferred from package availability.

Fresh replay exposed a real bootstrap-order defect: audio/fokus `apply` refused
their already-canonical CLI links without a prior deployment receipt. Their
existing owners now accept only provably canonical initial payloads; differing
operator files and unreceipted generated helpers remain protected. Rollback
preserves pre-existing canonical links.7 audio and11 fokus regressions PASS,
including fresh apply/rollback and drift refusal. Actual fresh-VM apply/verify
now PASS for both, without activating either effect; exact candidate hashes in
`proof/fresh-component-materialization.json`. No physical audio/display change.

The same fresh replay exposed that OCR/caption owners also refused byte-exact
metadata supplied by script bootstrap. They now accept matching canonical/pinned
initial assets, retain drift refusal and use their existing native lifecycle.
9 OCR asset and29 caption regressions PASS; actual fresh native OCR and caption
apply/verify PASS, including OpenCV model loading and the pinned57MB caption-model
download. Exact candidate hashes/scope in `proof/fresh-model-assets.json`.
Actual native TTY password login -> startx -> Xorg/Openbox, an Alacritty/helpme
window and fokus on/status/off PASS on this same target. Receipts:
`proof/fresh-desktop-first-proof.json`, `fresh-fokus-native-desktop.json`.
These are software proof, not new physical-peripheral acceptance.

The initial guest user build job was terminated when its SSH session ended and
logind stopped user@1000. It now resumes under system unit
`blueprint-fresh-reviewed-providers-resume` with User=asyraf/PAMName=login, keeping
its own native session. This is transient test supervision, not a product daemon.
Verified package/cache state was retained; no full reconstruction restart.
Native yay13.1.0 and CPU-only python-dlib20.0.1 now built/installed successfully.
Howdy's captured AUR recipe exposed upstream HEAD layout drift (root meson.build
removed). Native Git source fragment pinned the recorded working upstream
d3ab99382f88f043d15f15c1450ab69433892a1c; its original root Meson recipe then built
and installed howdy-git r592.d3ab993-1 successfully. No source patch, PAM activation
or face enrollment. The version-scoped replay instruction is in docs12; exact
AUR/source/candidate receipt: `proof/howdy-recorded-source-pin.json`. Remaining
five Blueprint provider recipes subsequently built/installed and native owner
`verify-packages` PASS. All8 foreign targets now installed from their reviewed
providers; `proof/fresh-reconstruction-providers.json`. Do not rebuild completed
packages for confirmation.

Fresh audio/OCR/caption native public-fixture integration all PASS (three exit0),
private X/PipeWire only; `proof/fresh-native-workflows.json`. Native Neovim startup,
all25 locked plugin commits and all10 regenerated Mason tools PASS, with an actual
editor window in Openbox; `proof/fresh-editor-generated-state.json`. Upstream
mason-lspconfig deliberately skips automatic LSP install in headless mode; the
normal desktop editor regenerated them. The earlier headless wait failed as a
test-driver limitation, not a product fix or passing proof.

Portable local DB fresh apply exposed two native PHP gaps: stock commented
examples were treated as conflicting active intent, and apply omitted iconv
although verify required it. Existing owner now preserves disabled examples,
enables each required extension once, and reports missing module names.18 focused
regressions and actual fresh owner apply/public-entrypoint verify PASS: local-only
MariaDB/NGINX, approved root login, PHP modules, phpMyAdmin HTTP and denied config
access. `proof/fresh-local-db.json` records exact candidate hash; four completed
test cutover backups removed, recovery generations untouched.

All four earlier materialization candidates exactly match published main40833b4;
the same guest fast-forwarded natively to it without discarding unknown changes.
`proof/fresh-published-source-upgrade.json`. Main CI43666733063 PASS. Current
portable DB fix above was subsequently published by native `update pc --git-only`,
exit0,78 managed links PASS, one file per commit with required attribution. Fresh user rclone
config is absent; fresh GitHub HTTPS subsequently PASSED (receipt below). Real
MYPC recovery/OAuth/bisync remains unproven. No production MYPC synchronization was started. Hardware-only
input/Howdy proof cannot be supplied by this software VM.

Private-VM Secure Boot preparation is now native: fresh guest-only sbctl keys,
all4 EFI boot/fallback files registered/signed, then both UKIs actually rebuilt
by the existing boot owner and signed by installed `/usr/lib/initcpio/post/sbctl`.
Native content/PCR verification PASS; no custom signing layer added. Private OVMF
keys enrolled with Microsoft trust. Native firmware reset activated Secure Boot;
actual signed linux7.3.4 and LTS6.18.63 boots then auto-unlocked without password
input after native current-PCR enrollment. Password recovery also actually booted
the changed-PCR system; existing password slots0/1 and original TPM token0 retained.
Recovery plan/backups: private task `proof/secureboot-vm-plan.txt`,
`OVMF-before-secureboot.fd`, `secureboot-native-rebuild.json`; current guest header/
UKIs/receipt retained in `/var/lib/arch-blueprint/fresh-proof/before-secureboot`.
This VM preparation initially left physical state untouched; the later explicitly
approved host signing step above is the current authority. Physical firmware/TPM
enrollment and reboot have not yet been performed.

That target exposed the physical transition's concrete owner gap: a second PCR
rebind rejected two receipt-owned historical tokens as foreign and carried stale
slot preference forward. Explicit `rebind-policy` now preserves known token
history, refuses unknown ownership for new enrollment, and tests the new owned
preference. Already-current policies return without password/slot allocation;
native cryptenroll no-op is validated by actual current-token unseal.23 focused
boot regressions PASS. A genuine second PCR7 transition (native authenticated
partial db append, all existing PK/KEK/db certificates preserved) reproduced two
old tokens plus their prior preferred slot. Actual native rebind and subsequent
Secure Boot automatic reboot PASS, all historical slots/tokens byte-identical.
Current VM token2/slot4, retained0/1, password slots0/1; subsequent public CLI
idempotence PASS. Exact candidate hash a00926c1 and native receipts:
`proof/secureboot-owned-history-automatic-unlock.json`,
`secureboot-two-owned-pcr-transition.json`; earlier two-kernel signed boot proof:
`secureboot-automatic-unlock.json`, `secureboot-lts-automatic-unlock.json`.
The private test certificate's signing key was destroyed; unrelated firmware trust
and immutable flags were preserved. No physical transition is claimed.

The new natural startup reproduces #397 at12:08:05. The collected native RandR
output has CRTC/transform/filter but NO EDID, while this boot's unique connected
card1-eDP-1 exposes a valid256-byte kernel EDID. Its identity/frame exactly match
the previous real native/visual panel proof. The helper now uses current read-only
kernel identity only when the RandR EDID property is absent, requiring a unique
connected exact-name DRM connector, full EDID header/block count/checksums, and
all existing RandR transform/geometry guards. Malformed published EDID is refused;
no cached/guessed identity, modeset or timeout increase.64 focused regressions and
actual captured-RandR/current-kernel replay PASS. Candidate hash62fb6988; receipt
`oled-kernel-identity-candidate.json`. The existing deploy owner also accepts exact
canonical CLI/startup links made by maintenance bootstrap and preserves them;
foreign links remain refused. Actual operator-terminal owner reconstruct/verify,
fresh native probe, ready and active-session PASS. The real desktop renderer is
active; canonical CLI/startup links preserved. Exact native proof:
private task oled-kernel-identity-native.json. Subsequent natural session
acceptance passed on new boot12933848; #397 is CLOSED with the exact proof above.

Earlier two actual BIOS photos were found locally, not missing:
`~/media/pictures/IMG_20261115_173930.jpg` and `IMG_20261115_174009.jpg`.
They show Platform Mode=Deployed, Secure Boot=Not Active, Control=Disabled and
Administrator/User BIOS passwords NOT INSTALLED. Key Management is not shown
on the photographed Disabled page; that does not prove PK-only deletion is
unavailable in every UI state. Scoped photo hashes/facts retained in the private
task `physical-bios-menu-photos.json`; original photos are not Git payload.
Operator clarified their question concerned the NixOS-style post-logo generation
menu, still deferred; BIOS Secure Boot and data recovery are separate boundaries.
Continue the approved normal-auto-unlock/changed-boot-LUKS-password design; do not
invent BIOS password intent. Do not ask for the same photos/menu facts again.

Operator rejects repeated BIOS trips/reporting per menu. Use the one-off private
task `BIOS-STEPS.md` and SAME `continue-secureboot.sh` for each Arch phase. Eight
non-mutating safety regressions and shell/Python syntax PASS; physical execution
of enrollment/rebind remains pending. Operator ran the SAME wrapper15Nov:
PRE_BIOS_NATIVE=PASS on boot12933848/linux7.3.4-arch1-2, current both UKIs/four
EFI signatures, current automatic token-only unseal and full native enrollment
export/trust PASS; firmware/LUKS unchanged. Receipt:
private task physical-secureboot-continuation.json. The first phase is read-only for
firmware/LUKS and exports/verifies the native enrollment plan before any BIOS
visit; later phases use existing sbctl/rebind owners only under the approved
observed state. Wrapper then publishes via existing update pc --git-only. It
never reboots, clears keys/TPM, deletes slots or adds a BIOS password. A missing
PK-only control is a real stop, not another identical discovery reboot.

Later actual18:56 photos in `~/media/pictures/terima-pq93wm6n/` now show Expert Key
Management with PK1/KEK3/db6/dbx445/dbt1 and Reset To Setup Mode help explicitly
deleting ALL Secure Boot key databases. Inspected PK dialogs show only the ASUS
certificate/list/owner legend, not a PK-only delete control. Exact scoped facts/
hashes: private task physical-bios-expert-photos.json. Current bootacb5a5c0 still
has SecureBoot=false/SetupMode=false and original firmware trust. This is a real
stop under the approved PK-only plan; no identical BIOS discovery visit. A db-only
append/import route is not proven by these photos or manuals for other ASUS models.
Five-variable read-only raw backup/readback and installed efivar native
export/import/reexport PASS, including newly observed dbt (76-byte payload), in
private factory-trust-readonly-20261115/manifest.json. This is NOT firmware restore
proof or authority to clear all keys. Continuation checks dbt preservation as well
as dbx and no longer directs another identical inspection.

Subsequent #393 native continuation PASS: same preserved disk/NVRAM/vTPM actually
resumed, signed guest boot4bf682f4/SecureBoot=true, clean source fast-forward
0b625e0→published4a8f492, host AND guest captured disabled SSH intent PASS. Final
Brave/Thunar/GIMP/Pavucontrol actual owned mapped window checks all PASS on private
Xvfb/Openbox; exact proof private task proof/fresh-launchers.json and
fresh-resume-and-source.json. Two earlier private test-driver failures were
corrected (Path construction/stale-socket readiness; absent xwininfo/bus-display
ordering), with5 resume and5 launcher regressions PASS. They were not product
failures or passing native proof. Do not repeat boot/packages/launcher acceptance.

Fresh native GitHub HTTPS is now COMPLETE: operator authenticated as Asyraf2003,
actual private Git read PASS at main75691c8547bd15ffb39e6b7360895f13dbb67458;
private recovery owners cloned through that login. Exact proof:
proof/fresh-github.json. No host token/profile was copied. The earlier auth-driver
false account mismatch was fixed by retaining native API exit status and stable
numeric identity;9 regressions PASS. Do not repeat GitHub login.

Operator correction16Nov: finish Issue implementation first; do not make the
operator execute repeated partial VM tests. Final simulation follows completed
installation work. No additional OAuth action is requested now.

#393 installation gap FIXED in source: host composition now delegates MYPC apply
and verify to the EXISTING scripts/setup-mypc-sync.sh. Default/no-argument apply
is compatible; verify checks8 files and their modes without Google, manager calls
or writes. Fresh startup is installed; reapply is unchanged when already matching.
Tokens, accepted listings/history and native scheduler intent remain untouched.
Six real temporary-HOME regressions PASS, including actual composition delegation,
fresh/repeated installation, read-only drift detection, mode repair and foreign
link preservation;19 real-rclone sync regressions,4 mode policy and10 SSH
regressions also PASS. GitHub MYPC CI43776398071 PASS, including the new
installation tests. Current host's read-only MYPC file verify
PASS; this does not deploy the change to the VM or certify authenticated cloud use.
No new installer/daemon/provider or production OAuth feature was introduced.

The latest actual VM attempt proved GUEST_MYPC_SCHEDULER=HELD with0 present/3
absent units, then OAuth failed before cloud proof. Operator confirmed opening
only localhost:53682, rather than the complete /auth?state=... link. Do not repeat
scheduler/boot/launcher/GitHub acceptance. For a later consolidated simulation,
use a fresh complete OAuth URL; no old token/profile substitution. The historical
root/user archive Vault Note selectors remain empty and are not MYPC prerequisites.
The native OAuth/cloud fixture and actual personal-data restore remain PENDING;
#393 is OPEN, not whole-workstation GREEN.

Published implementation:1ba86eb installer,7ca80e4 host composition,ed9a583
installation tests,a406b92 CI,ee17d59/ca320ce docs. Every commit changes ONE file,
authored by the connected Asyraf account with Enliani co-author. Native shell
Git DNS is restricted; the supported GitHub connector published each sequential
fast-forward and exact matching Git objects were imported locally. No remote-only
branch divergence, force push or operator terminal action was needed.

NEXT VALID STEP: retain #393's actual consolidated acceptance gates and #394's firmware
blocker, #396's unavailable PC2 and #99's unavailable optional receiver. Do not
turn missing hardware into software PASS or ask again for known-unavailable gear.
A consolidated fresh reconstruction test is deferred by operator until the
implementation is ready. Physical firmware changes remain separately gated.
Native OLED startup is CLOSED; do not test it again. First signed
physical boot is verified/accepted; do not repeat it. Approval already received;
do not re-ask it. Continue the
remaining #393 consolidated reconstruction acceptance on the SAME target,
when implementation is ready. All207
native targets,8 foreign targets,5 Blueprint recipes and the native software
workflows above passed. Preserve hardware/private acceptance gaps; do not close
#393 as whole-workstation GREEN from software-only proof. KWallet scope is
resolved: dependency-only, feature disabled, accepted sibling apps preserved. AUR
and Blueprint source prefetch completed successfully. Both kernel UKI/TPM boots,
independent recovery #395 and manual acceptance #364 remain closed. No physical
reboot is needed. Physical boot/security/partition changes remain specifically
gated. Fresh workstation parity, physical Secure Boot and second-PC proof remain
open; the whole project is NOT GREEN.

Maintenance npm-inventory failure fix is deployed at ec1efa3: failure list now
exists before provider calls, preserves prior toolchains and continues independent
unit capture. New regression49ee263 and all11 maintenance cases PASS.

Latest native guest CI43651986888 atbf60c3f PASS, including operator regressions,
17 boot reconstruction safety fixtures and real tmpfs/PAM/UID/nft integration.
Older validation below is scoped evidence, not a competing active checkpoint.

Recent relevant validation:13 VPN,8 shortcut,4 Domain4,11 maintenance,4 native
entry,22 CLI,13 recovery-generation cases PASS; package/provider coverage PASS;
changed Markdown relative links and diff whitespace PASS. Proof is scoped to
these behaviors. Latest Ephemeral guest CI43580739367 at2f4ff46 PASS; package-exclusion and Wi-Fi
CI43579612766/43579610413 PASS. Update PC CI43579607039 PASS (maintenance and
native Copilot routing); obsolete canceled predecessors are not passing proof. Full independent reconstruction
remains NOT_PROVEN.

Temporary work files may be removed after successful verification. Preserve
unfinished-cutover rollback and actual recovery generations. The operator's previously dirty EasyEffects and bashrc changes were captured and
published by the authorized automatic update request; they were not discarded.
Source was clean at the completed native readback. Do not automatically attest
this changed generation GREEN. Host recovery CURRENT
0271476b is non-GREEN; PREVIOUS-GREEN13285a4e remains intact.

Detailed earlier evidence/identities are retained in Git history at
[the pre-closure handoff](https://github.com/Asyraf2003/arch-blueprint/blob/0ca1a976e3ce845b1f829527b202e8456c1d391c/CURRENT_STATE.md).
That record is historical evidence, not an alternate scheduler. Current doctrine,
operator intent and this checkpoint supersede its old pending/next-step prose.
