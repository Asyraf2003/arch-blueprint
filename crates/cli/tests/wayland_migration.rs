use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Mutex;

use blueprint_adapters::native::daemons::materialize_wayland_configs;
use blueprint_adapters::native::display::parse_wlr_randr_json;
use blueprint_adapters::native::labwc::parse_labwc_keybinds;
use blueprint_adapters::native::posix::parse_systemd_graphical_env;
use blueprint_adapters::native::daemons::run_session_command;
use blueprint_domain::display::{
    detect_layout, gammastep_config, next_rotation_transform, oled_is_neutral,
    oled_validate_baseline, parse_layar_args, LayarAction, OledPanel, OledView,
};
use blueprint_domain::helpme::{build_shortcuts, ShortcutGroup};
use blueprint_domain::DomainId;

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
}

#[test]
fn labwc_rc_xml_defines_clean_wayland_shortcuts_in_helpme() {
    let repo = repo_root();
    let wl_xml = fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    let wl_entries = build_shortcuts(&parse_labwc_keybinds(&wl_xml), true, "/home/asyraf");

    let wl_map: BTreeMap<(String, String), String> = wl_entries
        .iter()
        .map(|e| {
            (
                (e.group.heading().to_string(), e.key.clone()),
                e.label.clone(),
            )
        })
        .collect();

    // Dynamic Windows 11-style Super+Arrow tiling replaces static Super+Shift+Arrow.
    for key in ["Super + ←", "Super + →", "Super + ↑", "Super + ↓"] {
        let label = wl_map
            .get(&("SUPER".to_string(), key.to_string()))
            .unwrap_or_else(|| panic!("missing dynamic snap shortcut: {key}"));
        assert!(label.contains("(dinamis)"), "expected dynamic label for {key}, got `{label}`");
    }
    for removed in [
        "Super + Shift + ←",
        "Super + Shift + →",
        "Super + Shift + ↑",
        "Super + Shift + ↓",
    ] {
        assert!(
            !wl_map.contains_key(&("SUPER + SHIFT".to_string(), removed.to_string())),
            "Super+Shift+Arrow must stay removed: {removed}"
        );
    }

    assert_eq!(
        wl_map.get(&("SUPER".to_string(), "Super + P".to_string())).map(String::as_str),
        Some("Putar layar 90°")
    );
    assert_eq!(
        wl_map.get(&("SUPER".to_string(), "Super + E".to_string())).map(String::as_str),
        Some("Maia (file manager)")
    );
    assert_eq!(
        wl_map.get(&("SUPER".to_string(), "Super + W".to_string())).map(String::as_str),
        Some("ZapFast")
    );
    assert_eq!(
        wl_map.get(&("SUPER".to_string(), "Super + F".to_string())).map(String::as_str),
        Some("Firefox")
    );
    assert_eq!(
        blueprint_domain::security::ProtectedApp::parse("firefox"),
        Some(blueprint_domain::security::ProtectedApp::Firefox)
    );
    assert_eq!(
        blueprint_domain::security::ProtectedApp::Firefox.lifecycle_scope(),
        "firefox"
    );

    // Confirm UM3406 physical key discipline: absent XF86 media keys must never leak.
    for entry in &wl_entries {
        assert!(
            !entry.key.contains("XF86") && !entry.key.contains("Mod3") && !entry.key.contains("Mod5"),
            "raw X11/XKB modifier leaked into helpme: {}",
            entry.key
        );
    }

    // Confirm all 10 UM3406 function keys and 15 Copilot chords + standalone Copilot exist.
    let fn_keys: Vec<&str> = wl_entries
        .iter()
        .filter(|e| e.group == ShortcutGroup::FunctionKeys)
        .map(|e| e.key.as_str())
        .collect();
    assert_eq!(
        fn_keys,
        vec!["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F12"]
    );
    let copilot_count = wl_entries
        .iter()
        .filter(|e| e.group == ShortcutGroup::Copilot)
        .count();
    assert_eq!(copilot_count, 16); // standalone Copilot + 13 letter chords + Copilot + Ctrl + C + Copilot + Ctrl + W
    assert!(
        !wl_entries
            .iter()
            .any(|e| e.group == ShortcutGroup::Copilot && e.key == "Copilot + K"),
        "Copilot + K must be removed from helpme now that F4 cycles ×/1/2/3/auto"
    );
    assert!(wl_entries.iter().any(|e| {
        e.group == ShortcutGroup::FunctionKeys
            && e.key == "F4"
            && e.label == "Atur lampu keyboard (× / 1–3 / auto)"
    }));
    assert!(wl_entries.iter().any(|e| {
        e.group == ShortcutGroup::Copilot
            && e.key == "Copilot + Ctrl + C"
            && e.label == "Bagi layar (Camera AI)"
    }));
    assert!(wl_entries.iter().any(|e| {
        e.group == ShortcutGroup::Copilot
            && e.key == "Copilot + D"
            && e.label == "Dikte suara AI"
    }));
    assert!(wl_entries.iter().any(|e| {
        e.group == ShortcutGroup::FunctionKeys
            && e.key == "F12"
            && e.label == "Mode HDR (SDR / auto / HDR)"
    }));
    assert!(
        !wl_entries
            .iter()
            .any(|e| e.group == ShortcutGroup::Super && e.key == "Super + H"),
        "Super + H must be removed from helpme now that F12 controls HDR"
    );
    assert!(wl_entries.iter().any(|e| {
        e.group == ShortcutGroup::Copilot
            && e.key == "Copilot + Ctrl + W"
            && e.label == "Live wallpaper"
    }));
}

#[test]
fn parse_wlr_randr_json_detects_all_four_layar_modes() {
    let laptop_json = r#"[
      {
        "name": "eDP-1",
        "enabled": true,
        "position": {"x": 0, "y": 0},
        "modes": [{"width": 1920, "height": 1200, "refresh": 60.0, "preferred": true, "current": true}]
      },
      {
        "name": "HDMI-A-1",
        "enabled": false,
        "position": {"x": 0, "y": 0},
        "modes": [{"width": 1920, "height": 1080, "refresh": 60.0, "preferred": true, "current": false}]
      }
    ]"#;
    let outs = parse_wlr_randr_json(laptop_json);
    assert_eq!(outs.len(), 2);
    assert_eq!(detect_layout(&outs[0], Some(&outs[1])), "laptop");

    let extend_json = r#"[
      {
        "name": "eDP-1",
        "enabled": true,
        "position": {"x": 0, "y": 0},
        "modes": [{"width": 1920, "height": 1200, "preferred": true, "current": true}]
      },
      {
        "name": "HDMI-A-1",
        "enabled": true,
        "position": {"x": 1920, "y": 0},
        "modes": [{"width": 1920, "height": 1080, "preferred": true, "current": true}]
      }
    ]"#;
    let outs = parse_wlr_randr_json(extend_json);
    assert_eq!(detect_layout(&outs[0], Some(&outs[1])), "perluas");

    let dup_json = r#"[
      {
        "name": "eDP-1",
        "enabled": true,
        "position": {"x": 0, "y": 0},
        "modes": [{"width": 1920, "height": 1080, "preferred": false, "current": true}]
      },
      {
        "name": "HDMI-A-1",
        "enabled": true,
        "position": {"x": 0, "y": 0},
        "modes": [{"width": 1920, "height": 1080, "preferred": true, "current": true}]
      }
    ]"#;
    let outs = parse_wlr_randr_json(dup_json);
    assert_eq!(detect_layout(&outs[0], Some(&outs[1])), "duplikat");

    let ext_only_json = r#"[
      {
        "name": "eDP-1",
        "enabled": false,
        "position": {"x": 0, "y": 0},
        "modes": [{"width": 1920, "height": 1200, "preferred": true, "current": false}]
      },
      {
        "name": "HDMI-A-1",
        "enabled": true,
        "position": {"x": 0, "y": 0},
        "modes": [{"width": 1920, "height": 1080, "preferred": true, "current": true}]
      }
    ]"#;
    let outs = parse_wlr_randr_json(ext_only_json);
    assert_eq!(detect_layout(&outs[0], Some(&outs[1])), "eksternal");
}

#[test]
fn layar_hdr_parsing_and_gammastep_config_contracts() {
    use blueprint_domain::display::HdrAction;
    assert_eq!(
        parse_layar_args(&["hdr".into()]).unwrap(),
        LayarAction::Hdr(HdrAction::Status)
    );
    assert_eq!(
        parse_layar_args(&["hdr".into(), "on".into()]).unwrap(),
        LayarAction::Hdr(HdrAction::On)
    );
    assert_eq!(
        parse_layar_args(&["hdr".into(), "off".into()]).unwrap(),
        LayarAction::Hdr(HdrAction::Off)
    );
    assert_eq!(
        parse_layar_args(&["hdr".into(), "auto".into()]).unwrap(),
        LayarAction::Hdr(HdrAction::Auto)
    );
    assert!(parse_layar_args(&["hdr".into(), "invalid".into()]).is_err());
    assert_eq!(
        parse_layar_args(&["rotate".into()]).unwrap(),
        LayarAction::Rotate
    );
    assert_eq!(
        parse_layar_args(&["putar".into()]).unwrap(),
        LayarAction::Rotate
    );
    assert_eq!(next_rotation_transform("normal").0, "90");
    assert_eq!(next_rotation_transform("90").0, "180");
    assert_eq!(next_rotation_transform("180").0, "270");
    assert_eq!(next_rotation_transform("270").0, "normal");

    let gs_on = gammastep_config("on");
    assert!(gs_on.contains("temp-day=4500"));
    assert!(gs_on.contains("temp-night=4500"));
    assert!(gs_on.contains("adjustment-method=wayland"));
    assert!(gs_on.contains("dawn-time=05:00"));
    assert!(gs_on.contains("dusk-time=19:00"));

    let gs_auto = gammastep_config("auto");
    assert!(gs_auto.contains("temp-day=6500"));
    assert!(gs_auto.contains("temp-night=4500"));
}

#[test]
fn parse_systemd_graphical_env_reads_wayland_and_x11() {
    let raw = "HOME=/home/asyraf\nWAYLAND_DISPLAY=wayland-0\nDISPLAY=:0\nXAUTHORITY=/tmp/xa\n";
    let (wd, disp, xa) = parse_systemd_graphical_env(raw);
    assert_eq!(wd.as_deref(), Some("wayland-0"));
    assert_eq!(disp.as_deref(), Some(":0"));
    assert_eq!(xa.as_deref(), Some("/tmp/xa"));
}

#[test]
fn wayland_config_materialization_defaults_to_wayland() {
    let _guard = ENV_LOCK.lock().unwrap();
    let repo = repo_root();
    let tmp = std::env::temp_dir().join(format!(
        "bp-wayland-mat-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp);
    let cfg = tmp.join(".config");
    fs::create_dir_all(&cfg).unwrap();

    let prev_home = std::env::var_os("HOME");
    let prev_xdg = std::env::var_os("XDG_CONFIG_HOME");
    std::env::set_var("HOME", &tmp);
    std::env::set_var("XDG_CONFIG_HOME", &cfg);

    let result = || {
        let summary = materialize_wayland_configs(&repo).unwrap();
        assert!(summary.contains("WAYLAND_CONFIGS=APPLIED"));
        assert!(summary.contains("DEFAULT_BACKEND=wayland"));

        // Verify all Wayland files materialized with correct permissions.
        assert!(cfg.join("labwc/rc.xml").is_file());
        assert!(cfg.join("labwc/environment").is_file());
        assert!(cfg.join("labwc/themerc-override").is_file());
        assert!(cfg.join("xkb/rules/evdev").is_file());
        assert!(cfg.join("xkb/symbols/zenbook").is_file());
        assert!(cfg.join("xdg-desktop-portal/labwc-portals.conf").is_file());
        assert!(cfg.join("chromium-flags.conf").is_file());
        assert!(cfg.join("brave-flags.conf").is_file());
        assert!(cfg.join("mpv/mpv.conf").is_file());

        let autostart_mode = fs::metadata(cfg.join("labwc/autostart"))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(autostart_mode & 0o111, 0, "labwc/autostart must be executable");
        let shutdown_mode = fs::metadata(cfg.join("labwc/shutdown"))
            .unwrap()
            .permissions()
            .mode();
        assert_ne!(shutdown_mode & 0o111, 0, "labwc/shutdown must be executable");

        let backend = |name: &str| run_session_command(&["backend".into(), name.into()], None);
        assert_eq!(backend("wayland").unwrap(), "SESSION_DEFAULT=wayland\n");
        assert!(backend("x11").is_err());
        assert!(backend("invalid").is_err());
    };

    let outcome = std::panic::catch_unwind(result);
    if let Some(v) = prev_home {
        std::env::set_var("HOME", v);
    } else {
        std::env::remove_var("HOME");
    }
    if let Some(v) = prev_xdg {
        std::env::set_var("XDG_CONFIG_HOME", v);
    } else {
        std::env::remove_var("XDG_CONFIG_HOME");
    }
    let _ = fs::remove_dir_all(&tmp);
    outcome.unwrap();
}

#[test]
fn labwc_package_and_domain_contracts_are_consistent() {
    let repo = repo_root();
    let pkgbuild = fs::read_to_string(
        repo.join("desired/host/zenbook/wayland/labwc-package/PKGBUILD"),
    )
    .unwrap();
    assert!(pkgbuild.contains("pkgname=labwc-blueprint"));
    assert!(pkgbuild.contains("provides=(\"labwc=${pkgver}\")"));
    assert!(pkgbuild.contains("0001-blueprint-zenbook-ctl-and-gestures.patch"));

    let install_sh = fs::read_to_string(
        repo.join("desired/host/zenbook/wayland/labwc-package/labwc-blueprint.install"),
    )
    .unwrap();
    assert!(install_sh.contains("cap_sys_nice=ep /usr/bin/labwc"));

    let xkb_sym =
        fs::read_to_string(repo.join("desired/host/zenbook/wayland/xkb/symbols/zenbook")).unwrap();
    assert!(xkb_sym.contains("modifier_map Mod3 { <FK23> }"));
    assert!(xkb_sym.contains("ISO_Level3_Shift"));
    assert!(xkb_sym.contains("modifier_map Mod5 { <RALT> }"));

    assert_eq!(
        DomainId::parse("wayland-session-start"),
        Some(DomainId::Display)
    );
    assert_eq!(DomainId::parse("openbox-session-start"), None);
}

#[test]
fn wayland_oled_snapshot_passes_neutral_baseline_and_osd_contracts() {
    let view = OledView {
        active: vec!["eDP-1".into()],
        frame: [1920, 1200],
        panel: OledPanel {
            name: "eDP-1".into(),
            crtc: 0,
            edid_sha256: "deadbeef".into(),
            geometry: [1920, 1200, 0, 0],
            orientation: "normal".into(),
            panning: false,
            filter: String::new(),
            matrix: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
        },
    };
    assert!(oled_is_neutral(&view));
    assert!(oled_validate_baseline(&view).is_ok());

    let mut non_neutral = view.clone();
    non_neutral.panel.filter = "bilinear".into();
    assert!(!oled_is_neutral(&non_neutral));
    assert!(oled_validate_baseline(&non_neutral).is_err());

    let repo = repo_root();
    let wl_xml = fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    assert!(wl_xml.contains("<icon>breeze-dark</icon>"));
    assert!(wl_xml.contains("<fallbackAppIcon>application-x-executable</fallbackAppIcon>"));
    assert!(wl_xml.contains(r#"<windowSwitcher preview="yes" outlines="yes" unshade="yes">"#));
    assert!(wl_xml.contains(r#"<field content="title" width="58%" />"#));

    let themerc = fs::read_to_string(
        repo.join("desired/host/zenbook/wayland/labwc/themerc-override"),
    )
    .unwrap();
    assert!(themerc.contains("osd.window-switcher.style-classic.width: 380"));
    assert!(themerc.contains("osd.window-switcher.preview.border.width: 2"));
    assert!(themerc.contains("osd.window-switcher.preview.border.color: #ffffff,#000000"));

    let patch = fs::read_to_string(
        repo.join("desired/host/zenbook/wayland/labwc-package/0001-blueprint-zenbook-ctl-and-gestures.patch"),
    )
    .unwrap();
    assert!(patch.contains("CAIRO_OPERATOR_CLEAR"));
    assert!(patch.contains("cairo_rectangle"));
    assert!(patch.contains("try_place_blueprint_smart"));
    assert!(patch.contains("bool show_workspace = false;"));
    assert!(patch.contains("lab_wlr_scene_output_damage_whole"));
    assert!(patch.contains("direct_scanout"));
    assert!(patch.contains("Restack changed: keep the fokus dim rect"));
    // Zero-modeset HDR/SDR CTM grayscale + KWin-ported HDR10 calibration + atomic rollback hardening.
    assert!(patch.contains("create_gray_transform"));
    assert!(patch.contains("blueprint_ctl_fill_hdr_image_description"));
    assert!(patch.contains("bp_ensure_kwin_hdr_transforms"));
    assert!(patch.contains("bp_interpolate_gamut"));
    assert!(patch.contains("bp_ensure_edid_hdr_profile"));
    assert!(patch.contains("WLR_COLOR_TRANSFER_FUNCTION_GAMMA22"));
    assert!(patch.contains("WLR_COLOR_TRANSFER_FUNCTION_ST2084_PQ"));
    assert!(patch.contains("wlr_color_transform_init_pipeline"));
    assert!(patch.contains("combined_color_transform"));
    assert!(patch.contains("state->allow_reconfiguration = true;"));
    assert!(patch.contains("blueprint_ctl_on_output_commit_failed"));
    assert!(patch.contains(r#"\"committed_ctm\""#));
    assert!(patch.contains(r#"\"commit_failed\""#));
    assert!(patch.contains(r#"\"sdr_nits\""#));
    assert!(patch.contains(r#"\"hdr_inv_matrix\""#));
    assert!(
        !patch.contains("hdr_paused_for_ctm"),
        "ctm gray/identity must never pause/resume HDR or trigger DRM modesets (causes eDP blink)"
    );
    let ctm_start = patch
        .find(r#"if (!strcmp(cmd, "ctm status")"#)
        .expect("ctm handler block must exist");
    let hdr_start = patch
        .find(r#"if (!strcmp(cmd, "hdr status")"#)
        .expect("hdr handler block must exist");
    let ctm_block = &patch[ctm_start..hdr_start];
    for forbidden in [
        "hdr_transition_pending",
        "output_enable_hdr",
        "output_state_setup_hdr",
        "output_state_commit",
        "allow_reconfiguration",
    ] {
        assert!(
            !ctm_block.contains(forbidden),
            "ctm handler must remain zero-modeset (found `{forbidden}`)"
        );
    }

    let pkgbuild = fs::read_to_string(
        repo.join("desired/host/zenbook/wayland/labwc-package/PKGBUILD"),
    )
    .unwrap();
    assert!(pkgbuild.contains("pkgrel=18"));
    let zapfast_patch = fs::read_to_string(
        repo.join("desired/host/zenbook/zapfast-package/0001-blueprint-vc-swap-view.patch"),
    )
    .unwrap();
    assert!(zapfast_patch.contains("toggle_call_view_swapped"));
    let patch_sha = blueprint_adapters::native::posix::sha256_hex(patch.as_bytes());
    assert!(
        pkgbuild.contains(&patch_sha),
        "PKGBUILD sha256sums must match 0001-blueprint-zenbook-ctl-and-gestures.patch ({patch_sha})"
    );
    // Zero-blink HDR10 10-bit container + smart screen-aware film/game auto-HDR + OLED burn-in idle guard.
    assert!(patch.contains("WP_COLOR_MANAGER_V1_TRANSFER_FUNCTION_ST2084_PQ"));
    assert!(patch.contains("vcn_busy_percent"));
    assert!(patch.contains("bp_read_vcn_busy_percent"));
    assert!(patch.contains("gpu_busy_percent"));
    assert!(patch.contains("bp_read_gpu_busy_percent"));
    assert!(patch.contains("bp_apply_hdr_visual_state"));
    assert!(patch.contains("bp_effective_hdr_params"));
    assert!(patch.contains("bp_read_backlight_fraction"));
    assert!(patch.contains("hdr sync-backlight"));
    assert!(patch.contains(r#"\"backlight_pct\""#));
    assert!(patch.contains("panel_detect_media_or_game_view"));
    assert!(patch.contains("OLED_ON_IDLE_DIM_MS"));
    assert!(patch.contains("blueprint_ctl_notify_activity"));
    assert!(patch.contains("blueprint_ctl_set_idle_inhibited"));
    assert!(patch.contains("blueprint_ctl_on_session_lock"));
    assert!(patch.contains(r#"\"hdr_signal\""#));
    assert!(patch.contains(r#"\"oled_dimmed\""#));
    assert!(patch.contains("bp_is_platform_profile_quiet"));
    assert!(patch.contains("bp_is_mpvpaper_running"));
    assert!(patch.contains("session_lock_manager->locked"));
    assert!(patch.contains("panel_has_visible_hdr_video"));
    assert!(patch.contains("blueprint_ctl_check_auto_hdr"));
    assert!(patch.contains("BP_HDR_FORMATS_10BIT"));
    let rc_xml = fs::read_to_string(
        repo.join("desired/host/zenbook/wayland/labwc/rc.xml"),
    )
    .unwrap();
    assert!(rc_xml.contains("<hdr>yes</hdr>"));
    assert!(rc_xml.contains(r#"<keybind key="XF86Launch1">"#));
    assert!(!rc_xml.contains(r#"<keybind key="W-h">"#));
    assert!(!rc_xml.contains(r#"<keybind key="F12">"#));
    assert!(rc_xml.contains("~/bin/zenbook-shortcut hdr"));
    let mpv_conf = fs::read_to_string(
        repo.join("desired/host/zenbook/wayland/mpv/mpv.conf"),
    )
    .unwrap();
    assert!(mpv_conf.contains("target-colorspace-hint=yes"));
    assert!(mpv_conf.contains("target-colorspace-hint-mode=source"));

    let wl_lock = fs::read_to_string(
        repo.join("crates/adapters/src/native/wayland_lock.rs"),
    )
    .unwrap();
    assert!(wl_lock.contains("JetBrainsMonoNL Nerd Font Mono 10"));
}

#[test]
fn always_standby_shortcut_and_bat_parsing_work() {
    use blueprint_domain::ai::shortcut_label;
    use blueprint_domain::power::{parse_bat_args, BatAction, StandbyAction};

    assert_eq!(
        parse_bat_args(&["standby".into()]).unwrap(),
        vec![BatAction::Standby(StandbyAction::Status)]
    );
    assert_eq!(
        parse_bat_args(&["standby".into(), "on".into()]).unwrap(),
        vec![BatAction::Standby(StandbyAction::On)]
    );
    assert_eq!(
        parse_bat_args(&["standby".into(), "off".into()]).unwrap(),
        vec![BatAction::Standby(StandbyAction::Off)]
    );
    assert_eq!(
        parse_bat_args(&["standby".into(), "toggle".into()]).unwrap(),
        vec![BatAction::Standby(StandbyAction::Toggle)]
    );
    assert!(parse_bat_args(&["standby".into(), "invalid".into()]).is_err());
    assert_eq!(shortcut_label("standby"), Some("Always Standby"));

    let repo = repo_root();
    let wl_xml = fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    assert!(wl_xml.contains(r#"<keybind key="W-S-r">"#));
    assert!(wl_xml.contains("~/bin/zenbook-shortcut standby"));

    let entries = build_shortcuts(&parse_labwc_keybinds(&wl_xml), true, "/home/asyraf");
    assert!(entries.iter().any(|e| {
        e.group == ShortcutGroup::SuperShift
            && e.key == "Super + Shift + R"
            && e.label == "Always Standby (cegah tidur)"
    }));

    let units = fs::read_to_string(
        repo.join("desired/host/zenbook/maintenance/system-enabled-units.json"),
    )
    .unwrap();
    assert!(!units.contains("remote-awake-persistent.service"));
}

#[test]
fn global_gtk_preserves_system_font_while_dikte_and_cast_isolate_oled_theme() {
    let repo = repo_root();
    let gtk3_ini =
        fs::read_to_string(repo.join("desired/host/zenbook/desktop/gtk-3.0/settings.ini")).unwrap();
    let gtk4_ini =
        fs::read_to_string(repo.join("desired/host/zenbook/desktop/gtk-4.0/settings.ini")).unwrap();
    assert!(!gtk3_ini.contains("gtk-font-name"));
    assert!(!gtk4_ini.contains("gtk-font-name"));
    assert!(!repo.join("desired/host/zenbook/desktop/gtk-3.0/gtk.css").exists());
    assert!(!repo.join("desired/host/zenbook/desktop/gtk-4.0/gtk.css").exists());

    let cast_ini = fs::read_to_string(
        repo.join("desired/host/zenbook/desktop/cast/gtk-4.0/settings.ini"),
    )
    .unwrap();
    let cast_css =
        fs::read_to_string(repo.join("desired/host/zenbook/desktop/cast/gtk-4.0/gtk.css")).unwrap();
    assert!(cast_ini.contains("JetBrainsMonoNL Nerd Font Mono 10"));
    assert!(cast_css.contains("background-color: #000000"));

    let captions_src =
        fs::read_to_string(repo.join("crates/adapters/src/native/captions.rs")).unwrap();
    assert!(captions_src.contains("DIKTE_OLED_CSS"));
    assert!(captions_src.contains("gtk_style_context_add_provider_for_screen"));
}

#[test]
fn floating_pip_rules_and_selective_parent_frame_pacing_contracts() {
    let repo = repo_root();
    let wl_xml = fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    for title in [
        r#"<windowRule title="Picture in picture">"#,
        r#"<windowRule title="Picture-in-Picture">"#,
        r#"<windowRule title="Gambar dalam gambar">"#,
    ] {
        assert!(
            wl_xml.contains(title),
            "missing exact floating PiP windowRule in rc.xml: {title}"
        );
    }
    assert!(wl_xml.contains(r#"<action name="ToggleOmnipresent" />"#));
    assert!(wl_xml.contains(r#"<action name="ToggleAlwaysOnTop" />"#));
    // Never use wildcard *Picture* in rc.xml that could falsely match normal browser tabs.
    assert!(!wl_xml.contains(r#"title="*Picture"#));

    let patch = fs::read_to_string(
        repo.join("desired/host/zenbook/wayland/labwc-package/0001-blueprint-zenbook-ctl-and-gestures.patch"),
    )
    .unwrap();
    for sym in [
        "blueprint_ctl_maybe_promote_pip",
        "view_has_floating_pip_dna",
        "PIP_MAX_BOUND_W",
        "PIP_MAX_BOUND_H",
        "view_has_same_pid_sibling",
        "view_matches_sibling_browser_tab_prefix",
        "is_regular_browser_tab_title",
        "view_is_active_floating_pip",
        "view_is_hidden_pip_parent",
        "blueprint_ctl_after_frame_done",
        "blueprint_ctl_on_hidden_view_commit",
        "blueprint_ctl_kick_pip_parents",
    ] {
        assert!(
            patch.contains(sym),
            "missing floating PiP symbol `{sym}` in labwc-blueprint patch"
        );
    }

    // Qt6 applications (e.g. Telegram Desktop) must route native file pickers through xdg-desktop-portal.
    let env_conf =
        fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/environment")).unwrap();
    assert!(
        env_conf.contains("QT_QPA_PLATFORMTHEME=xdgdesktopportal"),
        "labwc/environment must set QT_QPA_PLATFORMTHEME=xdgdesktopportal"
    );
    let autostart =
        fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/autostart")).unwrap();
    assert!(
        autostart.contains("QT_QPA_PLATFORMTHEME"),
        "labwc/autostart must propagate QT_QPA_PLATFORMTHEME to systemd/D-Bus"
    );

    // Keep browser flags focused: do not generalize global occlusion suppression across all windows.
    for flag_file in ["brave-flags.conf", "chromium-flags.conf"] {
        let flags = fs::read_to_string(
            repo.join("desired/host/zenbook/wayland/flags").join(flag_file),
        )
        .unwrap();
        assert!(
            !flags.contains("--disable-backgrounding-occluded-windows"),
            "{flag_file} must not globally disable occlusion throttling for normal windows"
        );
    }
}

#[test]
fn guest_login_uses_its_own_wayland_desktop() {
    let guest = repo_root().join("desired/host/zenbook/guest");
    let profile = fs::read_to_string(guest.join("bash_profile")).unwrap();
    assert!(profile.contains("exec /usr/bin/labwc"));
    assert!(profile.contains("/usr/local/bin/blueprint wp on"));
    assert!(!profile.contains("startx") && !profile.contains("wayland-session-start"));

    let xml = fs::read_to_string(guest.join("labwc/rc.xml")).unwrap();
    assert!(xml.contains("key=\"W-S-x\"") && xml.contains("name=\"Exit\""));
    assert!(xml.contains("<naturalScroll>yes</naturalScroll>"));
    for private in ["copilot-mode-watch", "drive-sync", "zenbook-camera", "vaultwarden"] {
        assert!(!profile.contains(private) && !xml.contains(private));
    }
}

#[test]
fn gtav_force_close_uses_dedicated_super_shift_g_and_keeps_alt_f4_natural() {
    let owner_rc = fs::read_to_string(repo_root().join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    let guest_rc = fs::read_to_string(repo_root().join("desired/host/zenbook/guest/labwc/rc.xml")).unwrap();

    for (label, xml) in [("owner", &owner_rc), ("guest", &guest_rc)] {
        assert!(
            !xml.contains("--if-unfocused"),
            "{label} rc.xml must not keep racy close-gtav --if-unfocused hook"
        );
        let af4_start = xml
            .find("<keybind key=\"A-F4\">")
            .unwrap_or_else(|| panic!("{label} rc.xml must define natural A-F4 keybind without overrideInhibition"));
        let af4_end = af4_start
            + xml[af4_start..]
                .find("</keybind>")
                .expect("A-F4 keybind must close");
        let af4_block = &xml[af4_start..af4_end];
        assert!(
            af4_block.contains("<action name=\"Close\" />")
                && !af4_block.contains("close-gtav")
                && !af4_block.contains("name=\"If\""),
            "{label} A-F4 must stay plain Close: {af4_block}"
        );

        let wsg_start = xml
            .find("<keybind key=\"W-S-g\" overrideInhibition=\"yes\">")
            .unwrap_or_else(|| panic!("{label} rc.xml must bind Super+Shift+G with overrideInhibition"));
        let wsg_end = wsg_start
            + xml[wsg_start..]
                .find("</keybind>")
                .expect("W-S-g keybind must close");
        let wsg_block = &xml[wsg_start..wsg_end];
        assert!(
            wsg_block.contains("zenbook-shortcut close-gtav"),
            "{label} W-S-g must invoke zenbook-shortcut close-gtav: {wsg_block}"
        );
    }
}

#[test]
fn hdr_native_zero_modeset_grayscale_math_matches_libwlroots() {
    use std::ffi::c_void;
    use blueprint_adapters::native::posix::DlLib;

    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct CieXy {
        x: f32,
        y: f32,
    }
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Primaries {
        red: CieXy,
        green: CieXy,
        blue: CieXy,
        white: CieXy,
    }

    let Ok(lib) = DlLib::open("libwlroots-0.20.so") else {
        // Non-Arch CI environments without wlroots installed skip the live FFI check.
        return;
    };

    type FnInitMatrix = unsafe extern "C" fn(*const f32) -> *mut c_void;
    type FnInitInvEotf = unsafe extern "C" fn(u32) -> *mut c_void;
    type FnInitPipeline = unsafe extern "C" fn(*const *mut c_void, usize) -> *mut c_void;
    type FnEval = unsafe extern "C" fn(*mut c_void, *mut f32, *const f32);
    type FnUnref = unsafe extern "C" fn(*mut c_void);
    type FnPrimariesNamed = unsafe extern "C" fn(*mut Primaries, u32);
    type FnPrimariesMatrix = unsafe extern "C" fn(*const Primaries, *const Primaries, *mut f32);

    const PRIMARIES_SRGB: u32 = 1 << 0;
    const PRIMARIES_BT2020: u32 = 1 << 1;
    const TF_ST2084_PQ: u32 = 1 << 1;
    const CTM_GRAY: [f32; 9] = [
        0.2126, 0.7152, 0.0722,
        0.2126, 0.7152, 0.0722,
        0.2126, 0.7152, 0.0722,
    ];

    fn st2084_eotf(e: f32) -> f32 {
        if e <= 0.0 {
            return 0.0;
        }
        let m1 = 2610.0_f64 / 16384.0;
        let m2 = 2523.0_f64 / 4096.0 * 128.0;
        let c1 = 3424.0_f64 / 4096.0;
        let c2 = 2413.0_f64 / 4096.0 * 32.0;
        let c3 = 2392.0_f64 / 4096.0 * 32.0;
        let p = (e as f64).powf(1.0 / m2);
        let num = (p - c1).max(0.0);
        let den = c2 - c3 * p;
        if den <= 0.0 {
            return 1.0;
        }
        (num / den).powf(1.0 / m1) as f32
    }

    unsafe {
        let init_matrix: FnInitMatrix = lib.symbol("wlr_color_transform_init_matrix").unwrap();
        let init_inv_eotf: FnInitInvEotf =
            lib.symbol("wlr_color_transform_init_linear_to_inverse_eotf").unwrap();
        let init_pipeline: FnInitPipeline =
            lib.symbol("wlr_color_transform_init_pipeline").unwrap();
        let eval: FnEval = lib.symbol("wlr_color_transform_eval").unwrap();
        let unref: FnUnref = lib.symbol("wlr_color_transform_unref").unwrap();
        let primaries_named: FnPrimariesNamed =
            lib.symbol("wlr_color_primaries_from_named").unwrap();
        let primaries_matrix: FnPrimariesMatrix = lib
            .symbol("wlr_color_primaries_transform_absolute_colorimetric")
            .unwrap();

        let mut srgb = Primaries::default();
        let mut bt2020 = Primaries::default();
        primaries_named(&mut srgb, PRIMARIES_SRGB);
        primaries_named(&mut bt2020, PRIMARIES_BT2020);
        let mut m_hdr = [0.0_f32; 9];
        primaries_matrix(&srgb, &bt2020, m_hdr.as_mut_ptr());
        let expected_lum = 203.0_f32 / 10000.0;
        for v in &mut m_hdr {
            *v *= expected_lum;
        }

        let pq = init_inv_eotf(TF_ST2084_PQ);
        let m_hdr_tr = init_matrix(m_hdr.as_ptr());
        let hdr_stages = [m_hdr_tr, pq];
        let hdr_normal = init_pipeline(hdr_stages.as_ptr(), 2);

        // Recover luminance exactly like labwc-blueprint create_hdr_gray_transform().
        let white = [1.0_f32, 1.0, 1.0];
        let mut pq_white = [0.0_f32; 3];
        eval(hdr_normal, pq_white.as_mut_ptr(), white.as_ptr());
        let recovered_lum = st2084_eotf(pq_white[0]);
        assert!(
            (recovered_lum - expected_lum).abs() < 1e-5,
            "recovered HDR white luminance {recovered_lum} drifted from {expected_lum}"
        );

        let mut m_gray = [0.0_f32; 9];
        for i in 0..9 {
            m_gray[i] = CTM_GRAY[i] * recovered_lum;
        }
        let m_gray_tr = init_matrix(m_gray.as_ptr());
        let gray_stages = [m_gray_tr, pq];
        let hdr_gray = init_pipeline(gray_stages.as_ptr(), 2);

        // 1. White brightness must be identical (zero brightness jump on Copilot+R).
        let mut pq_white_gray = [0.0_f32; 3];
        eval(hdr_gray, pq_white_gray.as_mut_ptr(), white.as_ptr());
        for ch in 0..3 {
            assert!(
                (pq_white_gray[ch] - pq_white[ch]).abs() < 1e-5,
                "HDR grayscale white channel {ch} shifted ({} vs {})",
                pq_white_gray[ch],
                pq_white[ch]
            );
        }

        // 2. Pure R/G/B must map to strictly neutral Rec.709 grayscale (R == G == B).
        for (rgb, expected_y) in [
            ([1.0_f32, 0.0, 0.0], 0.2126_f32),
            ([0.0_f32, 1.0, 0.0], 0.7152_f32),
            ([0.0_f32, 0.0, 1.0], 0.0722_f32),
        ] {
            let mut out = [0.0_f32; 3];
            eval(hdr_gray, out.as_mut_ptr(), rgb.as_ptr());
            assert!(
                (out[0] - out[1]).abs() < 1e-6 && (out[1] - out[2]).abs() < 1e-6,
                "HDR grayscale output not neutral for {rgb:?}: {out:?}"
            );
            let y = st2084_eotf(out[0]) / expected_lum;
            assert!(
                (y - expected_y).abs() < 1e-4,
                "HDR grayscale Rec.709 luminance mismatch for {rgb:?}: got {y}, expected {expected_y}"
            );
        }

        unref(hdr_gray);
        unref(m_gray_tr);
        unref(hdr_normal);
        unref(m_hdr_tr);
        unref(pq);
    }
}

#[test]
fn kwallet_prompt_window_rules_keep_dialog_centered_and_on_top() {
    let repo = repo_root();
    let wl_xml = fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    for id in ["*ksecretd*", "*kwalletd*"] {
        let marker = format!(r#"<windowRule identifier="{id}">"#);
        let start = wl_xml
            .find(&marker)
            .unwrap_or_else(|| panic!("missing KWallet windowRule for {id} in rc.xml"));
        let rest = &wl_xml[start..];
        let end = rest
            .find("</windowRule>")
            .expect("unclosed KWallet windowRule in rc.xml");
        let block = &rest[..end];
        assert!(
            block.contains(r#"<action name="AutoPlace" policy="center" />"#),
            "{id} windowRule must center the KWallet dialog"
        );
        assert!(
            block.contains(r#"<action name="ToggleAlwaysOnTop" />"#),
            "{id} windowRule must keep the KWallet dialog always on top"
        );
        assert!(
            block.contains(r#"<action name="Raise" />"#),
            "{id} windowRule must raise the KWallet dialog"
        );
        assert!(
            !block.contains("<skipWindowSwitcher>yes</skipWindowSwitcher>"),
            "{id} windowRule must stay reachable via Alt+Tab if focus shifts"
        );
    }
}

#[test]
fn wayland_clipboard_watchers_are_scoped_per_display_without_global_pkill() {
    let repo = repo_root();
    let autostart =
        fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/autostart")).unwrap();
    let shutdown =
        fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/shutdown")).unwrap();
    let daemons =
        fs::read_to_string(repo.join("crates/adapters/src/native/daemons.rs")).unwrap();

    assert!(
        autostart.contains(r#""$HOME/bin/zenbook-shortcut" clipboard watch-start"#),
        "labwc/autostart must start per-WAYLAND_DISPLAY clipboard watchers via zenbook-shortcut"
    );
    assert!(
        !autostart.contains("pkill -u \"$USER\" -f 'wl-paste.*cliphist store'"),
        "labwc/autostart must not kill wl-paste watchers belonging to other WAYLAND_DISPLAY sessions"
    );
    assert!(
        shutdown.contains(r#""$HOME/bin/zenbook-shortcut" clipboard watch-stop"#),
        "labwc/shutdown must stop only current-WAYLAND_DISPLAY clipboard watchers"
    );
    assert!(
        !shutdown.contains("pkill -u \"$USER\" -f 'wl-paste.*cliphist store'"),
        "labwc/shutdown must not kill wl-paste watchers belonging to other WAYLAND_DISPLAY sessions"
    );
    assert!(
        !daemons.contains(r#""wl-paste.*cliphist store""#),
        "daemons.rs teardown must not globally pkill wl-paste watchers across live sessions"
    );
    assert!(
        daemons.contains("stop_stale_clipboard_watchers"),
        "daemons.rs teardown must reap only stale clipboard watchers"
    );
}

#[test]
fn howdy_fail_fullscreen_root_cli_and_sleep_lock_contracts() {
    let repo = repo_root();
    let wl_xml = fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    let sec_rs =
        fs::read_to_string(repo.join("crates/adapters/src/native/security.rs")).unwrap();
    let wl_lock_rs =
        fs::read_to_string(repo.join("crates/adapters/src/native/wayland_lock.rs")).unwrap();
    let x11_lock_rs =
        fs::read_to_string(repo.join("crates/adapters/src/native/lock.rs")).unwrap();

    // 1. Awake desktop auth prompt (`blueprint-auth`) covers the whole screen borderlessly on top,
    // while Alt+F4 (Close) and Esc remain able to dismiss it cleanly.
    let marker = r#"<windowRule identifier="blueprint-auth">"#;
    let start = wl_xml.find(marker).expect("missing blueprint-auth windowRule");
    let rest = &wl_xml[start..];
    let end = rest.find("</windowRule>").expect("unclosed blueprint-auth windowRule");
    let block = &rest[..end];
    assert!(
        block.contains(r#"<action name="SetDecorations" decorations="none" />"#),
        "blueprint-auth must be borderless fullscreen"
    );
    assert!(
        block.contains(r#"<action name="ToggleAlwaysOnTop" />"#),
        "blueprint-auth must stay always on top"
    );
    assert!(
        block.contains(r#"<action name="Raise" />"#),
        "blueprint-auth must raise above active windows"
    );
    assert!(
        !block.contains("AutoPlace"),
        "blueprint-auth must not shrink to a centered floating dialog"
    );

    assert!(
        sec_rs.contains(r#"window.startup_mode=\"Fullscreen\""#),
        "Alacritty blueprint-auth must launch in Fullscreen mode"
    );
    assert!(
        sec_rs.contains(r#"window.decorations=\"None\""#),
        "Alacritty blueprint-auth must launch borderless"
    );
    assert!(
        sec_rs.contains("pam_verify_root_password(&password)"),
        "awake Howdy failure CLI fallback must verify root password"
    );
    assert!(
        !sec_rs.contains("fn pam_verify_password("),
        "old non-root user password verifier must not remain in security.rs"
    );

    // 2. Sleep/screen lock (`zenbook-lock`) blocks all Labwc shortcuts (no allowWhenLocked="yes")
    // and falls back exclusively to root password verification without Esc/Alt+F4 bypass.
    assert!(
        !wl_xml.contains(r#"allowWhenLocked="yes""#),
        "no Labwc keybind may bypass ext-session-lock-v1 during sleep lock"
    );
    assert!(
        wl_lock_rs.contains("super::security::pam_verify_root_password"),
        "Wayland ext-session-lock-v1 locker must verify root password on Howdy failure"
    );
    assert!(
        x11_lock_rs.contains("super::security::pam_verify_root_password"),
        "X11 locker fallback must verify root password on Howdy failure"
    );
}
