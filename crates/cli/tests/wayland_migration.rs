use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Mutex;

use blueprint_adapters::native::daemons::materialize_wayland_configs;
use blueprint_adapters::native::display::parse_wlr_randr_json;
use blueprint_adapters::native::openbox::parse_openbox_keybinds;
use blueprint_adapters::native::posix::parse_systemd_graphical_env;
use blueprint_adapters::native::wayland::{read_configured_backend, write_configured_backend};
use blueprint_domain::display::{
    detect_layout, gammastep_config, oled_is_neutral, oled_validate_baseline, parse_layar_args,
    LayarAction, OledPanel, OledView, ToggleAction,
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
fn labwc_rc_xml_achieves_shortcut_parity_with_openbox_in_helpme() {
    let repo = repo_root();
    let ob_xml = fs::read_to_string(repo.join("desired/host/zenbook/openbox/rc.xml")).unwrap();
    let wl_xml = fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();

    let ob_entries = build_shortcuts(&parse_openbox_keybinds(&ob_xml), true, "/home/asyraf");
    let wl_entries = build_shortcuts(&parse_openbox_keybinds(&wl_xml), true, "/home/asyraf");

    let wl_map: BTreeMap<(String, String), String> = wl_entries
        .iter()
        .map(|e| {
            (
                (e.group.heading().to_string(), e.key.clone()),
                e.label.clone(),
            )
        })
        .collect();

    // Every physical shortcut from Openbox (excluding 2D vertical desktop switches
    // which don't exist in Labwc's 1D workspace strip, and Super+Shift+Arrow which
    // was replaced by dynamic Windows 11-style Super+Arrow tiling on Wayland) must
    // appear in Wayland helpme.
    for entry in &ob_entries {
        if matches!(
            entry.key.as_str(),
            "Ctrl + Alt + ↑"
                | "Ctrl + Alt + ↓"
                | "Shift + Alt + ↑"
                | "Shift + Alt + ↓"
                | "Super + Shift + ←"
                | "Super + Shift + →"
                | "Super + Shift + ↑"
                | "Super + Shift + ↓"
        ) {
            continue;
        }
        let key = (entry.group.heading().to_string(), entry.key.clone());
        let wl_label = wl_map.get(&key).unwrap_or_else(|| {
            panic!(
                "missing Wayland helpme shortcut: [{}] {} (expected `{}`)",
                entry.group.heading(),
                entry.key,
                entry.label
            )
        });
        if matches!(
            entry.key.as_str(),
            "Super + ←" | "Super + →" | "Super + ↑" | "Super + ↓"
        ) {
            assert!(
                wl_label.contains("(dinamis)"),
                "expected dynamic Wayland snap label for {}, got `{wl_label}`",
                entry.key
            );
            continue;
        }
        assert_eq!(
            wl_label, &entry.label,
            "label mismatch for [{}] {}",
            entry.group.heading(),
            entry.key
        );
    }

    // Confirm UM3406 physical key discipline: absent XF86 media keys must never leak.
    for entry in &wl_entries {
        assert!(
            !entry.key.contains("XF86") && !entry.key.contains("Mod3") && !entry.key.contains("Mod5"),
            "raw X11/XKB modifier leaked into helpme: {}",
            entry.key
        );
    }

    // Confirm all 10 UM3406 function keys and 13 Copilot chords + standalone Copilot exist.
    let fn_keys: Vec<&str> = wl_entries
        .iter()
        .filter(|e| e.group == ShortcutGroup::FunctionKeys)
        .map(|e| e.key.as_str())
        .collect();
    assert_eq!(
        fn_keys,
        vec!["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10"]
    );
    let copilot_count = wl_entries
        .iter()
        .filter(|e| e.group == ShortcutGroup::Copilot)
        .count();
    assert_eq!(copilot_count, 14); // standalone Copilot + 13 letter chords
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
    assert_eq!(
        parse_layar_args(&["hdr".into()]).unwrap(),
        LayarAction::Hdr(ToggleAction::Status)
    );
    assert_eq!(
        parse_layar_args(&["hdr".into(), "on".into()]).unwrap(),
        LayarAction::Hdr(ToggleAction::On)
    );
    assert_eq!(
        parse_layar_args(&["hdr".into(), "off".into()]).unwrap(),
        LayarAction::Hdr(ToggleAction::Off)
    );
    assert!(parse_layar_args(&["hdr".into(), "invalid".into()]).is_err());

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
fn wayland_config_materialization_preserves_openbox_and_defaults_to_x11() {
    let _guard = ENV_LOCK.lock().unwrap();
    let repo = repo_root();
    let tmp = std::env::temp_dir().join(format!(
        "bp-wayland-mat-test-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&tmp);
    let cfg = tmp.join(".config");
    let ob_dir = cfg.join("openbox");
    fs::create_dir_all(&ob_dir).unwrap();
    let sentinel = "<!-- openbox sentinel intact -->\n";
    fs::write(ob_dir.join("rc.xml"), sentinel).unwrap();

    let prev_home = std::env::var_os("HOME");
    let prev_xdg = std::env::var_os("XDG_CONFIG_HOME");
    std::env::set_var("HOME", &tmp);
    std::env::set_var("XDG_CONFIG_HOME", &cfg);

    let result = || {
        assert_eq!(read_configured_backend(), "x11");
        let summary = materialize_wayland_configs(&repo).unwrap();
        assert!(summary.contains("WAYLAND_CONFIGS=APPLIED"));
        assert!(summary.contains("X11_OPENBOX_CONFIGS=UNTOUCHED"));
        assert!(summary.contains("DEFAULT_BACKEND=x11"));

        // Sentinel Openbox config MUST remain byte-for-byte untouched.
        assert_eq!(fs::read_to_string(ob_dir.join("rc.xml")).unwrap(), sentinel);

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

        // Backend config round-trip works safely without breaking default.
        write_configured_backend("wayland").unwrap();
        assert_eq!(read_configured_backend(), "wayland");
        write_configured_backend("x11").unwrap();
        assert_eq!(read_configured_backend(), "x11");
        assert!(write_configured_backend("invalid").is_err());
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
    assert_eq!(
        DomainId::parse("openbox-session-start"),
        Some(DomainId::Display)
    );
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

    let wl_lock = fs::read_to_string(
        repo.join("crates/adapters/src/native/wayland_lock.rs"),
    )
    .unwrap();
    assert!(wl_lock.contains("JetBrainsMonoNL Nerd Font Mono 10"));
}
