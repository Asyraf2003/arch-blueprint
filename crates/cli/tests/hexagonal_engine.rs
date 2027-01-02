use std::sync::Arc;

use blueprint_adapters::memory::{
    InMemoryLogAdapter, InMemoryLabwcAdapter, InMemorySwitchConfig,
};
use blueprint_adapters::native::labwc::parse_labwc_keybinds;
use blueprint_app::{BlueprintEngine, NativeHelpmeAdapter};
use blueprint_domain::helpme::{build_shortcuts, format_key_label, HelpmeArea};
use blueprint_domain::{AdapterMode, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{CommandInvocation, CommandOutput, DomainAdapter, LabwcSnapshot};

struct DummyExperimentalAdapter(DomainId);

impl DomainAdapter for DummyExperimentalAdapter {
    fn domain(&self) -> DomainId {
        self.0
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Experimental
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        Ok(DomainStatus {
            domain: self.0,
            mode: AdapterMode::Experimental,
            healthy: true,
            summary: "dummy experimental".into(),
        })
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        Ok(CommandOutput::ok(format!(
            "experimental:{}",
            invocation.command
        )))
    }
}

#[test]
fn helpme_uses_um3406_physical_labels_and_omits_absent_media_keys() {
    let xml = r#"
    <openbox_config xmlns="http://openbox.org/3.4/rc">
      <keyboard>
        <!-- comment ignored -->
        <keybind key="W-S-Mod3-k">
          <action name="Execute"><command>~/bin/zenbook-shortcut kamera</command></action>
        </keybind>
        <keybind key="XF86AudioNext">
          <action name="Execute"><command>playerctl next</command></action>
        </keybind>
        <keybind key="XF86AudioMute">
          <action name="Execute"><command>zenbook-osd volume toggle</command></action>
        </keybind>
        <keybind key="F8">
          <action name="Execute"><command>~/bin/zenbook-shortcut _exec ~/bin/emoji-sticky</command></action>
        </keybind>
        <keybind key="W-period">
          <action name="Execute"><command>~/bin/zenbook-shortcut _exec ~/bin/emoji-sticky</command></action>
        </keybind>
        <keybind key="Super_L">
          <action name="Execute"><command>zenbook-shortcut _super</command></action>
        </keybind>
      </keyboard>
    </openbox_config>
    "#;

    let keybinds = parse_labwc_keybinds(xml);
    let entries = build_shortcuts(&keybinds, true, "/home/asyraf");

    assert_eq!(format_key_label("W-S-Mod3-k"), "Copilot + K");
    assert!(entries
        .iter()
        .any(|e| e.key == "Copilot" && e.label == "Pilih aplikasi AI"));
    assert!(entries
        .iter()
        .any(|e| e.key == "Super + Copilot" && e.label == "Ganti mode PC: AI / Default"));
    assert!(entries
        .iter()
        .any(|e| e.key == "Copilot + K" && e.label == "Kamera AI"));
    assert!(entries
        .iter()
        .any(|e| e.key == "F1" && e.label == "Speaker: bisukan / bunyikan"));
    assert!(
        !entries.iter().any(|e| e.label.contains("Lagu berikutnya")),
        "absent UM3406 media keys must be omitted"
    );
    assert!(
        !entries.iter().any(|e| e.key.contains("Super_L")),
        "internal _super observer must be omitted"
    );
    assert!(
        entries.iter().any(|e| e.key == "F8" && e.label == "Pemilih emoji"),
        "F8 emoji picker must be listed"
    );
    assert!(
        !entries.iter().any(|e| e.key == "Super + ."),
        "firmware W-period alias for F8 must be hidden in helpme"
    );
}

#[test]
fn hexagonal_router_switches_and_rolls_back_safely() {
    let switches = Arc::new(InMemorySwitchConfig::default());
    let logger = Arc::new(InMemoryLogAdapter::default());
    let mut engine = BlueprintEngine::new(switches, logger);

    for &domain in DomainId::ALL {
        engine.register(Arc::new(DummyExperimentalAdapter(domain)));
    }
    let labwc = Arc::new(InMemoryLabwcAdapter::new(LabwcSnapshot {
        home_dir: "/home/asyraf".into(),
        keybinds: Vec::new(),
        copilot_watch_enabled: true,
    }));
    let native_helpme = Arc::new(NativeHelpmeAdapter::new(labwc));
    assert!(native_helpme
        .render(HelpmeArea::All)
        .unwrap()
        .contains("SHORTCUT AKTIF"));
    engine.register(native_helpme);

    // Helpme defaults to native because a native adapter is registered.
    assert_eq!(engine.active_mode(DomainId::Helpme).unwrap(), AdapterMode::Native);
    // Power defaults to experimental because native is not registered in this test fixture.
    assert_eq!(
        engine.active_mode(DomainId::Power).unwrap(),
        AdapterMode::Experimental
    );
    // Switching an unregistered native domain is rejected safely and logged.
    assert!(engine.switch_mode(DomainId::Power, AdapterMode::Native).is_err());
    // Unknown command dispatch fails and is captured in structured error log.
    assert!(engine.dispatch("nonexistent-cmd", vec![]).is_err());
    let logs = engine.read_logs(10).unwrap();
    assert!(logs.iter().any(|l| l.contains("[RUST/WARN] [power/switch]")));
    assert!(logs.iter().any(|l| l.contains("[RUST/ERROR] [router/nonexistent-cmd]")));

    // Helpme can switch to experimental and roll back to native cleanly.
    engine
        .switch_mode(DomainId::Helpme, AdapterMode::Experimental)
        .unwrap();
    assert_eq!(
        engine.active_mode(DomainId::Helpme).unwrap(),
        AdapterMode::Experimental
    );
    let out = engine.dispatch("helpme", vec![]).unwrap();
    assert_eq!(out.stdout, "experimental:helpme");
    engine.switch_mode(DomainId::Helpme, AdapterMode::Native).unwrap();
    let out = engine.dispatch("helpme", vec!["commands".into()]).unwrap();
    assert!(out.stdout.contains("BUKA PANDUAN"));
}

#[test]
fn power_domain_parses_bat_epp_vram_and_validates_um3406_uma() {
    use blueprint_domain::power::{
        parse_bat_args, parse_epp_args, parse_vram_args, validate_uma_options, BatAction,
        EppAction, EppLevel, IdlePolicy, ThermalProfile, VramAction, VramPreset,
    };

    assert_eq!(
        parse_bat_args(&["desk".into(), ".5".into(), "20..".into()]).unwrap(),
        vec![
            BatAction::SetChargeLimit(60),
            BatAction::SetIdle {
                off_minutes: Some(5),
                suspend_minutes: Some(20),
            }
        ]
    );
    assert_eq!(
        parse_bat_args(&["power3".into()]).unwrap(),
        vec![BatAction::SetPowerMode(
            ThermalProfile::Performance,
            EppLevel::Performance
        )]
    );
    assert!(parse_bat_args(&["39".into()]).is_err());

    let (norm, swapped) = IdlePolicy::normalize(20, 5).unwrap();
    assert!(swapped);
    assert_eq!(norm.off_minutes, 5);
    assert_eq!(norm.suspend_minutes, 20);
    assert!(IdlePolicy::normalize(5, 5).is_err());

    assert_eq!(
        parse_epp_args(&["2".into()]).unwrap(),
        EppAction::Set(EppLevel::BalancePerformance)
    );
    assert_eq!(
        parse_vram_args(&[]).unwrap(),
        VramAction::Status
    );
    assert_eq!(
        parse_vram_args(&["status".into()]).unwrap(),
        VramAction::Status
    );
    assert_eq!(
        parse_vram_args(&["4".into()]).unwrap(),
        VramAction::Set(VramPreset::Gb4)
    );
    assert_eq!(
        parse_vram_args(&["ubah".into(), "2".into()]).unwrap(),
        VramAction::Set(VramPreset::Gb1)
    );
    assert_eq!(
        parse_vram_args(&["set".into(), "3".into()]).unwrap(),
        VramAction::Set(VramPreset::Gb2)
    );
    assert!(parse_vram_args(&["ubah".into(), "9".into()]).is_err());

    let valid_uma = "\
0: Minimal (512 MB)
1: Low (1 GB)
2: Medium (2 GB)
3: High (4 GB)
4: Max (6 GB)
";
    assert!(validate_uma_options(valid_uma).is_ok());
    assert!(validate_uma_options("0: Minimal (512 MB)\n1: Other (8 GB)\n").is_err());
}

#[test]
fn audio_domain_parses_vol_and_mic_safely() {
    use blueprint_domain::audio::{
        parse_mic_args, parse_vol_args, LevelAction, MicAction, MicAiMode,
    };

    assert_eq!(parse_vol_args(&[]).unwrap(), LevelAction::Status);
    assert_eq!(parse_vol_args(&["050".into()]).unwrap(), LevelAction::SetPercent(50));
    assert_eq!(parse_vol_args(&["mute".into()]).unwrap(), LevelAction::Mute);
    assert!(parse_vol_args(&["101".into()]).is_err());
    assert!(parse_vol_args(&["-5".into()]).is_err());

    assert_eq!(
        parse_mic_args(&["ai".into(), "on".into()]).unwrap(),
        MicAction::Ai(MicAiMode::On)
    );
    assert_eq!(
        parse_mic_args(&["ai".into()]).unwrap(),
        MicAction::Ai(MicAiMode::Status)
    );
    assert_eq!(
        parse_mic_args(&["unmute".into()]).unwrap(),
        MicAction::Level(LevelAction::Unmute)
    );
    assert!(parse_mic_args(&["ai".into(), "invalid".into()]).is_err());
}

#[test]
fn display_domain_parses_light_and_xrandr_layouts() {
    use blueprint_domain::display::{
        detect_layout, parse_layar_args, parse_light_args, parse_xrandr_query, LayarAction,
        LayarMode, LightAction,
    };

    assert_eq!(parse_light_args(&["075".into()]).unwrap(), LightAction::SetPercent(75));
    assert!(parse_light_args(&["105".into()]).is_err());
    assert_eq!(parse_layar_args(&["perluas".into()]).unwrap(), LayarAction::Set(LayarMode::Perluas));
    assert_eq!(parse_layar_args(&["next".into()]).unwrap(), LayarAction::Next);

    let sample = "\
Screen 0: minimum 320 x 200, current 3840 x 1200, maximum 16384 x 16384
eDP-1 connected primary 1920x1200+0+0 (normal left inverted right x axis y axis) 301mm x 188mm
   1920x1200     60.00*+
HDMI-A-0 connected 1920x1080+1920+0 (normal left inverted right x axis y axis) 527mm x 296mm
   1920x1080     60.00*+
";
    let outputs = parse_xrandr_query(sample);
    assert_eq!(outputs.len(), 2);
    assert_eq!(detect_layout(&outputs[0], Some(&outputs[1])), "perluas");
    assert_eq!(detect_layout(&outputs[0], None), "laptop");
}

#[test]
fn network_domain_guards_vpn_bt_guest_wifi_and_hotspot() {
    use blueprint_domain::network::{
        is_valid_mac, parse_active_wifi_connection, parse_bt_args, parse_vpn_args,
        select_wifi_disconnect_interface, validate_hotspot_credentials, BtAction, VpnAction,
    };

    assert_eq!(parse_vpn_args(&["toggle".into()]).unwrap(), VpnAction::Toggle);
    assert!(parse_vpn_args(&[]).is_err());

    assert!(is_valid_mac("AA:BB:CC:DD:EE:FF"));
    assert!(!is_valid_mac("AA:BB:CC:DD:EE"));
    assert!(parse_bt_args(&["pair".into(), "AA:BB:CC:DD:EE:FF".into()], true).is_err());
    assert_eq!(
        parse_bt_args(&["connect".into(), "AA:BB:CC:DD:EE:FF".into()], true).unwrap(),
        BtAction::Connect("AA:BB:CC:DD:EE:FF".into())
    );

    assert_eq!(
        parse_active_wifi_connection("lo:loopback\nHomeWiFi:802-11-wireless\n"),
        "HomeWiFi"
    );
    assert_eq!(parse_active_wifi_connection("lo:loopback\n"), "NONE");
    assert_eq!(
        select_wifi_disconnect_interface("wlan0:wifi\neth0:ethernet\n", None).unwrap(),
        "wlan0"
    );
    assert!(select_wifi_disconnect_interface("wlan0:wifi\nwlan1:wifi\n", None).is_err());

    assert!(validate_hotspot_credentials("ZenbookAP", "supersecret").is_ok());
    assert!(validate_hotspot_credentials("ZenbookAP", "short").is_err());
}

#[test]
fn ai_security_dev_sync_and_maintenance_domains_preserve_contracts() {
    use blueprint_domain::ai::{parse_ai_launcher_args, shortcut_label, AiLauncherAction, PcMode};
    use blueprint_domain::dev::{infer_sai_commit_message, parse_maria_args, MariaAction};
    use blueprint_domain::maintenance::{parse_maintenance_args, MaintenanceRoute};
    use blueprint_domain::security::{
        is_howdy_disabled, parse_secure_launch_args, ProtectedApp, SecureLaunchAction,
    };
    use blueprint_domain::sync::{parse_ds_args, DsAction};

    assert_eq!(PcMode::parse("default"), Some(PcMode::Default));
    assert_eq!(shortcut_label("hp"), Some("HP (KDE + Wi-Fi)"));
    assert_eq!(
        parse_ai_launcher_args(&["--check".into()]).unwrap(),
        AiLauncherAction::Check
    );

    assert_eq!(
        parse_secure_launch_args(&["zapfast".into()]).unwrap(),
        SecureLaunchAction::Launch(ProtectedApp::ZapFast)
    );
    assert_eq!(ProtectedApp::ZapFast.lifecycle_scope(), "zapfast");
    assert_eq!(ProtectedApp::ZapFast.command(), &["/usr/bin/zapfast"]);
    assert_eq!(
        ProtectedApp::Brave.command(),
        &["/usr/bin/brave", "--password-store=basic"]
    );
    assert!(
        !ProtectedApp::Brave.command().contains(&"--use-angle=vulkan"),
        "Brave on Wayland HDR10 must use the GL pipeline from brave-flags.conf, not legacy X11 ANGLE Vulkan"
    );
    assert!(parse_secure_launch_args(&["whatsapp".into()]).is_err());
    assert!(is_howdy_disabled("[core]\ndisabled = true\n"));
    assert!(!is_howdy_disabled("# disabled = true\ndisabled = false\n"));

    assert_eq!(parse_maria_args(&["stackstatus".into()]), MariaAction::StackStatus);
    assert_eq!(
        infer_sai_commit_message(&["package.json", "package-lock.json"]),
        "Update dependencies"
    );
    assert_eq!(
        infer_sai_commit_message(&["tests/foo.rs"]),
        "Update tests"
    );
    assert_eq!(
        infer_sai_commit_message(&["src/main.rs"]),
        "Update main.rs"
    );

    assert_eq!(parse_ds_args(&[]).unwrap(), DsAction::Status);
    assert_eq!(parse_ds_args(&["now".into()]).unwrap(), DsAction::Now);

    assert_eq!(
        parse_maintenance_args("clean", &[]).unwrap(),
        MaintenanceRoute::CleanPc(vec!["--preview".into()])
    );
    assert_eq!(
        parse_maintenance_args("update", &["pc".into(), "--git-only".into()]).unwrap(),
        MaintenanceRoute::UpdatePc(vec!["--git-only".into()])
    );
}

#[test]
fn pure_rust_display_wifi_and_sha256_primitives_are_exact() {
    use blueprint_adapters::native::posix::sha256_hex;
    use blueprint_domain::display::{
        find_named_live_wallpaper, is_live_wallpaper_file, kbd_target_level, next_wp_cycle,
        parse_wp_args, redshift_config, select_next_live_wallpaper, WpAction, CTM_GRAY,
    };
    use blueprint_domain::network::{
        parse_hotspot_args, parse_wifi_args, HotspotAction, PortalAction, WifiAction,
        WifiConnectTarget,
    };

    // Standard FIPS 180-4 SHA-256 test vector for "abc".
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );

    // Rec.709 grayscale CTM row weights must sum to exact 2^32 to preserve white point.
    let row_sum = u64::from(CTM_GRAY[0]) + u64::from(CTM_GRAY[2]) + u64::from(CTM_GRAY[4]);
    assert_eq!(row_sum, 1u64 << 32);

    assert_eq!(next_wp_cycle("off"), WpAction::Nakal);
    assert_eq!(next_wp_cycle("nakal"), WpAction::On);
    assert_eq!(next_wp_cycle("on"), WpAction::Off);
    assert_eq!(next_wp_cycle("live"), WpAction::Nakal);

    assert_eq!(parse_wp_args(&["live".into()]).unwrap(), WpAction::LiveCycle);
    assert_eq!(
        parse_wp_args(&["live".into(), "next".into()]).unwrap(),
        WpAction::LiveCycle
    );
    assert_eq!(
        parse_wp_args(&["live".into(), "off".into()]).unwrap(),
        WpAction::LiveOff
    );
    assert_eq!(
        parse_wp_args(&["live".into(), "list".into()]).unwrap(),
        WpAction::LiveList
    );
    assert_eq!(
        parse_wp_args(&["live".into(), "10024".into()]).unwrap(),
        WpAction::LiveNamed("10024".into())
    );
    assert!(is_live_wallpaper_file("10024.mp4"));
    assert!(is_live_wallpaper_file("loop.WEBM"));
    assert!(!is_live_wallpaper_file(".gitkeep"));
    assert!(!is_live_wallpaper_file("mountain.jpg"));
    let vids = vec!["10024.mp4".to_string(), "10073.mp4".to_string()];
    assert_eq!(select_next_live_wallpaper(&vids, None), Some((0, "10024.mp4")));
    assert_eq!(
        select_next_live_wallpaper(&vids, Some("10024.mp4")),
        Some((1, "10073.mp4"))
    );
    assert_eq!(
        select_next_live_wallpaper(&vids, Some("10073.mp4")),
        Some((0, "10024.mp4"))
    );
    let single = vec!["only.mp4".to_string()];
    assert_eq!(select_next_live_wallpaper(&single, None), Some((0, "only.mp4")));
    assert_eq!(select_next_live_wallpaper(&single, Some("only.mp4")), None);
    assert_eq!(find_named_live_wallpaper(&vids, "10073"), Some((1, "10073.mp4")));
    assert_eq!(find_named_live_wallpaper(&vids, "10024.mp4"), Some((0, "10024.mp4")));
    assert_eq!(find_named_live_wallpaper(&vids, "absent"), None);

    assert_eq!(kbd_target_level(5.0, 0), 3);
    assert_eq!(kbd_target_level(20.0, 3), 3);
    assert_eq!(kbd_target_level(35.0, 3), 0);
    assert!(redshift_config("on").contains("temp-day=4500"));
    assert!(redshift_config("auto").contains("temp-day=6500"));

    assert_eq!(
        parse_wifi_args(&["portal".into(), "open".into()]).unwrap(),
        WifiAction::Portal(PortalAction::Open)
    );
    assert_eq!(
        parse_wifi_args(&[
            "connect".into(),
            "MySSID".into(),
            "--bssid".into(),
            "AA:BB:CC:DD:EE:FF".into()
        ])
        .unwrap(),
        WifiAction::Connect(WifiConnectTarget::SsidOrBssid {
            target: "MySSID".into(),
            password: None,
            bssid: Some("AA:BB:CC:DD:EE:FF".into()),
        })
    );
    assert_eq!(
        parse_hotspot_args(&["status".into()]).unwrap(),
        HotspotAction::Status
    );
}

#[test]
fn maintenance_secret_guard_and_infopc_diff_work() {
    use blueprint_domain::maintenance::{detect_secret, infopc_semantically_equal};

    assert!(detect_secret("foo.key", "anything").is_some());
    assert!(detect_secret("cfg.conf", "PrivateKey = abcdef123456").is_some());
    assert!(detect_secret("cfg.json", r#"{"api_key": "supersecret"}"#).is_some());
    let synth_url = format!("url = {}://{}:{}@corp.internal/repo", "https", "user", "pass");
    assert!(detect_secret("cfg.conf", &synth_url).is_some());
    let doc_url = format!("url = {}://{}:{}@example.com/repo", "https", "user", "pass");
    assert!(detect_secret("cfg.conf", &doc_url).is_none());
    assert!(detect_secret("cfg.conf", "password = $MY_VAR").is_none());
    assert!(detect_secret("crates/domain/src/maintenance.rs", "password = \"literal\"").is_none());

    let doc1 = "# Info PC — zenbook\n\n> Diperbarui: 2026-12-05 13:00:00 WIB\n\n| K | V |\n| --- | --- |\n| Kernel | `7.3.6` |\n";
    let doc2 = "# Info PC — zenbook\n\n> Diperbarui: 2026-12-05 13:05:00 WIB\n\n| K | V |\n| --- | --- |\n| Kernel | `7.3.6` |\n";
    let doc3 = "# Info PC — zenbook\n\n> Diperbarui: 2026-12-05 13:05:00 WIB\n\n| K | V |\n| --- | --- |\n| Kernel | `7.3.7` |\n";
    assert!(infopc_semantically_equal(doc1, doc2));
    assert!(!infopc_semantically_equal(doc1, doc3));
}

// --- Failure-injection tests for hardened native adapters & runtime safety ---

type MockRunHandler =
    Box<dyn Fn(&str, &[&str]) -> DomainResult<blueprint_ports::ProcessOutput> + Send + Sync>;

struct MockRunner {
    handler: MockRunHandler,
}

impl blueprint_ports::CommandRunner for MockRunner {
    fn run(&self, program: &str, args: &[&str]) -> DomainResult<blueprint_ports::ProcessOutput> {
        (self.handler)(program, args)
    }

    fn run_interactive(&self, _program: &str, _args: &[&str]) -> DomainResult<i32> {
        Ok(0)
    }
}

#[test]
fn audio_adapter_rejects_false_success_on_mic_ai_and_mute_sync_failures() {
    use blueprint_adapters::native::audio::NativeWirePlumberAudio;
    use blueprint_app::NativeAudioAdapter;
    use blueprint_domain::audio::MicAiMode;
    use blueprint_ports::{AudioPort, ProcessOutput};

    // Case 1: systemctl start fails -> MicAiMode::On must return Err, not MIC_AI=ON.
    let fail_start = NativeWirePlumberAudio::new(MockRunner {
        handler: Box::new(|prog, args| {
            if prog == "systemctl" && args.contains(&"start") {
                Ok(ProcessOutput {
                    status_code: Some(1),
                    stdout: String::new(),
                    stderr: "unit not found".into(),
                })
            } else {
                Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
        }),
    });
    assert!(fail_start.set_mic_ai(MicAiMode::On).is_err());

    // Case 2: systemctl start returns 0 but is-active reports failed -> must return Err.
    let fail_active = NativeWirePlumberAudio::new(MockRunner {
        handler: Box::new(|prog, args| {
            if prog == "systemctl" && args.contains(&"is-active") {
                Ok(ProcessOutput {
                    status_code: Some(3),
                    stdout: "failed\n".into(),
                    stderr: String::new(),
                })
            } else {
                Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
        }),
    });
    assert!(fail_active.set_mic_ai(MicAiMode::On).is_err());

    // Case 3: pactl mute sync fails when blueprint_mic_ai is present -> mic mute must fail.
    let fail_mute_sync = Arc::new(NativeWirePlumberAudio::new(MockRunner {
        handler: Box::new(|prog, args| match (prog, args) {
            ("wpctl", _) => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: "Volume: 0.50 [MUTED]\n".into(),
                stderr: String::new(),
            }),
            ("pactl", ["list", "short", "sources"]) => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: "42\tblueprint_mic_ai\tPipeWire\n".into(),
                stderr: String::new(),
            }),
            ("pactl", ["set-source-mute", ..]) => Ok(ProcessOutput {
                status_code: Some(1),
                stdout: String::new(),
                stderr: "connection refused".into(),
            }),
            _ => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            }),
        }),
    }));
    assert!(fail_mute_sync.sync_ai_mic_mute(true).is_err());
    let adapter = NativeAudioAdapter::new(fail_mute_sync);
    let err = adapter
        .execute(&CommandInvocation {
            command: "mic".into(),
            args: vec!["mute".into()],
        })
        .unwrap_err();
    assert!(err.to_string().contains("pactl set-source-mute"));

    // Case 4: F9 `zenbook-osd mic toggle` syncs blueprint_mic_ai both when muting and unmuting.
    let synced_flags = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let synced_clone = Arc::clone(&synced_flags);
    let muted_state = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let muted_clone = Arc::clone(&muted_state);
    let toggle_audio = Arc::new(NativeWirePlumberAudio::new(MockRunner {
        handler: Box::new(move |prog, args| match (prog, args) {
            ("wpctl", ["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]) => {
                let prev = muted_clone.load(std::sync::atomic::Ordering::SeqCst);
                muted_clone.store(!prev, std::sync::atomic::Ordering::SeqCst);
                Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
            ("wpctl", ["get-volume", "@DEFAULT_AUDIO_SOURCE@"]) => {
                let cur = muted_clone.load(std::sync::atomic::Ordering::SeqCst);
                let out = if cur {
                    "Volume: 0.80 [MUTED]\n"
                } else {
                    "Volume: 0.80\n"
                };
                Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: out.into(),
                    stderr: String::new(),
                })
            }
            ("pactl", ["list", "short", "sources"]) => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: "42\tblueprint_mic_ai\tPipeWire\n".into(),
                stderr: String::new(),
            }),
            ("pactl", ["set-source-mute", "blueprint_mic_ai", flag]) => {
                synced_clone.lock().unwrap().push((*flag).to_string());
                Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: String::new(),
                    stderr: String::new(),
                })
            }
            _ => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            }),
        }),
    }));
    let toggle_adapter = NativeAudioAdapter::new(toggle_audio);
    let first = toggle_adapter
        .execute(&CommandInvocation {
            command: "zenbook-osd".into(),
            args: vec!["mic".into(), "toggle".into()],
        })
        .unwrap();
    assert_eq!(first.stdout.trim(), "×");
    let second = toggle_adapter
        .execute(&CommandInvocation {
            command: "zenbook-osd".into(),
            args: vec!["mic".into(), "toggle".into()],
        })
        .unwrap();
    assert_eq!(second.stdout.trim(), "○");
    assert_eq!(*synced_flags.lock().unwrap(), vec!["1".to_string(), "0".to_string()]);
}

#[test]
fn network_adapter_rejects_bt_power_off_when_all_backends_fail() {
    use blueprint_adapters::native::network::NativeNetworkManager;
    use blueprint_adapters::native::system::OsFileSystem;
    use blueprint_ports::{NetworkPort, ProcessOutput};

    let failing = NativeNetworkManager::new(
        MockRunner {
            handler: Box::new(|prog, _| {
                if prog == "id" {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "asyraf\n".into(),
                        stderr: String::new(),
                    })
                } else {
                    Ok(ProcessOutput {
                        status_code: Some(1),
                        stdout: String::new(),
                        stderr: "controller unavailable".into(),
                    })
                }
            }),
        },
        OsFileSystem,
    );
    assert!(failing.bt_power_off().is_err());
}

#[test]
fn power_service_verifies_and_reports_thermal_rollback_status() {
    use blueprint_app::NativePowerAdapter;
    use blueprint_domain::power::{EppLevel, IdlePolicy, ThermalProfile, VramPreset};
    use blueprint_domain::DomainError;
    use blueprint_ports::{BatterySnapshot, EppSnapshot, PowerPort, VramSnapshot};
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct FaultyPowerPort {
        fail_rollback: bool,
        profile_calls: AtomicUsize,
    }

    impl PowerPort for FaultyPowerPort {
        fn battery_status(&self) -> DomainResult<BatterySnapshot> {
            Ok(BatterySnapshot {
                capacity_percent: 80,
                state: "Discharging".into(),
                charge_limit_percent: 80,
                thermal_profile: Some("balanced".into()),
                idle: IdlePolicy {
                    off_minutes: 5,
                    suspend_minutes: 20,
                },
            })
        }
        fn set_charge_limit(&self, l: u8) -> DomainResult<u8> {
            Ok(l)
        }
        fn set_thermal_profile(&self, p: ThermalProfile) -> DomainResult<ThermalProfile> {
            let call = self.profile_calls.fetch_add(1, Ordering::SeqCst);
            if call >= 1 && self.fail_rollback {
                return Err(DomainError::Io("sysfs write denied".into()));
            }
            Ok(p)
        }
        fn load_idle_policy(&self) -> DomainResult<IdlePolicy> {
            Ok(IdlePolicy {
                off_minutes: 5,
                suspend_minutes: 20,
            })
        }
        fn save_idle_policy(&self, _: IdlePolicy) -> DomainResult<()> {
            Ok(())
        }
        fn apply_display_idle(&self, _: u32) -> DomainResult<()> {
            Ok(())
        }
        fn run_idle_daemon(&self) -> DomainResult<()> {
            Ok(())
        }
        fn epp_status(&self) -> DomainResult<EppSnapshot> {
            Err(DomainError::Unsupported("unused".into()))
        }
        fn set_epp(&self, _: EppLevel) -> DomainResult<EppSnapshot> {
            Err(DomainError::Unsupported("epp write rejected".into()))
        }
        fn vram_status(&self) -> DomainResult<VramSnapshot> {
            Err(DomainError::Unsupported("unused".into()))
        }
        fn set_vram(&self, _: VramPreset) -> DomainResult<VramSnapshot> {
            Err(DomainError::Unsupported("unused".into()))
        }
    }

    let ok_rb = NativePowerAdapter::new(Arc::new(FaultyPowerPort {
        fail_rollback: false,
        profile_calls: AtomicUsize::new(0),
    }));
    let err_ok = ok_rb
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["power3".into()],
        })
        .unwrap_err();
    assert!(err_ok.to_string().contains("thermal rollback verified"));

    let bad_rb = NativePowerAdapter::new(Arc::new(FaultyPowerPort {
        fail_rollback: true,
        profile_calls: AtomicUsize::new(0),
    }));
    let err_bad = bad_rb
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["power3".into()],
        })
        .unwrap_err();
    assert!(err_bad.to_string().contains("thermal rollback failed"));
}

#[test]
fn dllib_null_checks_missing_symbols_and_command_runner_enforces_timeout() {
    use blueprint_adapters::native::posix::DlLib;
    use blueprint_adapters::native::system::OsCommandRunner;
    use blueprint_ports::CommandRunner;
    use std::time::{Duration, Instant};

    assert!(DlLib::open("libdefinitely_missing_blueprint_999.so").is_err());

    let libc = DlLib::open("libc.so.6").expect("libc.so.6 should load on Linux");
    let missing: DomainResult<unsafe extern "C" fn()> =
        unsafe { libc.symbol("blueprint_nonexistent_symbol_xyz") };
    assert!(missing.is_err());

    let runner = OsCommandRunner::with_timeout(Duration::from_millis(150));
    let started = Instant::now();
    let res = runner.run("sleep", &["5"]);
    assert!(res.is_err(), "hung subprocess must time out");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "timeout must kill subprocess promptly"
    );
    assert!(res.unwrap_err().to_string().contains("timed out"));
}

#[test]
fn mypc_sync_asymmetric_policy_parsers_and_snapshot_roundtrip_have_parity() {
    use blueprint_adapters::native::mypc_sync::{
        load_snapshot, local_path, parse_bulk_remote_lsjson, parse_google_oauth_client_json,
        save_snapshot, watch_paths,
    };
    use blueprint_domain::sync::{
        canonical_bisync_path, codex_generated, conflict_name, format_utc_stamp_from_unix,
        parse_bisync_listing, parse_mypc_args, parse_rclone_ini_section, parse_rclone_rfc3339,
        plan_mypc_actions, upsert_rclone_mypc_oauth_ini, validate_oauth_client_pair, MypcAction,
        SyncEntry, MYPC_ROOT_ID,
    };
    use std::collections::{BTreeMap, BTreeSet};

    // CLI arg parsing parity
    assert_eq!(parse_mypc_args(&["run".into()]).unwrap(), MypcAction::Run);
    assert_eq!(
        parse_mypc_args(&["connect".into()]).unwrap(),
        MypcAction::Connect {
            credentials_json: None
        }
    );
    assert_eq!(
        parse_mypc_args(&["connect".into(), "/tmp/client_secret.json".into()]).unwrap(),
        MypcAction::Connect {
            credentials_json: Some("/tmp/client_secret.json".into())
        }
    );
    assert_eq!(
        parse_mypc_args(&["recover".into(), "documents".into()]).unwrap(),
        MypcAction::Recover("documents".into())
    );
    assert!(parse_mypc_args(&["recover".into()]).is_err());
    assert!(parse_mypc_args(&["run".into(), "documents".into()]).is_err());

    // Personal Google OAuth client_id/client_secret validation, JSON parsing, and INI upsert
    assert_eq!(validate_oauth_client_pair(None, None).unwrap(), None);
    assert!(validate_oauth_client_pair(Some("id-only"), None).is_err());
    assert!(validate_oauth_client_pair(Some("bad id"), Some("sec")).is_err());
    let (gid, gsec) = parse_google_oauth_client_json(
        r#"{"installed":{"client_id":"123.apps.googleusercontent.com","client_secret":"GOCSPX-abc"}}"#,
    )
    .unwrap();
    assert_eq!(gid, "123.apps.googleusercontent.com");
    assert_eq!(gsec, "GOCSPX-abc");

    let existing_conf = format!(
        "[OTHER]\ntype = s3\n\n[MYPC]\ntype = drive\nscope = drive\nroot_folder_id = {MYPC_ROOT_ID}\ntoken = {{\"old\":1}}\n"
    );
    let updated_conf = upsert_rclone_mypc_oauth_ini(&existing_conf, &gid, &gsec, true);
    let other_sec = parse_rclone_ini_section(&updated_conf, "OTHER").unwrap().unwrap();
    assert_eq!(other_sec.get("type").map(String::as_str), Some("s3"));
    let mypc_sec = parse_rclone_ini_section(&updated_conf, "MYPC").unwrap().unwrap();
    assert_eq!(mypc_sec.get("client_id").map(String::as_str), Some(gid.as_str()));
    assert_eq!(
        mypc_sec.get("client_secret").map(String::as_str),
        Some(gsec.as_str())
    );
    assert!(!mypc_sec.contains_key("token"));

    let fresh_conf = upsert_rclone_mypc_oauth_ini("", &gid, &gsec, true);
    let fresh_sec = parse_rclone_ini_section(&fresh_conf, "MYPC").unwrap().unwrap();
    assert_eq!(
        fresh_sec.get("root_folder_id").map(String::as_str),
        Some(MYPC_ROOT_ID)
    );
    assert_eq!(fresh_sec.get("client_id").map(String::as_str), Some(gid.as_str()));

    // Asymmetric 5-rule sync planner
    let e = |size, mtime| SyncEntry { size, mtime };
    let mut local = BTreeMap::new();
    let mut drive = BTreeMap::new();
    let mut prev_l = BTreeMap::new();
    let mut prev_d = BTreeMap::new();
    let mut prev_del = BTreeMap::new();

    // 1. New on PC -> upload
    local.insert("new_pc.txt".into(), e(10, 100.0));
    // 2. New on Drive -> download
    drive.insert("new_drive.txt".into(), e(20, 100.0));
    // 3. Deleted on PC -> keep on Drive via tombstone (0, 5)
    prev_l.insert("del_pc.txt".into(), e(30, 100.0));
    prev_d.insert("del_pc.txt".into(), e(30, 100.0));
    drive.insert("del_pc.txt".into(), e(30, 100.0));
    // 3b. Previously tombstoned & unchanged on Drive -> stays tombstoned (NOT re-downloaded)
    prev_del.insert("tomb_same.txt".into(), e(40, 100.0));
    drive.insert("tomb_same.txt".into(), e(40, 100.0));
    // 3c. Previously tombstoned & updated on Drive -> re-downloaded
    prev_del.insert("tomb_updated.txt".into(), e(40, 100.0));
    drive.insert("tomb_updated.txt".into(), e(45, 200.0));
    // 4. Deleted on Drive -> archive local & delete locally (0, 0)
    prev_l.insert("del_drive.txt".into(), e(50, 100.0));
    prev_d.insert("del_drive.txt".into(), e(50, 100.0));
    local.insert("del_drive.txt".into(), e(50, 100.0));
    // 5. Simultaneous conflict where local is newer -> preserve Drive loser & upload local
    prev_l.insert("conf.md".into(), e(10, 100.0));
    prev_d.insert("conf.md".into(), e(10, 100.0));
    local.insert("conf.md".into(), e(12, 300.0));
    drive.insert("conf.md".into(), e(15, 250.0));

    let plan = plan_mypc_actions(&local, &drive, &prev_l, &prev_d, &prev_del);
    assert_eq!(plan.uploads, vec!["conf.md", "new_pc.txt"]);
    assert_eq!(plan.downloads, vec!["new_drive.txt", "tomb_updated.txt"]);
    assert_eq!(plan.local_deletes, vec!["del_drive.txt"]);
    assert_eq!(plan.archive_local, vec!["del_drive.txt"]);
    assert_eq!(plan.archive_drive, vec!["conf.md"]);
    assert_eq!(
        plan.conflicts_drive_loser,
        vec![("conf.md".into(), "conf.conflict1.md".into())]
    );
    assert!(plan.has_mutations());
    assert!(plan.new_deleted.contains_key("del_pc.txt"));
    assert!(plan.new_deleted.contains_key("tomb_same.txt"));
    assert!(!plan.new_deleted.contains_key("tomb_updated.txt"));

    // Clean no-op sync must report has_mutations() == false (avoids duplicate remote rescan)
    let noop_plan = plan_mypc_actions(&prev_l, &prev_d, &prev_l, &prev_d, &prev_del);
    assert!(!noop_plan.has_mutations());

    // Single-root bulk rclone lsjson partitioning preserves markers & child exclusions
    let bulk_json = r#"[
        {"Path":"media/.mypc-access","Size":0,"ModTime":"2026-12-05T07:00:00Z","IsDir":false},
        {"Path":"media/photo.jpg","Size":512,"ModTime":"2026-12-05T07:00:00Z","IsDir":false},
        {"Path":"media/music/nested.mp3","Size":99,"ModTime":"2026-12-05T07:00:00Z","IsDir":false},
        {"Path":"documents/.mypc-access","Size":0,"ModTime":"2026-12-05T07:00:00Z","IsDir":false},
        {"Path":"documents/Codex/a/b/work/tmp.txt","Size":10,"ModTime":"2026-12-05T07:00:00Z","IsDir":false},
        {"Path":"documents/note.md","Size":42,"ModTime":"2026-12-05T07:00:00Z","IsDir":false},
        {"Path":"other/ignored.txt","Size":1,"ModTime":"2026-12-05T07:00:00Z","IsDir":false}
    ]"#;
    let excluded_map = BTreeMap::from([
        ("media".to_string(), vec!["music".to_string()]),
        ("documents".to_string(), vec!["templates".to_string()]),
    ]);
    let partitioned =
        parse_bulk_remote_lsjson(bulk_json, &["media", "documents"], &excluded_map).unwrap();
    assert!(partitioned["media"].1);
    assert!(partitioned["media"].0.contains_key("photo.jpg"));
    assert!(!partitioned["media"].0.contains_key("music/nested.mp3"));
    assert!(partitioned["documents"].1);
    assert!(partitioned["documents"].0.contains_key("note.md"));
    assert!(!partitioned["documents"].0.contains_key("Codex/a/b/work/tmp.txt"));

    // Codex exclusion, conflict numbering, canonical path, RFC3339, INI, bisync listing
    assert!(codex_generated("documents", "Codex/a/b/work/file.txt"));
    assert!(!codex_generated("media", "Codex/a/b/work/file.txt"));
    let existing = BTreeSet::from(["dir/a.conflict1.txt".to_string()]);
    assert_eq!(conflict_name("dir/a.txt", &existing), "dir/a.conflict2.txt");
    assert_eq!(canonical_bisync_path("/home/asyraf/media/"), "home_asyraf_media");

    let t_utc = parse_rclone_rfc3339("2026-12-05T07:00:00.123456789Z").unwrap();
    let t_wib = parse_rclone_rfc3339("2026-12-05T14:00:00.123456789+07:00").unwrap();
    assert!((t_utc - t_wib).abs() < 0.001);
    assert_eq!(format_utc_stamp_from_unix(0, 42), "19700101T000000.000042Z");

    let ini = format!("[MYPC]\ntype = drive\nroot_folder_id = {MYPC_ROOT_ID}\ntoken = {{\"a\":1}}\n");
    let sec = parse_rclone_ini_section(&ini, "MYPC").unwrap().unwrap();
    assert_eq!(sec.get("type").map(String::as_str), Some("drive"));

    let listing = "# bisync listing v1 2026-12-05\n- 123 - - 2026-12-05T07:00:00Z \"sub/note.txt\"\n- -1 - - - \"dir\"\n";
    let parsed_lst = parse_bisync_listing(listing).unwrap();
    assert_eq!(parsed_lst.len(), 1);
    assert_eq!(parsed_lst["sub/note.txt"].size, 123);

    // Tempdir local_path, watch_paths deduplication, and atomic snapshot round-trip
    let tmp = std::env::temp_dir().join(format!("blueprint-mypc-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("media/music")).unwrap();
    std::fs::create_dir_all(tmp.join("documents/templates")).unwrap();
    assert_eq!(local_path(&tmp, "music").unwrap(), tmp.join("media/music"));
    let watched = watch_paths(&tmp).unwrap();
    assert!(watched.contains(&tmp.join("media")));
    assert!(!watched.contains(&tmp.join("media/music")));
    assert!(watched.contains(&tmp.join("documents")));
    assert!(!watched.contains(&tmp.join("documents/templates")));

    // Dual-location conflict guard
    std::fs::create_dir_all(tmp.join("music")).unwrap();
    assert!(local_path(&tmp, "music").is_err());

    let pair_state = tmp.join("state/media");
    std::fs::create_dir_all(&pair_state).unwrap();
    save_snapshot(&pair_state, "media", &local, &drive, &plan.new_deleted).unwrap();
    let loaded = load_snapshot(&pair_state, "media").unwrap().unwrap();
    assert_eq!(loaded.local.len(), local.len());
    assert_eq!(loaded.drive.len(), drive.len());
    assert_eq!(loaded.local_deleted.len(), plan.new_deleted.len());
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn mypc_sync_ai_history_stage_allowlist_sqlite_cooldown_and_restore_roundtrip() {
    use blueprint_adapters::native::mypc_sync::{restore_ai_history, stage_ai_history};
    use blueprint_domain::sync::{
        is_safe_ai_history_rel, parse_mypc_args, should_restore_file, should_stage_file,
        should_stage_sqlite, MypcAction, SyncEntry, AI_HISTORY_SQLITE_COOLDOWN_SECS,
        AI_HISTORY_SUBDIR,
    };
    use std::os::unix::fs::symlink;
    use std::process::Command;

    assert_eq!(
        parse_mypc_args(&["stage-ai".into()]).unwrap(),
        MypcAction::StageAi
    );
    assert_eq!(
        parse_mypc_args(&["restore-ai".into()]).unwrap(),
        MypcAction::RestoreAi { force: false }
    );
    assert_eq!(
        parse_mypc_args(&["restore-ai".into(), "--force".into()]).unwrap(),
        MypcAction::RestoreAi { force: true }
    );
    assert!(parse_mypc_args(&["restore-ai".into(), "--unknown".into()]).is_err());

    assert!(is_safe_ai_history_rel("sessions/2026/12/chat.jsonl"));
    assert!(is_safe_ai_history_rel(
        "brain/conv-1/.system_generated/logs/transcript.jsonl"
    ));
    assert!(!is_safe_ai_history_rel("brain/conv-1/scratch/temp.bin"));
    assert!(!is_safe_ai_history_rel(
        "brain/conv-1/.tempmediaStorage/img.png"
    ));
    assert!(!is_safe_ai_history_rel(
        "brain/conv-1/.system_generated/steps/1/output.txt"
    ));
    assert!(!is_safe_ai_history_rel(
        "brain/conv-1/.system_generated/logs/chunks/transcript/00000000.jsonl"
    ));
    assert!(!is_safe_ai_history_rel("auth.json"));
    assert!(!is_safe_ai_history_rel("sub/antigravity-oauth-token"));
    assert!(!is_safe_ai_history_rel("brain/nested/.env"));
    assert!(!is_safe_ai_history_rel("state_5.sqlite-wal"));
    assert!(!is_safe_ai_history_rel("state_5.sqlite-shm"));
    assert!(!is_safe_ai_history_rel("memories.lock"));
    assert!(!is_safe_ai_history_rel("../escape.txt"));

    let e = |size, mtime| SyncEntry { size, mtime };
    assert!(should_stage_file(e(10, 100.0), None));
    assert!(!should_stage_file(e(10, 100.0), Some(e(10, 101.0))));
    assert!(!should_stage_file(e(10, 100.0), Some(e(20, 200.0))));
    assert!(should_stage_file(e(20, 200.0), Some(e(10, 100.0))));

    assert!(should_stage_sqlite(100.0, None, 100.0, 900.0));
    assert!(!should_stage_sqlite(100.0, Some(100.0), 1000.0, 900.0));
    assert!(!should_stage_sqlite(150.0, Some(100.0), 200.0, 900.0));
    assert!(should_stage_sqlite(150.0, Some(100.0), 1001.0, 900.0));

    assert!(should_restore_file(e(10, 100.0), None, false));
    assert!(!should_restore_file(e(10, 100.0), Some(e(20, 200.0)), false));
    assert!(should_restore_file(e(10, 100.0), Some(e(20, 200.0)), true));

    let base = std::env::temp_dir().join(format!(
        "blueprint-mypc-ai-history-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&base);
    let src_home = base.join("pc-a");
    let tools = src_home.join("projects/.tools");
    std::fs::create_dir_all(src_home.join("documents")).unwrap();
    std::fs::create_dir_all(tools.join("codex/sessions/2026/12")).unwrap();
    std::fs::create_dir_all(tools.join("codex/memories")).unwrap();
    std::fs::create_dir_all(tools.join("codex/cache")).unwrap();
    std::fs::create_dir_all(tools.join("claude/projects/-home-asyraf-proj")).unwrap();
    std::fs::create_dir_all(tools.join("claude/downloads")).unwrap();
    std::fs::create_dir_all(tools.join("gemini/antigravity-cli/brain/conv-1/.system_generated/logs"))
        .unwrap();
    std::fs::create_dir_all(tools.join("gemini/antigravity-cli/conversations")).unwrap();
    std::fs::create_dir_all(tools.join("gemini/antigravity-cli/cache")).unwrap();
    std::fs::create_dir_all(tools.join("gemini/antigravity/brain/desk-1")).unwrap();
    std::fs::create_dir_all(tools.join("gemini/antigravity/conversations")).unwrap();
    std::fs::create_dir_all(tools.join("gemini/antigravity/bin")).unwrap();

    // Mirror live symlinked tool roots (`~/.codex`, `~/.claude`, `~/.gemini`).
    symlink(tools.join("codex"), src_home.join(".codex")).unwrap();
    symlink(tools.join("claude"), src_home.join(".claude")).unwrap();
    symlink(tools.join("gemini"), src_home.join(".gemini")).unwrap();

    // Seed allowlisted history + credentials + junk + inner symlink.
    std::fs::write(
        tools.join("codex/sessions/2026/12/rollout-1.jsonl"),
        "{\"role\":\"user\",\"text\":\"halo\"}\n",
    )
    .unwrap();
    std::fs::write(tools.join("codex/memories/mem.md"), "# mem\n").unwrap();
    std::fs::write(tools.join("codex/history.jsonl"), "{\"ts\":1}\n").unwrap();
    std::fs::write(tools.join("codex/auth.json"), "{\"token\":\"SECRET\"}\n").unwrap();
    std::fs::write(tools.join("codex/cache/junk.bin"), "junk").unwrap();
    std::fs::write(tools.join("codex/thread_history_1.sqlite"), "derived-cache").unwrap();
    std::fs::write(tools.join("codex/logs_2.sqlite"), "logs").unwrap();

    let codex_db = tools.join("codex/state_5.sqlite");
    let st = Command::new("sqlite3")
        .arg(&codex_db)
        .arg("PRAGMA journal_mode=WAL; CREATE TABLE threads(id TEXT PRIMARY KEY); INSERT INTO threads VALUES('t1');")
        .status()
        .unwrap();
    assert!(st.success());

    std::fs::write(
        tools.join("claude/projects/-home-asyraf-proj/sess-1.jsonl"),
        "{\"msg\":\"claude\"}\n",
    )
    .unwrap();
    std::fs::write(tools.join("claude/downloads/junk.zip"), "junk").unwrap();

    std::fs::write(
        tools.join("gemini/antigravity-cli/brain/conv-1/.system_generated/logs/transcript.jsonl"),
        "{\"msg\":\"agy-cli\"}\n",
    )
    .unwrap();
    std::fs::write(
        tools.join("gemini/antigravity-cli/conversations/conv-1.pb"),
        b"pb-bytes",
    )
    .unwrap();
    std::fs::write(
        tools.join("gemini/antigravity-cli/antigravity-oauth-token"),
        "SECRET-OAUTH",
    )
    .unwrap();
    std::fs::write(
        tools.join("gemini/antigravity-cli/cache/junk.dat"),
        "cache",
    )
    .unwrap();
    symlink(
        tools.join("codex/auth.json"),
        tools.join("gemini/antigravity-cli/brain/conv-1/leak-link"),
    )
    .unwrap();

    std::fs::write(
        tools.join("gemini/antigravity/brain/desk-1/notes.md"),
        "# desktop\n",
    )
    .unwrap();
    std::fs::write(
        tools.join("gemini/antigravity/conversations/desk-1.pb"),
        b"desk-pb",
    )
    .unwrap();
    std::fs::write(tools.join("gemini/antigravity/bin/huge"), "bin").unwrap();

    let t0 = 2_000_000_000.0;
    let s1 = stage_ai_history(&src_home, Some(t0)).unwrap();
    assert!(s1.files_copied >= 7, "expected staged files, got {s1:?}");
    assert_eq!(s1.sqlite_copied, 1);
    assert_eq!(s1.warnings, 0);

    let staged = src_home.join("documents").join(AI_HISTORY_SUBDIR);
    assert!(staged.join("README.txt").is_file());
    assert!(staged.join("codex/sessions/2026/12/rollout-1.jsonl").is_file());
    assert!(staged.join("codex/memories/mem.md").is_file());
    assert!(staged.join("codex/history.jsonl").is_file());
    assert!(staged.join("codex/state_5.sqlite").is_file());
    assert!(staged.join("claude/projects/-home-asyraf-proj/sess-1.jsonl").is_file());
    assert!(staged
        .join("agy-cli/brain/conv-1/.system_generated/logs/transcript.jsonl")
        .is_file());
    assert!(staged.join("agy-cli/conversations/conv-1.pb").is_file());
    assert!(staged.join("agy-desktop/brain/desk-1/notes.md").is_file());
    assert!(staged.join("agy-desktop/conversations/desk-1.pb").is_file());

    // Strict allowlist verification: zero credentials, zero junk/cache, zero symlinks.
    assert!(!staged.join("codex/auth.json").exists());
    assert!(!staged.join("codex/cache").exists());
    assert!(!staged.join("codex/thread_history_1.sqlite").exists());
    assert!(!staged.join("codex/logs_2.sqlite").exists());
    assert!(!staged.join("claude/downloads").exists());
    assert!(!staged.join("agy-cli/antigravity-oauth-token").exists());
    assert!(!staged.join("agy-cli/cache").exists());
    assert!(!staged.join("agy-cli/brain/conv-1/leak-link").exists());
    assert!(!staged.join("agy-desktop/bin").exists());

    // Idempotent second run (1 minute later): 0 writes.
    let s2 = stage_ai_history(&src_home, Some(t0 + 60.0)).unwrap();
    assert_eq!(s2.files_copied, 0);
    assert_eq!(s2.sqlite_copied, 0);

    // Update SQLite inside cooldown window -> throttled; after cooldown -> refreshed.
    let st2 = Command::new("sqlite3")
        .arg(&codex_db)
        .arg("INSERT INTO threads VALUES('t2');")
        .status()
        .unwrap();
    assert!(st2.success());
    let s3 = stage_ai_history(&src_home, Some(t0 + 120.0)).unwrap();
    assert_eq!(s3.sqlite_copied, 0, "cooldown should throttle active sqlite");

    // Bump source mtime slightly past t0 so modified DB triggers after cooldown.
    let future_mtime = std::time::UNIX_EPOCH + std::time::Duration::from_secs(2_000_000_500);
    std::fs::OpenOptions::new()
        .write(true)
        .open(&codex_db)
        .unwrap()
        .set_modified(future_mtime)
        .unwrap();
    let s4 = stage_ai_history(&src_home, Some(t0 + AI_HISTORY_SQLITE_COOLDOWN_SECS + 5.0)).unwrap();
    assert_eq!(s4.sqlite_copied, 1);

    // Simulate brand-new PC restore from Drive (`documents/ai-history`), preserving new PC auth.
    let dst_home = base.join("pc-b");
    std::fs::create_dir_all(dst_home.join(".codex")).unwrap();
    std::fs::create_dir_all(dst_home.join(".gemini/antigravity-cli")).unwrap();
    std::fs::write(dst_home.join(".codex/auth.json"), "{\"token\":\"NEW-PC\"}\n").unwrap();
    std::fs::write(
        dst_home.join(".gemini/antigravity-cli/antigravity-oauth-token"),
        "NEW-PC-OAUTH",
    )
    .unwrap();
    // Copy staged folder onto PC B's documents (simulating Drive download).
    std::fs::create_dir_all(dst_home.join("documents")).unwrap();
    let cp = Command::new("cp")
        .args([
            "-a",
            staged.to_str().unwrap(),
            dst_home.join("documents/ai-history").to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(cp.success());

    let r1 = restore_ai_history(&dst_home, false).unwrap();
    assert!(r1.files_copied >= 7, "expected restored files, got {r1:?}");
    assert_eq!(r1.sqlite_copied, 1);
    assert_eq!(
        std::fs::read_to_string(dst_home.join(".codex/auth.json")).unwrap(),
        "{\"token\":\"NEW-PC\"}\n"
    );
    assert_eq!(
        std::fs::read_to_string(dst_home.join(".gemini/antigravity-cli/antigravity-oauth-token"))
            .unwrap(),
        "NEW-PC-OAUTH"
    );
    assert!(dst_home
        .join(".codex/sessions/2026/12/rollout-1.jsonl")
        .is_file());
    assert!(dst_home
        .join(".claude/projects/-home-asyraf-proj/sess-1.jsonl")
        .is_file());
    assert!(dst_home
        .join(".gemini/antigravity-cli/conversations/conv-1.pb")
        .is_file());
    assert!(dst_home
        .join(".gemini/antigravity/conversations/desk-1.pb")
        .is_file());

    let out = Command::new("sqlite3")
        .args([
            "-readonly",
            dst_home.join(".codex/state_5.sqlite").to_str().unwrap(),
            "PRAGMA integrity_check; SELECT count(*) FROM threads;",
        ])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("ok\n2"), "unexpected sqlite check: {stdout}");

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn captions_domain_wav_base64_and_native_libfvad_vad_have_parity() {
    use blueprint_adapters::native::captions::{has_speech, VoiceActivity};
    use blueprint_domain::ai::{
        base64_encode, build_wav_pcm16_mono, is_blocked_dictation_wm_class, is_terminal_wm_class,
        normalize_whisper_text, parse_captions_args, pcm16_is_audible, pcm16_level_percent,
        shortcut_label, trim_trailing_silence_pcm16, whisper_cli_args, whisper_cli_args_with_gpu,
        CaptionsAction, CAPTIONS_RATE,
    };

    assert_eq!(parse_captions_args(&[]).unwrap(), CaptionsAction::Help);
    assert!(parse_captions_args(&["on".into(), "en".into()]).is_err());
    assert_eq!(
        parse_captions_args(&["dikte".into(), "toggle".into()]).unwrap(),
        CaptionsAction::DictateToggle
    );
    assert_eq!(
        parse_captions_args(&["dikte".into(), "verify".into()]).unwrap(),
        CaptionsAction::DictateVerify
    );
    assert_eq!(shortcut_label("dikte"), Some("Dikte suara AI"));
    assert!(parse_captions_args(&["dikte".into(), "bogus".into()]).is_err());

    let silence = vec![0u8; 320 * 25];
    assert!(!pcm16_is_audible(&silence));
    assert_eq!(pcm16_level_percent(&silence), 0);
    let loud: Vec<u8> = (0..160)
        .flat_map(|_| 4000i16.to_le_bytes())
        .collect();
    assert!(pcm16_is_audible(&loud));
    assert!(pcm16_level_percent(&loud) > 30);

    let mut padded = Vec::new();
    for _ in 0..10 {
        padded.extend_from_slice(&loud);
    }
    padded.extend_from_slice(&vec![0u8; 1600 * 100]); // 5 seconds trailing silence
    let trimmed = trim_trailing_silence_pcm16(&padded, 8000);
    assert!(trimmed.len() < 16_000 && trimmed.len() >= loud.len() * 10);

    let wav = build_wav_pcm16_mono(CAPTIONS_RATE, &loud);
    assert_eq!(&wav[0..4], b"RIFF");
    assert_eq!(&wav[8..12], b"WAVE");
    assert_eq!(&wav[36..40], b"data");
    assert_eq!(wav.len(), 44 + loud.len());

    assert_eq!(base64_encode(b"hello world"), "aGVsbG8gd29ybGQ=");
    assert!(is_blocked_dictation_wm_class("keepassxc"));
    assert!(!is_blocked_dictation_wm_class("alacritty"));
    assert!(is_terminal_wm_class("alacritty"));
    assert_eq!(normalize_whisper_text("  halo   dunia\n"), "halo dunia");
    assert_eq!(
        normalize_whisper_text(" [BLANK_AUDIO] halo (musik) dunia "),
        "halo dunia"
    );
    assert_eq!(normalize_whisper_text("[BLANK_AUDIO]"), "");
    assert!(whisper_cli_args("/m.bin", true).contains(&"-tr".to_string()));
    assert!(!whisper_cli_args("/m.bin", false).contains(&"-tr".to_string()));
    assert!(!whisper_cli_args_with_gpu("/m.bin", false, true).contains(&"-ng".to_string()));
    assert!(whisper_cli_args_with_gpu("/m.bin", false, false).contains(&"-ng".to_string()));

    // Native libfvad.so.0 RAII FFI check (when installed on host)
    if let Ok(vad) = VoiceActivity::new(CAPTIONS_RATE, 2) {
        assert!(!vad.process_frame_10ms(&[0u8; 320]).unwrap());
        assert!(!has_speech(&silence).unwrap());
    }
}

#[test]
fn camera_domain_parsing_and_native_opencv_kernel_have_parity() {
    use blueprint_domain::ai::{
        next_camera_shortcut_level, parse_camera_args, CameraAction, CameraBlurLevel, CameraTarget,
    };

    assert_eq!(
        parse_camera_args(&[]).unwrap(),
        CameraAction::Status(CameraTarget::Blur)
    );
    for args in [
        vec!["on".into()],
        vec!["on".into(), "1".into()],
        vec!["1".into()],
    ] {
        assert_eq!(
            parse_camera_args(&args).unwrap(),
            CameraAction::Set {
                target: CameraTarget::Blur,
                enabled: true,
                blur_level: Some(CameraBlurLevel::Soft),
            }
        );
    }
    for args in [vec!["on".into(), "2".into()], vec!["2".into()]] {
        assert_eq!(
            parse_camera_args(&args).unwrap(),
            CameraAction::Set {
                target: CameraTarget::Blur,
                enabled: true,
                blur_level: Some(CameraBlurLevel::Strong),
            }
        );
    }
    for args in [vec!["off".into()], vec!["0".into()]] {
        assert_eq!(
            parse_camera_args(&args).unwrap(),
            CameraAction::Set {
                target: CameraTarget::Blur,
                enabled: false,
                blur_level: None,
            }
        );
    }
    assert_eq!(
        parse_camera_args(&["bingkai".into(), "on".into()]).unwrap(),
        CameraAction::Set {
            target: CameraTarget::Framing,
            enabled: true,
            blur_level: None,
        }
    );
    assert_eq!(
        parse_camera_args(&["mata".into(), "off".into()]).unwrap(),
        CameraAction::Set {
            target: CameraTarget::Eye,
            enabled: false,
            blur_level: None,
        }
    );
    for args in [
        vec!["layar".into()],
        vec!["layar".into(), "on".into()],
        vec!["screen".into()],
        vec!["screen".into(), "on".into()],
    ] {
        assert_eq!(
            parse_camera_args(&args).unwrap(),
            CameraAction::Set {
                target: CameraTarget::Screen,
                enabled: true,
                blur_level: None,
            }
        );
    }
    assert_eq!(
        parse_camera_args(&["layar".into(), "off".into()]).unwrap(),
        CameraAction::Set {
            target: CameraTarget::Screen,
            enabled: false,
            blur_level: None,
        }
    );
    assert_eq!(
        parse_camera_args(&["layar".into(), "status".into()]).unwrap(),
        CameraAction::Status(CameraTarget::Screen)
    );
    assert_eq!(
        parse_camera_args(&["_verify-model".into()]).unwrap(),
        CameraAction::VerifyModel
    );
    assert!(parse_camera_args(&["on".into(), "3".into()]).is_err());
    assert!(parse_camera_args(&["3".into()]).is_err());
    assert!(parse_camera_args(&["bingkai".into(), "2".into()]).is_err());
    assert!(parse_camera_args(&["bingkai".into(), "start".into()]).is_err());
    assert!(parse_camera_args(&["mata".into(), "stop".into()]).is_err());
    assert_eq!(CameraTarget::Blur.prefix(), "AI_CAMERA");
    assert_eq!(CameraTarget::Framing.prefix(), "AI_FRAMING");
    assert_eq!(CameraTarget::Eye.prefix(), "AI_EYE");
    assert_eq!(CameraTarget::Screen.prefix(), "AI_SCREEN");

    // Pure-Rust PPM P6 parser + 16:10 -> 16:9 letterbox RGB->BGR scaler contract.
    {
        use blueprint_adapters::native::camera::{fit_rgb24_letterbox_to_bgr24, parse_ppm_p6};
        let mut ppm = b"P6\n4 2\n255\n".to_vec();
        // 4x2 pure red (R=250, G=10, B=20)
        for _ in 0..8 {
            ppm.extend_from_slice(&[250, 10, 20]);
        }
        let (pw, ph, rgb) = parse_ppm_p6(&ppm).expect("valid PPM P6");
        assert_eq!((pw, ph), (4, 2));
        let mut dst = vec![99u8; 8 * 8 * 3];
        fit_rgb24_letterbox_to_bgr24(rgb, pw, ph, &mut dst, 8, 8).unwrap();
        // Top margin row (y=0) must be pure black letterbox; center row (y=4) must be BGR=(20,10,250).
        assert_eq!(&dst[0..3], &[0, 0, 0]);
        let mid = (4 * 8 + 4) * 3;
        assert_eq!(&dst[mid..mid + 3], &[20, 10, 250]);
    }

    // Rolling-release-safe ZapFast custom binary resolver contract (symlink vs stock fallback).
    {
        use blueprint_adapters::native::maintenance::zapfast::resolve_binary;
        use std::os::unix::fs::{symlink, PermissionsExt};
        let tmp = std::env::temp_dir().join(format!("bp-zapfast-resolve-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        assert_eq!(resolve_binary(&tmp), std::path::PathBuf::from("/usr/bin/zapfast"));
        let store = tmp.join(".local/lib/blueprint/zapfast");
        std::fs::create_dir_all(&store).unwrap();
        let bin = store.join("zapfast-0.22.2");
        std::fs::write(&bin, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755)).unwrap();
        symlink("zapfast-0.22.2", store.join("current")).unwrap();
        assert_eq!(resolve_binary(&tmp), store.join("current"));
        let _ = std::fs::remove_dir_all(&tmp);
    }

    // Copilot+C 3-stage cycle: RAW -> Blur 1 (Halus) -> Blur 2 (Brutal) -> RAW.
    assert_eq!(
        next_camera_shortcut_level(false, CameraBlurLevel::Soft, false),
        Some(CameraBlurLevel::Soft)
    );
    assert_eq!(
        next_camera_shortcut_level(true, CameraBlurLevel::Soft, false),
        Some(CameraBlurLevel::Strong)
    );
    assert_eq!(
        next_camera_shortcut_level(true, CameraBlurLevel::Strong, false),
        None
    );
    assert_eq!(
        next_camera_shortcut_level(false, CameraBlurLevel::Soft, true),
        None
    );

    // End-to-end native C++ OpenCV5 TFLite + YuNet ONNX + MediaPipe C API kernel probe (modes 1 & 2)
    let repo_cam =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../desired/host/zenbook/camera");
    let blur_m = repo_cam.join("selfie_segmenter_landscape.tflite");
    let face_m = repo_cam.join("face_detection_yunet_2023mar.onnx");
    let eye_m = repo_cam.join("face_landmarker.task");
    if blur_m.is_file() && face_m.is_file() && eye_m.is_file() {
        let res = blueprint_adapters::native::camera::probe_ml_kernels(&blur_m, &face_m, &eye_m);
        if let Err(err) = res {
            // Allow CI hosts without opencv5 to skip gracefully; fail loudly if opencv5 is linked!
            assert!(
                err.to_string().contains("tanpa OpenCV5"),
                "native camera ML kernel failed: {err}"
            );
        }
    }
}

#[test]
fn daily_os_logs_retention_prunes_yesterday_and_preserves_today() {
    use blueprint_adapters::native::logging::{prune_past_os_logs, FileLogAdapter};
    use blueprint_domain::helpme::render_guides;
    use blueprint_domain::logging::{is_past_daily_log, parse_daily_log_date};
    use blueprint_domain::{LogEvent, LogLevel};
    use blueprint_ports::LogPort;

    assert_eq!(parse_daily_log_date("2026-12-05.log"), Some("2026-12-05"));
    assert_eq!(parse_daily_log_date("today.log"), None);
    assert!(is_past_daily_log("2026-12-04.log", "2026-12-05"));
    assert!(is_past_daily_log("2025-11-30.log", "2026-12-05"));
    assert!(!is_past_daily_log("2026-12-05.log", "2026-12-05"));
    assert!(!is_past_daily_log("2026-12-06.log", "2026-12-05"));
    assert!(!is_past_daily_log("today.log", "2026-12-05"));

    // helpme must surface `blueprint logs --help` and Camera AI controls
    let guides = render_guides();
    assert!(guides.contains("blueprint logs --help"));
    assert!(guides.contains("KAMERA AI"));
    assert!(guides.contains("ai bingkai [on|off]"));
    assert!(guides.contains("ai mata [on|off]"));

    let tmp = std::env::temp_dir().join(format!("blueprint-oslogs-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // Seed old logs + today's log + today.log symlink
    std::fs::write(tmp.join("2026-12-03.log"), "[ARCH-C/SYS] old1\n").unwrap();
    std::fs::write(tmp.join("2026-12-04.log"), "[RUST/ERROR] old2\n").unwrap();
    std::fs::write(tmp.join("2026-12-05.log"), "[RUST/ERROR] today_entry\n").unwrap();
    std::os::unix::fs::symlink("2026-12-05.log", tmp.join("today.log")).unwrap();

    // Preview does not delete anything
    let (prev_cnt, prev_bytes) = prune_past_os_logs(&tmp, "2026-12-05", false);
    assert_eq!(prev_cnt, 2);
    assert!(prev_bytes > 0);
    assert!(tmp.join("2026-12-04.log").is_file());

    // Apply deletes strictly yesterday-and-older while preserving today and symlink
    let (del_cnt, del_bytes) = prune_past_os_logs(&tmp, "2026-12-05", true);
    assert_eq!(del_cnt, 2);
    assert_eq!(del_bytes, prev_bytes);
    assert!(!tmp.join("2026-12-03.log").exists());
    assert!(!tmp.join("2026-12-04.log").exists());
    assert!(tmp.join("2026-12-05.log").is_file());
    assert!(tmp.join("today.log").is_symlink());

    // Daily FileLogAdapter records Rust events and tails without duplicating symlink
    let logger = FileLogAdapter::with_dir(tmp.clone());
    logger.record(&LogEvent::now(
        LogLevel::Error,
        "power",
        "vram",
        "simulated error",
    ));
    let lines = logger.tail(20).unwrap();
    assert!(lines.iter().any(|l| l.contains("[RUST/ERROR] [power/vram] simulated error")));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn taskfirst_feedback_adapts_probes_reduces_and_releases_on_idle() {
    use blueprint_domain::network::{TaskfirstFeedback, TaskfirstFeedbackAction};

    let mut fb = TaskfirstFeedback::default();
    // Learn idle baseline RTT = 5.0ms
    let rate = fb.observe(0.0, Some((0, 0)), Some(300.0));
    assert_eq!(rate, 0.0);
    let (act, _) = fb.update(0.0, Some(5.0), rate, Some(300.0));
    assert_eq!(act, TaskfirstFeedbackAction::Unchanged);
    assert_eq!(fb.baseline_ms, Some(5.0));

    // High traffic (>=3 Mbps) + elevated RTT (>17ms) twice after cooldown enters probe
    let rate1 = fb.observe(10.0, Some((50_000_000, 0)), Some(300.0));
    assert!(rate1 > 10.0);
    let (a1, _) = fb.update(10.0, Some(30.0), rate1, Some(300.0));
    assert_eq!(a1, TaskfirstFeedbackAction::Unchanged); // cooldown < 15s

    let rate2 = fb.observe(20.0, Some((100_000_000, 0)), Some(300.0));
    let (a2, r2) = fb.update(20.0, Some(30.0), rate2, Some(300.0));
    assert_eq!(a2, TaskfirstFeedbackAction::Changed);
    assert_eq!(r2, "enter_probe");
    assert!(fb.rate().is_some());

    // Continued high delay reduces cap rate
    let _ = fb.observe(30.0, Some((150_000_000, 0)), Some(300.0));
    let _ = fb.update(30.0, Some(32.0), 40.0, Some(300.0));
    let _ = fb.observe(40.0, Some((200_000_000, 0)), Some(300.0));
    let (a3, r3) = fb.update(40.0, Some(32.0), 40.0, Some(300.0));
    assert_eq!(a3, TaskfirstFeedbackAction::Changed);
    assert_eq!(r3, "reduce_delay");
    let capped = fb.cap_rate.unwrap();
    assert!(capped < 46.0);

    // Idle for >= 45s releases cap
    let _ = fb.observe(41.0, Some((200_000_000, 0)), Some(300.0));
    let (a4, r4) = fb.update(90.0, Some(5.0), 0.0, Some(300.0));
    assert_eq!(a4, TaskfirstFeedbackAction::Changed);
    assert_eq!(r4, "idle_release");
    assert_eq!(fb.rate(), None);
}

#[test]
fn oled_xrandr_parser_validates_baseline_and_rejects_foreign_transform() {
    use blueprint_adapters::native::posix::sha256_hex;
    use blueprint_domain::display::{oled_validate_baseline, parse_xrandr_verbose};

    let edid_lines = (0..8)
        .map(|_| "\t\t00ffffffffffff000000000000000000")
        .collect::<Vec<_>>()
        .join("\n");
    let sample = format!(
        "Screen 0: minimum 320 x 200, current 1920 x 1200, maximum 16384 x 16384\n\
         eDP-1 connected primary 1920x1200+0+0 (0x55) normal (normal left inverted right x axis y axis)\n\
         \tCRTC: 0\n\
         \tTransform: 1.000000 0.000000 0.000000\n\
         \t           0.000000 1.000000 0.000000\n\
         \t           0.000000 0.000000 1.000000\n\
         \t           filter: \n\
         \tEDID:\n\
         {edid_lines}\n"
    );

    let view = parse_xrandr_verbose::<fn(&str) -> DomainResult<Vec<u8>>, _>(
        &sample,
        None,
        sha256_hex,
    )
    .unwrap();
    assert_eq!(view.frame, [1920, 1200]);
    assert_eq!(view.panel.crtc, 0);
    assert!(oled_validate_baseline(&view).is_ok());

    let rotated = sample.replace("normal (", "left (");
    let rot_view = parse_xrandr_verbose::<fn(&str) -> DomainResult<Vec<u8>>, _>(
        &rotated,
        None,
        sha256_hex,
    )
    .unwrap();
    assert!(oled_validate_baseline(&rot_view).is_err());
}

#[test]
fn wifi_smart_scoring_and_confirmation_scans_preserve_contract() {
    use blueprint_adapters::native::wifi_smart::{
        choose_candidate, ApEvidence, ChooseContext, WifiSmartPolicy,
    };
    use blueprint_domain::network::wifi_band_score;
    use std::collections::BTreeMap;

    // 5 GHz strong beats 2.4 GHz strong; weak 5 GHz penalized
    assert!(wifi_band_score(65, 5180) > wifi_band_score(75, 2412));
    assert!(wifi_band_score(40, 5180) < wifi_band_score(60, 2412));
    assert_eq!(wifi_band_score(70, 900), -1000);

    let policy = WifiSmartPolicy::default();
    let cur = ApEvidence {
        uuid: "u-slow".into(),
        ssid: "Wifi jauh".into(),
        bssid: "aa:bb:cc:dd:ee:01".into(),
        signal: 40,
        frequency: 2412,
        security: "wpa-psk|WPA2".into(),
        profile_hash: "h1".into(),
        trusted: true,
        advertised_link_mbps: 72.0,
        metered: Some(false),
        active_path: "/org/nm/1".into(),
        group: Some("home".into()),
        device: "wlan0".into(),
    };
    let fast = ApEvidence {
        uuid: "u-fast".into(),
        ssid: "Wifi deket".into(),
        bssid: "aa:bb:cc:dd:ee:02".into(),
        signal: 75,
        frequency: 5180,
        security: "wpa-psk|WPA2".into(),
        profile_hash: "h2".into(),
        trusted: true,
        advertised_link_mbps: 866.0,
        metered: Some(false),
        active_path: String::new(),
        group: Some("home".into()),
        device: "wlan0".into(),
    };

    let mut state = BTreeMap::new();
    // First scan confirms count=1 (< 2), does not switch yet
    assert!(choose_candidate(
        &cur,
        std::slice::from_ref(&fast),
        &mut state,
        &policy,
        ChooseContext {
            now: 1000.0,
            scan: 1,
            healthy: true,
            wall: 1000.0,
        },
    )
    .is_none());
    // Same scan id does not advance confirmation count
    assert!(choose_candidate(
        &cur,
        std::slice::from_ref(&fast),
        &mut state,
        &policy,
        ChooseContext {
            now: 1005.0,
            scan: 1,
            healthy: true,
            wall: 1005.0,
        },
    )
    .is_none());
    // Distinct second scan advances count=2 -> selects faster trusted peer
    let chosen = choose_candidate(
        &cur,
        &[fast],
        &mut state,
        &policy,
        ChooseContext {
            now: 1020.0,
            scan: 2,
            healthy: true,
            wall: 1020.0,
        },
    );
    assert_eq!(chosen.as_ref().map(|a| a.uuid.as_str()), Some("u-fast"));
}

#[test]
fn vaultwarden_fingerprint_skips_volatile_caches_and_rejects_symlinks() {
    use blueprint_adapters::native::vaultwarden::vaultwarden_fingerprint;

    let tmp = std::env::temp_dir().join(format!("bp-vw-fp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(tmp.join("icon_cache")).unwrap();
    std::fs::create_dir_all(tmp.join("tmp")).unwrap();
    std::fs::write(tmp.join("db.sqlite3"), b"sqlite-v1").unwrap();
    std::fs::write(tmp.join("db.sqlite3-shm"), b"volatile-shm-1").unwrap();
    std::fs::write(tmp.join("icon_cache/a.ico"), b"icon1").unwrap();
    std::fs::write(tmp.join("tmp/work"), b"tmp1").unwrap();

    let fp1 = vaultwarden_fingerprint(&tmp).unwrap();
    // Mutating skipped volatile files keeps fingerprint identical
    std::fs::write(tmp.join("db.sqlite3-shm"), b"volatile-shm-2-changed").unwrap();
    std::fs::write(tmp.join("icon_cache/a.ico"), b"icon2-changed").unwrap();
    std::fs::write(tmp.join("tmp/work"), b"tmp2-changed").unwrap();
    assert_eq!(vaultwarden_fingerprint(&tmp).unwrap(), fp1);

    // Mutating real DB changes fingerprint
    std::fs::write(tmp.join("db.sqlite3"), b"sqlite-v2").unwrap();
    assert_ne!(vaultwarden_fingerprint(&tmp).unwrap(), fp1);

    // Symlink inside vault data is strictly rejected
    std::os::unix::fs::symlink("/etc/hostname", tmp.join("evil-link")).unwrap();
    assert!(vaultwarden_fingerprint(&tmp).is_err());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn smart_media_device_context_split_routing_overrides_and_filter_chains_work() {
    use blueprint_adapters::native::camera::bgr24_to_i420_pure;
    use blueprint_domain::media::{
        build_mic_ai_filter_conf, build_spatial_filter_conf,
        build_speaker_oem_filter_conf, classify_input_device, classify_output_device,
        parse_media_args, plan_media_routing, AudioOverrideMode, CaptureStreamInfo,
        InputDeviceKind, InputTarget, MediaAction, MediaOverrides, MicPreset, OutputDeviceKind,
        OutputTarget, PlaybackStreamInfo, StreamIntent, ToggleOverride, X11WindowInfo,
        LAPTOP_ALSA_SINK, LAPTOP_ALSA_SOURCE,
    };

    // 1. Device classification: Speaker vs 3.5mm Jack vs BT A2DP vs BT HFP vs RAW External
    assert_eq!(
        classify_output_device(LAPTOP_ALSA_SINK, "analog-output-speaker", 2, "", ""),
        OutputDeviceKind::LaptopSpeaker
    );
    assert_eq!(
        classify_output_device(LAPTOP_ALSA_SINK, "analog-output-headphones", 2, "", ""),
        OutputDeviceKind::WiredJack
    );
    assert_eq!(
        classify_output_device(
            "bluez_output.A8_99_DC_5F_79_C9.1",
            "headset-output",
            2,
            "headset",
            "a2dp-sink"
        ),
        OutputDeviceKind::BluetoothA2dp
    );
    assert_eq!(
        classify_output_device(
            "bluez_output.A8_99_DC_5F_79_C9.1",
            "headset-output",
            1,
            "headset",
            "headset-head-unit"
        ),
        OutputDeviceKind::BluetoothHfp
    );
    assert_eq!(
        classify_output_device("alsa_output.pci-0000_63_00.1.hdmi-stereo", "hdmi-output-0", 2, "", ""),
        OutputDeviceKind::RawExternal
    );
    assert_eq!(
        classify_input_device(LAPTOP_ALSA_SOURCE, "analog-input-mic"),
        InputDeviceKind::LaptopMic
    );
    assert_eq!(
        classify_input_device("bluez_input.A8_99_DC_5F_79_C9.0", ""),
        InputDeviceKind::BluetoothMic
    );

    // 2. Simultaneous Spotify + Telegram Call split routing on Wired Jack!
    let spotify = PlaybackStreamInfo {
        index: 10,
        sink_index: 52,
        sink_name: LAPTOP_ALSA_SINK.into(),
        app_name: "Spotify".into(),
        binary: "spotify".into(),
        media_name: "Music".into(),
        media_role: "music".into(),
        node_name: "spotify".into(),
        pid: Some(1001),
        corked: false,
    };
    let tg_play = PlaybackStreamInfo {
        index: 11,
        sink_index: 52,
        sink_name: LAPTOP_ALSA_SINK.into(),
        app_name: "Telegram Desktop".into(),
        binary: "Telegram".into(),
        media_name: "Call".into(),
        media_role: "Phone".into(),
        node_name: "telegram".into(),
        pid: Some(1002),
        corked: false,
    };
    let tg_cap = CaptureStreamInfo {
        index: 20,
        source_index: 53,
        source_name: LAPTOP_ALSA_SOURCE.into(),
        app_name: "Telegram Desktop".into(),
        binary: "Telegram".into(),
        media_name: "Call".into(),
        media_role: "Phone".into(),
        node_name: "telegram".into(),
        pid: Some(1002),
        corked: false,
    };
    let obs_play = PlaybackStreamInfo {
        index: 12,
        sink_index: 52,
        sink_name: LAPTOP_ALSA_SINK.into(),
        app_name: "OBS Studio".into(),
        binary: "obs".into(),
        media_name: "Monitor".into(),
        media_role: "".into(),
        node_name: "obs".into(),
        pid: Some(1003),
        corked: false,
    };

    let ov = MediaOverrides::default();
    let split = plan_media_routing(
        OutputDeviceKind::WiredJack,
        InputDeviceKind::LaptopMic,
        &[spotify.clone(), tg_play.clone(), obs_play.clone()],
        std::slice::from_ref(&tg_cap),
        &[],
        &ov,
    );
    assert!(split.has_active_call && split.has_active_media);
    assert!(split.need_spatial && split.need_mic_ai);
    assert!(!ov.to_json().contains("speaker_anc"));
    assert_eq!(split.sink_routes[0].target, OutputTarget::DspSpatial); // Spotify -> Spatial!
    assert_eq!(split.sink_routes[1].target, OutputTarget::DirectHardware); // Telegram Call -> RAW!
    assert_eq!(split.sink_routes[2].target, OutputTarget::DirectHardware); // OBS -> RAW!
    assert_eq!(split.source_routes[0].target, InputTarget::MicAi); // Telegram mic -> Mic AI!

    // 3. Laptop Speaker routes Spotify to OEM Speaker Tuning, RawExternal routes Spotify to RAW!
    let spk_plan = plan_media_routing(
        OutputDeviceKind::LaptopSpeaker,
        InputDeviceKind::LaptopMic,
        std::slice::from_ref(&spotify),
        &[],
        &[],
        &ov,
    );
    assert!(spk_plan.need_speaker_oem && !spk_plan.need_spatial);
    assert_eq!(spk_plan.sink_routes[0].target, OutputTarget::DspSpeakerOem);

    let ext_plan = plan_media_routing(
        OutputDeviceKind::RawExternal,
        InputDeviceKind::LaptopMic,
        std::slice::from_ref(&spotify),
        &[],
        &[],
        &ov,
    );
    assert!(!ext_plan.need_spatial && !ext_plan.need_speaker_oem);
    assert_eq!(ext_plan.sink_routes[0].target, OutputTarget::DirectHardware);

    // 4. Brave YouTube (Spatial) vs Brave Google Meet with Mic Capture (RAW + Mic AI)
    let brave_play = PlaybackStreamInfo {
        index: 30,
        sink_index: 52,
        sink_name: LAPTOP_ALSA_SINK.into(),
        app_name: "Brave".into(),
        binary: "brave".into(),
        media_name: "Playback".into(),
        media_role: "".into(),
        node_name: "brave".into(),
        pid: Some(2000),
        corked: false,
    };
    let yt_win = X11WindowInfo {
        pid: Some(2000),
        title: "Lo-Fi Radio - YouTube - Brave".into(),
    };
    let yt_plan = plan_media_routing(
        OutputDeviceKind::BluetoothA2dp,
        InputDeviceKind::LaptopMic,
        std::slice::from_ref(&brave_play),
        &[],
        &[yt_win],
        &ov,
    );
    assert_eq!(yt_plan.sink_routes[0].intent, StreamIntent::MusicMedia);
    assert_eq!(yt_plan.sink_routes[0].target, OutputTarget::DspSpatial);

    let brave_cap = CaptureStreamInfo {
        index: 31,
        source_index: 53,
        source_name: LAPTOP_ALSA_SOURCE.into(),
        app_name: "Brave".into(),
        binary: "brave".into(),
        media_name: "Audio Input".into(),
        media_role: "".into(),
        node_name: "brave".into(),
        pid: Some(2000),
        corked: false,
    };
    let meet_win = X11WindowInfo {
        pid: Some(2000),
        title: "Meet - abc-defg-hij - Brave".into(),
    };
    let meet_plan = plan_media_routing(
        OutputDeviceKind::BluetoothA2dp,
        InputDeviceKind::LaptopMic,
        &[brave_play],
        &[brave_cap],
        &[meet_win],
        &ov,
    );
    assert_eq!(meet_plan.sink_routes[0].intent, StreamIntent::Call);
    assert_eq!(meet_plan.sink_routes[0].target, OutputTarget::DirectHardware);
    assert_eq!(meet_plan.source_routes[0].target, InputTarget::MicAi);

    // 5. Manual override wins during active session & expires cleanly when session ends!
    let mut ov_raw = MediaOverrides {
        output: AudioOverrideMode::ForceRaw,
        mic_ai: ToggleOverride::ForceOff,
        scoped_to_call: true,
        scoped_to_media: true,
        saw_call_active: true,
        saw_media_active: true,
        ..MediaOverrides::default()
    };
    let forced = plan_media_routing(
        OutputDeviceKind::WiredJack,
        InputDeviceKind::LaptopMic,
        &[spotify, tg_play],
        &[tg_cap],
        &[],
        &ov_raw,
    );
    assert_eq!(forced.sink_routes[0].target, OutputTarget::DirectHardware);
    assert_eq!(forced.source_routes[0].target, InputTarget::DirectHardware);
    assert!(!forced.expired_call_overrides && !forced.expired_media_overrides);

    let idle = plan_media_routing(
        OutputDeviceKind::WiredJack,
        InputDeviceKind::LaptopMic,
        &[],
        &[],
        &[],
        &ov_raw,
    );
    assert!(idle.expired_call_overrides && idle.expired_media_overrides);
    assert!(!idle.need_spatial && !idle.need_speaker_oem && !idle.need_mic_ai);
    ov_raw.reset_to_auto();
    assert!(!ov_raw.has_any_manual());

    // 6. PipeWire filter-chain config generation & media CLI parsing
    let c_sp = build_spatial_filter_conf("/tmp/kemar.irs", LAPTOP_ALSA_SINK);
    assert!(c_sp.contains("blueprint_spatial_ai") && c_sp.contains("gain = 0.6055"));
    let c_oem = build_speaker_oem_filter_conf("/tmp/oem.irs", LAPTOP_ALSA_SINK);
    assert!(c_oem.contains("blueprint_speaker_oem") && c_oem.contains("mb_compressor_stereo"));
    let c_mic = build_mic_ai_filter_conf(MicPreset::Natural, LAPTOP_ALSA_SOURCE);
    assert!(c_mic.contains("bq_highpass") && c_mic.contains("deep_filter_stereo") && c_mic.contains("Audio In L"));
    assert_eq!(parse_media_args(&["watch".into()]).unwrap(), MediaAction::Watch);
    assert_eq!(parse_media_args(&["test-dsp".into()]).unwrap(), MediaAction::TestDsp);

    // 7. Pure-Rust BGR24 -> I420 conversion (zero OpenCV needed for RAW/idle camera)
    let black_bgr = vec![0u8; 4 * 4 * 3];
    let mut yuv = vec![0u8; 4 * 4 * 3 / 2];
    bgr24_to_i420_pure(&black_bgr, 4, 4, &mut yuv).unwrap();
    assert!(yuv[..16].iter().all(|&y| y == 16));
    assert!(yuv[16..].iter().all(|&uv| uv == 128));

    // 8. `ai speaker` is retired; `ai audio` controls Mic AI only (received call audio stays RAW)
    use blueprint_adapters::native::ai::NativeAiSystem;
    use blueprint_adapters::native::system::{OsCommandRunner, OsFileSystem};
    use blueprint_ports::AiPort;
    let ai_sys = NativeAiSystem::new(OsCommandRunner::default(), OsFileSystem);
    let help = ai_sys.run_ai_feature(&["help".into()]).unwrap();
    assert!(help.contains("ai audio"), "ai help must list ai audio");
    assert!(!help.contains("ai speaker"), "ai help must not list retired ai speaker");
    let speaker_err = ai_sys
        .run_ai_feature(&["speaker".into(), "status".into()])
        .unwrap_err()
        .to_string();
    assert!(
        speaker_err.contains("tidak dikenal `speaker`"),
        "expected retired `ai speaker` to be rejected, got: {speaker_err}"
    );
    let audio_bad = ai_sys
        .run_ai_feature(&["audio".into(), "bogus".into()])
        .unwrap_err()
        .to_string();
    assert!(
        audio_bad.contains("ai audio: tidak dikenal `bogus`"),
        "expected ai audio argument validation, got: {audio_bad}"
    );
}

#[test]
fn headless_x11_guard_parses_systemd_env_and_defers_dunst_activation() {
    use blueprint_adapters::native::posix::parse_systemd_x11_env;

    let (disp, xauth) = parse_systemd_x11_env(
        "HOME=/home/asyraf\nDISPLAY=:0\nXAUTHORITY=/home/asyraf/.Xauthority\nPATH=/usr/bin\n",
    );
    assert_eq!(disp.as_deref(), Some(":0"));
    assert_eq!(xauth.as_deref(), Some("/home/asyraf/.Xauthority"));

    let (none_disp, none_xauth) = parse_systemd_x11_env("HOME=/home/asyraf\nDISPLAY=\n");
    assert_eq!(none_disp, None);
    assert_eq!(none_xauth, None);

    // Canonical Labwc autostart must reset/start dunst.service before OLED/daemons.
    let autostart = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../desired/host/zenbook/wayland/labwc/autostart"),
    )
    .unwrap();
    let dunst_pos = autostart
        .find("systemctl --user reset-failed dunst.service")
        .expect("autostart resets failed dunst.service");
    let start_pos = autostart
        .find("systemctl --user start dunst.service")
        .expect("autostart starts dunst.service");
    let oled_pos = autostart
        .find("\"$HOME/bin/oled\" _session")
        .expect("autostart starts oled session");
    assert!(dunst_pos < start_pos && start_pos < oled_pos);
}

#[test]
fn clean_pc_parses_interactive_modes_decodes_tui_keys_and_preserves_protected_data() {
    use blueprint_adapters::native::logging::today_local_ymd;
    use blueprint_adapters::native::maintenance::run_clean_pc_full;
    use blueprint_adapters::native::posix::{
        decode_tui_escape_seq, decode_tui_single_byte, TuiKey,
    };
    use blueprint_domain::maintenance::{parse_clean_pc_args, CleanPcMode};
    use blueprint_domain::DomainError;
    use blueprint_ports::{FileSystem, ProcessOutput};
    use std::path::{Path, PathBuf};

    // 1. Mode parsing: bare `clean pc` is interactive (not forced --apply).
    assert_eq!(parse_clean_pc_args(&[]).unwrap(), CleanPcMode::Interactive);
    assert_eq!(
        parse_clean_pc_args(&["--preview".into()]).unwrap(),
        CleanPcMode::Preview
    );
    assert_eq!(
        parse_clean_pc_args(&["--dry-run".into()]).unwrap(),
        CleanPcMode::Preview
    );
    assert_eq!(
        parse_clean_pc_args(&["--yes".into()]).unwrap(),
        CleanPcMode::Apply
    );
    assert_eq!(
        parse_clean_pc_args(&["-y".into()]).unwrap(),
        CleanPcMode::Apply
    );
    assert_eq!(
        parse_clean_pc_args(&["--apply".into()]).unwrap(),
        CleanPcMode::Apply
    );
    assert_eq!(
        parse_clean_pc_args(&["--help".into()]).unwrap(),
        CleanPcMode::Help
    );
    assert!(parse_clean_pc_args(&["--preview".into(), "--yes".into()]).is_err());
    assert!(parse_clean_pc_args(&["--unknown".into()]).is_err());

    // 2. Arrow key + Cancel/Enter decoder covers CSI, SS3, Vim, Tab, and Esc/Ctrl-C/q.
    assert_eq!(decode_tui_escape_seq(b'[', b'A'), TuiKey::Up);
    assert_eq!(decode_tui_escape_seq(b'[', b'B'), TuiKey::Down);
    assert_eq!(decode_tui_escape_seq(b'O', b'A'), TuiKey::Up);
    assert_eq!(decode_tui_escape_seq(b'O', b'B'), TuiKey::Down);
    assert_eq!(decode_tui_single_byte(b'k'), Some(TuiKey::Up));
    assert_eq!(decode_tui_single_byte(b'j'), Some(TuiKey::Down));
    assert_eq!(decode_tui_single_byte(b'\t'), Some(TuiKey::Down));
    assert_eq!(decode_tui_single_byte(b'\r'), Some(TuiKey::Enter));
    assert_eq!(decode_tui_single_byte(b'\n'), Some(TuiKey::Enter));
    assert_eq!(decode_tui_single_byte(b'q'), Some(TuiKey::Escape));
    assert_eq!(decode_tui_single_byte(3), Some(TuiKey::Escape));
    assert_eq!(decode_tui_single_byte(27), None);

    // 3. End-to-end clean pc against an isolated temp HOME with mock runner.
    struct TempHomeFs(PathBuf);
    impl FileSystem for TempHomeFs {
        fn read_to_string(&self, path: &Path) -> DomainResult<String> {
            std::fs::read_to_string(path).map_err(|e| DomainError::Io(e.to_string()))
        }
        fn write_string(&self, path: &Path, content: &str) -> DomainResult<()> {
            std::fs::write(path, content).map_err(|e| DomainError::Io(e.to_string()))
        }
        fn exists(&self, path: &Path) -> bool {
            path.exists()
        }
        fn home_dir(&self) -> Option<PathBuf> {
            Some(self.0.clone())
        }
    }

    let tmp = std::env::temp_dir().join(format!("bp-cleanpc-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let thumbs = tmp.join(".cache/thumbnails");
    let brave_cache = tmp.join(".cache/BraveSoftware/Brave-Browser/Default/Cache");
    let brave_profile = tmp.join(".config/BraveSoftware/Brave-Browser/Default");
    let os_logs = tmp.join(".os-logs");
    std::fs::create_dir_all(&thumbs).unwrap();
    std::fs::create_dir_all(&brave_cache).unwrap();
    std::fs::create_dir_all(&brave_profile).unwrap();
    std::fs::create_dir_all(&os_logs).unwrap();

    let today = today_local_ymd();
    std::fs::write(thumbs.join("thumb.png"), vec![b'a'; 2048]).unwrap();
    std::fs::write(brave_cache.join("f_0001"), vec![b'b'; 4096]).unwrap();
    std::fs::write(brave_profile.join("Cookies"), b"session-secret").unwrap();
    std::fs::write(os_logs.join("2020-01-01.log"), b"old log\n").unwrap();
    std::fs::write(os_logs.join(format!("{today}.log")), b"today log\n").unwrap();
    std::os::unix::fs::symlink(format!("{today}.log"), os_logs.join("today.log")).unwrap();

    let runner = MockRunner {
        handler: Box::new(|prog, args| match (prog, args) {
            ("df", _) => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: "Avail\n107374182400\n".into(),
                stderr: String::new(),
            }),
            ("paccache", _) => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: "==> no candidate packages found for pruning\n".into(),
                stderr: String::new(),
            }),
            ("journalctl", _) => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: "Archived and active journals take up 120.0M in the file system.\n".into(),
                stderr: String::new(),
            }),
            ("pacman", _) => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            }),
            _ => Ok(ProcessOutput {
                status_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            }),
        }),
    };
    let fs_port = TempHomeFs(tmp.clone());

    // Help text describes interactive confirmation and never tells operator to run `--apply`.
    let help = run_clean_pc_full(&runner, &fs_port, &["--help".into()]).unwrap();
    assert!(help.contains("OK / Cancel"));
    assert!(!help.contains("--apply"));

    // Preview does not delete anything and reports disposable cache + old log + journal.
    let preview = run_clean_pc_full(&runner, &fs_port, &["--preview".into()]).unwrap();
    assert!(preview.contains("CLEAN_MODE=PREVIEW"));
    assert!(preview.contains("thumbnails"));
    assert!(preview.contains("Brave HTTP Cache"));
    assert!(preview.contains("os-logs"));
    assert!(preview.contains("systemd journal"));
    assert!(!preview.contains("--apply"));
    assert!(thumbs.join("thumb.png").is_file());
    assert!(os_logs.join("2020-01-01.log").is_file());

    // `--yes` clears allowlisted disposable caches + past os-logs, preserving today's log and Cookies.
    let applied = run_clean_pc_full(&runner, &fs_port, &["--yes".into()]).unwrap();
    assert!(applied.contains("CLEAN_MODE=APPLY"));
    assert!(applied.contains("SYSTEM_CLEAN="));
    assert!(!thumbs.join("thumb.png").exists());
    assert!(!brave_cache.join("f_0001").exists());
    assert!(!os_logs.join("2020-01-01.log").exists());
    assert!(os_logs.join(format!("{today}.log")).is_file());
    assert!(os_logs.join("today.log").is_symlink());
    assert!(brave_profile.join("Cookies").is_file());

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn info_pc_renders_helpme_style_rich_raw_data_with_tilde_paths_and_no_info_folder() {
    use blueprint_adapters::native::maintenance::run_info_pc_full;
    use blueprint_domain::maintenance::{
        infopc_semantically_equal, parse_info_pc_args, tilde_path,
    };
    use blueprint_domain::DomainError;
    use blueprint_ports::{FileSystem, ProcessOutput};
    use std::path::{Path, PathBuf};

    // 1. Tilde path formatting & boundary safety.
    assert_eq!(
        tilde_path("/home/asyraf/documents/infopc.md", "/home/asyraf"),
        "~/documents/infopc.md"
    );
    assert_eq!(
        tilde_path("/home/asyraf/.os-logs/today.log", "/home/asyraf/"),
        "~/.os-logs/today.log"
    );
    assert_eq!(
        tilde_path("/home/asyraf2/other", "/home/asyraf"),
        "/home/asyraf2/other"
    );

    // 2. Option parser supports --features, --full, --json, --open, --help and rejects typos.
    let opts = parse_info_pc_args(&["--features".into(), "--json".into()]).unwrap();
    assert!(opts.features && opts.json && !opts.full);
    assert!(parse_info_pc_args(&["--help".into()]).unwrap().help);
    assert!(parse_info_pc_args(&["--bogus".into()]).is_err());

    // 3. Semantic diff ignores live sensors/battery/RAM ticks while detecting real changes.
    let md_a = "# Info PC — zenbook\n\n> Diperbarui: 2026-12-06 12:00:00 WIB\n\n| Kernel Aktif | `7.3.6` |\n| Baterai | 83% |\n\n### Sensor (sensors)\n\n```text\ntemp1: +43.0°C\n```\n";
    let md_b = "# Info PC — zenbook\n\n> Diperbarui: 2026-12-06 12:05:00 WIB\n\n| Kernel Aktif | `7.3.6` |\n| Baterai | 81% |\n\n### Sensor (sensors)\n\n```text\ntemp1: +47.5°C\n```\n";
    let md_c = "# Info PC — zenbook\n\n> Diperbarui: 2026-12-06 12:05:00 WIB\n\n| Kernel Aktif | `7.3.7` |\n| Baterai | 81% |\n\n### Sensor (sensors)\n\n```text\ntemp1: +47.5°C\n```\n";
    assert!(infopc_semantically_equal(md_a, md_b));
    assert!(!infopc_semantically_equal(md_a, md_c));

    // 4. End-to-end info pc with isolated temp HOME and mock probes.
    struct TempHomeFs(PathBuf);
    impl FileSystem for TempHomeFs {
        fn read_to_string(&self, path: &Path) -> DomainResult<String> {
            std::fs::read_to_string(path).map_err(|e| DomainError::Io(e.to_string()))
        }
        fn write_string(&self, path: &Path, content: &str) -> DomainResult<()> {
            std::fs::write(path, content).map_err(|e| DomainError::Io(e.to_string()))
        }
        fn exists(&self, path: &Path) -> bool {
            path.exists()
        }
        fn home_dir(&self) -> Option<PathBuf> {
            Some(self.0.clone())
        }
    }

    let tmp = std::env::temp_dir().join(format!("bp-infopc-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    let tmp_str = tmp.to_string_lossy().into_owned();

    let runner = MockRunner {
        handler: Box::new(|prog, args| match (prog, args) {
            ("uname", ["-r"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "7.3.6-arch1-1\n".into(), stderr: String::new() }),
            ("uname", ["-m"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "x86_64\n".into(), stderr: String::new() }),
            ("date", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "2026-12-06 12:15:00 WIB\n".into(), stderr: String::new() }),
            ("df", ["-B1", ..]) => Ok(ProcessOutput { status_code: Some(0), stdout: "Size Used Avail Use%\n1000000000000 200000000000 750000000000 21%\n".into(), stderr: String::new() }),
            ("df", ["-h", ..]) => Ok(ProcessOutput { status_code: Some(0), stdout: "Source Size Used Avail Use%\n/dev/nvme0n1p1 2.0G 300M 1.7G 15%\n".into(), stderr: String::new() }),
            ("df", ["-hT", ..]) => Ok(ProcessOutput { status_code: Some(0), stdout: "Filesystem Type Size Used Avail Use% Mounted on\n/dev/mapper/root ext4 935G 186G 700G 21% /\n".into(), stderr: String::new() }),
            ("lscpu", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "Architecture: x86_64\nModel name: AMD Ryzen AI 7 350\n".into(), stderr: String::new() }),
            ("free", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "total used free\nMem: 27Gi 6Gi 21Gi\n".into(), stderr: String::new() }),
            ("lsblk", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "NAME TYPE SIZE FSTYPE MOUNTPOINTS MODEL\nnvme0n1 disk 953.9G SAMSUNG\n".into(), stderr: String::new() }),
            ("lspci", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "63:00.0 Display controller: AMD Krackan2\n".into(), stderr: String::new() }),
            ("lsusb", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "Bus 001 Device 002: Shinetech WebCam\n".into(), stderr: String::new() }),
            ("nmcli", ["-t", "-f", "DEVICE,TYPE,STATE", "device"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "wlan0:wifi:connected\n".into(), stderr: String::new() }),
            ("nmcli", ["-t", "-f", "WIFI", "general"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "enabled\n".into(), stderr: String::new() }),
            ("nmcli", ["-t", "-f", "NAME,TYPE", "connection", "show", "--active"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "HomeWiFi:802-11-wireless\n".into(), stderr: String::new() }),
            ("ip", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "wlan0 UP 192.168.1.10/24\n".into(), stderr: String::new() }),
            ("wpctl", ["status"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "PipeWire 'pipewire-0'\nAudio Sinks:\n * 52. Speaker\n".into(), stderr: String::new() }),
            ("wpctl", ["get-volume", ..]) => Ok(ProcessOutput { status_code: Some(0), stdout: "Volume: 0.50\n".into(), stderr: String::new() }),
            ("sensors", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "nvme-pci-6100\nComposite: +44.9°C\n".into(), stderr: String::new() }),
            ("pacman", ["-Q"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "linux 7.3.6.arch1-1\nlinux-lts 6.18.65-1\npython-dlib 20.1-1\n".into(), stderr: String::new() }),
            ("pacman", ["-Qe"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "linux 7.3.6.arch1-1\n".into(), stderr: String::new() }),
            ("pacman", ["-Qm"]) => Ok(ProcessOutput { status_code: Some(0), stdout: "python-dlib 20.1-1\n".into(), stderr: String::new() }),
            ("pacman", ["-Qdtq"]) => Ok(ProcessOutput { status_code: Some(0), stdout: String::new(), stderr: String::new() }),
            ("pacman", ["-Qu"]) => Ok(ProcessOutput { status_code: Some(1), stdout: String::new(), stderr: String::new() }),
            ("systemctl", ["--failed", "--no-pager"]) | ("systemctl", ["--user", "--failed", "--no-pager"]) => {
                Ok(ProcessOutput { status_code: Some(0), stdout: "0 loaded units listed.\n".into(), stderr: String::new() })
            }
            ("systemctl", [.., "is-active", _]) => Ok(ProcessOutput { status_code: Some(0), stdout: "active\n".into(), stderr: String::new() }),
            ("pc-health", _) => Ok(ProcessOutput { status_code: Some(0), stdout: "PC_MODE : ai\n".into(), stderr: String::new() }),
            _ => Ok(ProcessOutput { status_code: Some(0), stdout: String::new(), stderr: String::new() }),
        }),
    };
    let fs_port = TempHomeFs(tmp.clone());

    let out = run_info_pc_full(&runner, &fs_port, None, &[]).unwrap();
    // Default `info pc` outputs concise helpme-style summary only (no raw technical dump in stdout).
    assert!(out.contains("RINGKASAN PC —"));
    assert!(out.contains("SISTEM & HARDWARE"));
    assert!(out.contains("  Host / Kernel                  → "));
    assert!(out.contains("7.3.6.arch1-1 (utama) · 6.18.65-1 (LTS)"));
    assert!(out.contains("0 update (database lokal terakhir)"));
    assert!(!out.contains("DATA TEKNIS — rincian mentah untuk pemeriksaan"));
    assert!(!out.contains("CPU (LSCPU)"));
    assert!(!out.contains("SENSOR (SENSORS)"));
    assert!(!out.contains("PREVIOUS-GREEN"));
    // Rollback/recovery feature removed per operator directive.
    assert!(DomainId::parse("recovery").is_none());
    assert!(DomainId::parse("rollback").is_none());
    // Lists BOTH Markdown reports with `~/` paths, no INFO_FOLDER, no file:// URLs.
    assert!(out.contains("Info teknis mesin (MD)"));
    assert!(out.contains("~/documents/infopc.md (UPDATED)"));
    assert!(out.contains("Info sistem & fitur (MD)"));
    assert!(out.contains("~/documents/infopc-sistem.md (UPDATED)"));
    assert!(out.contains("~/.os-logs/today.log"));
    assert!(!out.contains("INFO_FOLDER"));
    assert!(!out.contains("file://"));
    assert!(!out.contains(&tmp_str));

    // Saved ~/documents/infopc.md contains full technical raw blocks with `~/` paths.
    let md_saved = std::fs::read_to_string(tmp.join("documents/infopc.md")).unwrap();
    assert!(md_saved.contains("`~/.local/bin/blueprint`"));
    assert!(md_saved.contains("`~/.os-logs/today.log`"));
    assert!(md_saved.contains("### CPU (lscpu)"));
    assert!(md_saved.contains("AMD Ryzen AI 7 350"));
    assert!(md_saved.contains("### Sensor (sensors)"));
    assert!(!md_saved.contains("file://"));
    assert!(!md_saved.contains(&tmp_str));

    // Saved ~/documents/infopc-sistem.md contains system goals, auto behaviors, features, and security guide.
    let guide_saved = std::fs::read_to_string(tmp.join("documents/infopc-sistem.md")).unwrap();
    assert!(guide_saved.contains("# Panduan Sistem & Fitur PC —"));
    assert!(guide_saved.contains("Tujuan & Prinsip Sistem"));
    assert!(guide_saved.contains("Otomatisasi & Perilaku Cerdas"));
    assert!(guide_saved.contains("FullChargeGuard"));
    assert!(guide_saved.contains("Keamanan & Privasi"));
    assert!(guide_saved.contains("`~/documents/infopc.md`"));
    assert!(!guide_saved.contains("file://"));
    assert!(!guide_saved.contains(&tmp_str));

    // Second run detects semantic equality -> UP_TO_DATE for both Markdown files.
    let out2 = run_info_pc_full(&runner, &fs_port, None, &[]).unwrap();
    assert!(out2.contains("~/documents/infopc.md (UP_TO_DATE)"));
    assert!(out2.contains("~/documents/infopc-sistem.md (UP_TO_DATE)"));

    // `--json` includes both Markdown paths and sync statuses.
    let json_out = run_info_pc_full(&runner, &fs_port, None, &["--json".into()]).unwrap();
    assert!(json_out.contains("\"report_md\": \"~/documents/infopc.md\""));
    assert!(json_out.contains("\"system_guide_md\": \"~/documents/infopc-sistem.md\""));
    assert!(json_out.contains("\"os_logs\": \"~/.os-logs/today.log\""));

    // `--full` explicitly prints raw technical sections, features, and full package list.
    let full_out = run_info_pc_full(&runner, &fs_port, None, &["--full".into()]).unwrap();
    assert!(full_out.contains("DATA TEKNIS — rincian mentah untuk pemeriksaan"));
    assert!(full_out.contains("CPU (LSCPU)"));
    assert!(full_out.contains("AMD Ryzen AI 7 350"));
    assert!(full_out.contains("PENYIMPANAN (LSBLK)"));
    assert!(full_out.contains("GPU & PERANGKAT PCI (LSPCI)"));
    assert!(full_out.contains("PERANGKAT USB (LSUSB)"));
    assert!(full_out.contains("AUDIO (WPCTL STATUS)"));
    assert!(full_out.contains("SENSOR (SENSORS)"));
    assert!(full_out.contains("BLUEPRINT (GIT)"));
    assert!(full_out.contains("FITUR AKTIF"));
    assert!(full_out.contains("DAFTAR PAKET TERPASANG (PACMAN -Q)"));
    assert!(full_out.contains("python-dlib 20.1-1"));

    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn ai_launcher_drun_and_detached_session_prevent_sighup_and_rofi_failures() {
    use blueprint_adapters::native::ai::NativeAiSystem;
    use blueprint_adapters::native::posix::spawn_detached_child;
    use blueprint_adapters::native::system::{OsCommandRunner, OsFileSystem};
    use blueprint_domain::ai::{
        known_gui_scope, resolve_drun_command, sanitize_lifecycle_scope, split_shell_words, AiApp,
        LifecycleTarget,
    };
    use blueprint_ports::AiPort;

    // 1. AiApp scope mapping
    assert_eq!(AiApp::Claude.scope(), "claude");
    assert_eq!(AiApp::Antigravity.scope(), "antigravity");
    assert_eq!(AiApp::Gpt.scope(), "chatgpt");
    assert_eq!(AiApp::Traycer.scope(), "traycer");
    assert_eq!(AiApp::AiLocal.scope(), "ai-local");
    assert_eq!(AiApp::AiLocal.name(), "AI Local");
    assert_eq!(AiApp::ALL[4], AiApp::AiLocal);

    // 2. Scope sanitization eliminates ugly leading/repeated dashes (`_drun` -> `drun`).
    assert_eq!(sanitize_lifecycle_scope("_drun"), "drun");
    assert_eq!(sanitize_lifecycle_scope("Claude_Desktop!!"), "claude-desktop");
    assert_eq!(sanitize_lifecycle_scope("---"), "app");

    // 3. Shell word splitting handles quoted paths and arguments from Rofi `{cmd}`.
    assert_eq!(
        split_shell_words(r#"/home/asyraf/bin/app-lifecycle claude "/usr/bin/claude-desktop" 'a b'"#)
            .unwrap(),
        vec![
            "/home/asyraf/bin/app-lifecycle",
            "claude",
            "/usr/bin/claude-desktop",
            "a b"
        ]
    );
    assert!(split_shell_words("unterminated 'quote").is_err());

    // 4. Rofi `_drun` resolution for Claude, ChatGPT, Antigravity, Alacritty, Traycer, secure-launch.
    assert_eq!(
        resolve_drun_command(&[
            "/home/asyraf/bin/app-lifecycle claude /usr/bin/claude-desktop".into()
        ])
        .unwrap(),
        LifecycleTarget::Scoped {
            scope: "claude".into(),
            command: vec!["/usr/bin/claude-desktop".into()],
        }
    );
    assert_eq!(
        resolve_drun_command(&[
            "/home/asyraf/bin/app-lifecycle".into(),
            "traycer".into(),
            "/home/asyraf/projects/ai/traycer/Traycer.AppImage".into(),
        ])
        .unwrap(),
        LifecycleTarget::Scoped {
            scope: "traycer".into(),
            command: vec!["/home/asyraf/projects/ai/traycer/Traycer.AppImage".into()],
        }
    );
    assert_eq!(
        resolve_drun_command(&["/usr/bin/antigravity".into()]).unwrap(),
        LifecycleTarget::Scoped {
            scope: "antigravity".into(),
            command: vec!["/usr/bin/antigravity".into()],
        }
    );
    assert_eq!(
        resolve_drun_command(&["chatgpt".into()]).unwrap(),
        LifecycleTarget::Scoped {
            scope: "chatgpt".into(),
            command: vec!["chatgpt".into()],
        }
    );
    assert_eq!(
        resolve_drun_command(&["alacritty".into()]).unwrap(),
        LifecycleTarget::Scoped {
            scope: "alacritty".into(),
            command: vec!["alacritty".into()],
        }
    );
    assert_eq!(
        resolve_drun_command(&[
            "/home/asyraf/bin/zenbook-shortcut".into(),
            "_exec".into(),
            "/home/asyraf/.local/bin/secure-launch".into(),
            "chatgpt".into(),
        ])
        .unwrap(),
        LifecycleTarget::Direct(vec![
            "/home/asyraf/.local/bin/secure-launch".into(),
            "chatgpt".into(),
        ])
    );
    assert_eq!(
        resolve_drun_command(&["FOO=bar /usr/bin/antigravity".into()]).unwrap(),
        LifecycleTarget::Scoped {
            scope: "antigravity".into(),
            command: vec!["env".into(), "FOO=bar".into(), "/usr/bin/antigravity".into()],
        }
    );
    assert_eq!(known_gui_scope("/usr/bin/claude-desktop", &[]), Some("claude"));
    assert_eq!(known_gui_scope("/usr/bin/antigravity", &[]), Some("antigravity"));
    assert_eq!(known_gui_scope("/usr/bin/chatgpt", &[]), Some("chatgpt"));
    assert_eq!(known_gui_scope("alacritty", &[]), Some("alacritty"));
    assert_eq!(known_gui_scope("maia", &[]), Some("maia"));
    assert_eq!(known_gui_scope("/usr/bin/zapfast", &[]), Some("zapfast"));

    // 5. Real POSIX `setsid()` detachment check: spawned child runs in its own session (`sid == pid`)
    //    with no controlling terminal (`tty_nr == 0`), so closing a picker PTY cannot SIGHUP it.
    let mut child = spawn_detached_child("/bin/sh", &["-c", "sleep 2"], &[]).unwrap();
    let child_pid = child.id();
    let stat = std::fs::read_to_string(format!("/proc/{child_pid}/stat")).unwrap();
    let after = stat.rsplit_once(')').unwrap().1;
    let fields: Vec<&str> = after.split_whitespace().collect();
    // /proc/pid/stat fields after comm: [0]=state, [1]=ppid, [2]=pgrp, [3]=session, [4]=tty_nr
    let pgrp: u32 = fields[2].parse().unwrap();
    let session: u32 = fields[3].parse().unwrap();
    let tty_nr: i32 = fields[4].parse().unwrap();
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(pgrp, child_pid, "detached child must lead its own process group");
    assert_eq!(session, child_pid, "detached child must lead its own POSIX session");
    assert_eq!(tty_nr, 0, "detached child must have no controlling terminal");

    // 6. Real `app-lifecycle _drun` end-to-end execution writes marker file cleanly & non-blocking.
    let marker = std::env::temp_dir().join(format!("blueprint-drun-test-{}.ok", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let ai = NativeAiSystem::new(OsCommandRunner::default(), OsFileSystem);
    let quoted_cmd = format!(
        "/home/asyraf/bin/app-lifecycle testapp /bin/sh -c 'echo ok > {}'",
        marker.display()
    );
    let code = ai
        .run_app_lifecycle(&["_drun".into(), quoted_cmd])
        .unwrap();
    assert_eq!(code, 0);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while !marker.is_file() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap_or_default().trim(),
        "ok",
        "app-lifecycle _drun must unwrap nested app-lifecycle and execute detached command"
    );
    let _ = std::fs::remove_file(&marker);
}

#[test]
fn vaultwarden_backup_batching_attachments_retry_and_concurrency() {
    use blueprint_adapters::native::posix::FileLockGuard;
    use blueprint_adapters::native::vaultwarden::{
        run_vaultwarden_backup_with_config, vaultwarden_fingerprint, VaultwardenBackupConfig,
    };
    use blueprint_domain::DomainResult;
    use blueprint_ports::{CommandRunner, ProcessOutput};
    use std::sync::Mutex;

    struct ScriptMockRunner {
        backup_calls: Mutex<usize>,
        push_calls: Mutex<usize>,
        fail_push: Mutex<bool>,
        mutate_on_push: Mutex<Option<std::path::PathBuf>>,
    }

    impl CommandRunner for ScriptMockRunner {
        fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
            let joined = format!("{program} {}", args.join(" "));
            if joined.contains("push-backup.sh") {
                *self.push_calls.lock().unwrap() += 1;
                if *self.fail_push.lock().unwrap() {
                    return Ok(ProcessOutput {
                        status_code: Some(1),
                        stdout: String::new(),
                        stderr: "network unreachable".into(),
                    });
                }
                if let Some(p) = self.mutate_on_push.lock().unwrap().take() {
                    std::fs::write(&p, b"db-changed-during-upload").unwrap();
                }
                return Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: "GITHUB_BACKUP_PUSH=PASS\n".into(),
                    stderr: String::new(),
                });
            }
            if joined.contains("backup.sh") {
                *self.backup_calls.lock().unwrap() += 1;
                return Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: "SQLITE_INTEGRITY=PASS\nENCRYPTED_BACKUP=PASS\n".into(),
                    stderr: String::new(),
                });
            }
            Ok(ProcessOutput {
                status_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            })
        }

        fn run_interactive(&self, _program: &str, _args: &[&str]) -> DomainResult<i32> {
            Ok(0)
        }
    }

    let root = std::env::temp_dir().join(format!("bp-vw-flow-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let data_dir = root.join("data");
    let state_dir = root.join("state");
    let vault_repo = root.join("vault");
    std::fs::create_dir_all(data_dir.join("attachments/nested")).unwrap();
    std::fs::create_dir_all(&state_dir).unwrap();
    std::fs::write(data_dir.join("db.sqlite3"), b"db-initial").unwrap();

    // Seed published.json to simulate clean boot / unchanged vault.
    let initial_fp = vaultwarden_fingerprint(&data_dir).unwrap();
    std::fs::write(
        state_dir.join("published.json"),
        format!("{{\"fingerprint\":\"{initial_fp}\",\"published_at\":900}}\n"),
    )
    .unwrap();

    let runner = ScriptMockRunner {
        backup_calls: Mutex::new(0),
        push_calls: Mutex::new(0),
        fail_push: Mutex::new(false),
        mutate_on_push: Mutex::new(None),
    };

    let make_cfg = |now: i64| VaultwardenBackupConfig {
        data_dir: data_dir.clone(),
        state_dir: state_dir.clone(),
        vault_repo: vault_repo.clone(),
        batch_secs: 120,
        push_user: None,
        now_override: Some(now),
    };

    // 1. No pending changes -> immediate UP_TO_DATE, no backup executed.
    let out = run_vaultwarden_backup_with_config(&runner, &make_cfg(1000), false).unwrap();
    assert_eq!(out, "VAULTWARDEN_BACKUP=UP_TO_DATE\n");
    assert_eq!(*runner.backup_calls.lock().unwrap(), 0);
    assert_eq!(*runner.push_calls.lock().unwrap(), 0);

    // 2. DB modification -> non-blocking BATCH_WAITING (120s remaining).
    std::fs::write(data_dir.join("db.sqlite3"), b"db-v2").unwrap();
    let out = run_vaultwarden_backup_with_config(&runner, &make_cfg(1000), false).unwrap();
    assert_eq!(out, "VAULTWARDEN_BACKUP=BATCH_WAITING (120s remaining)\n");
    assert_eq!(*runner.backup_calls.lock().unwrap(), 0);

    // 3. Nested attachment edit during batch window -> coalesces without resetting first_seen.
    std::fs::write(data_dir.join("attachments/nested/doc.bin"), b"att-v1").unwrap();
    let out = run_vaultwarden_backup_with_config(&runner, &make_cfg(1050), false).unwrap();
    assert_eq!(out, "VAULTWARDEN_BACKUP=BATCH_WAITING (70s remaining)\n");
    assert_eq!(*runner.backup_calls.lock().unwrap(), 0);

    // 4. Batch expires at t=1120, push fails (simulated network outage) -> backup.sh ran ONCE,
    //    archived=true persisted so retry reuses ciphertext without creating another archive.
    *runner.fail_push.lock().unwrap() = true;
    let err = run_vaultwarden_backup_with_config(&runner, &make_cfg(1120), false).unwrap_err();
    assert!(err.to_string().contains("push-backup.sh"));
    assert_eq!(*runner.backup_calls.lock().unwrap(), 1);
    assert_eq!(*runner.push_calls.lock().unwrap(), 1);
    let pending_raw = std::fs::read_to_string(state_dir.join("pending.json")).unwrap();
    assert!(pending_raw.contains("\"archived\":true"));

    // 5. Outage clears at t=1240 -> retries push ONLY (backup_calls stays 1), publishes cleanly.
    *runner.fail_push.lock().unwrap() = false;
    let out = run_vaultwarden_backup_with_config(&runner, &make_cfg(1240), false).unwrap();
    assert_eq!(out, "VAULTWARDEN_BACKUP=PUBLISHED\n");
    assert_eq!(*runner.backup_calls.lock().unwrap(), 1);
    assert_eq!(*runner.push_calls.lock().unwrap(), 2);
    assert!(!state_dir.join("pending.json").exists());

    // 6. Missed-event recovery + concurrent modification during upload:
    //    DB changed while watcher was down, detected at t=2000, published at t=2120 while
    //    another write happens during push -> follow-up edit is queued, never lost.
    std::fs::write(data_dir.join("db.sqlite3"), b"db-missed-while-down").unwrap();
    let out = run_vaultwarden_backup_with_config(&runner, &make_cfg(2000), false).unwrap();
    assert_eq!(out, "VAULTWARDEN_BACKUP=BATCH_WAITING (120s remaining)\n");
    *runner.mutate_on_push.lock().unwrap() = Some(data_dir.join("db.sqlite3"));
    let out = run_vaultwarden_backup_with_config(&runner, &make_cfg(2120), false).unwrap();
    assert_eq!(out, "VAULTWARDEN_BACKUP=PUBLISHED_AND_QUEUED\n");
    assert!(state_dir.join("pending.json").exists());
    let queued_raw = std::fs::read_to_string(state_dir.join("pending.json")).unwrap();
    assert!(queued_raw.contains("\"archived\":false"));
    let out = run_vaultwarden_backup_with_config(&runner, &make_cfg(2240), false).unwrap();
    assert_eq!(out, "VAULTWARDEN_BACKUP=PUBLISHED\n");
    assert!(!state_dir.join("pending.json").exists());

    // 7. Concurrent invocation while watcher.lock is held returns LOCKED_BUSY cleanly.
    let _held = FileLockGuard::try_acquire(&state_dir.join("watcher.lock")).unwrap();
    let out = run_vaultwarden_backup_with_config(&runner, &make_cfg(2300), false).unwrap();
    assert_eq!(out, "VAULTWARDEN_BACKUP=LOCKED_BUSY\n");
    drop(_held);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn startx_lifecycle_unit_contracts_decouple_boot_and_tty() {
    let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();

    let vw_path = std::fs::read_to_string(
        repo.join("desired/host/zenbook/vaultwarden/vaultwarden-backup.path"),
    )
    .unwrap();
    assert!(
        vw_path.contains("Wants=vaultwarden-backup-check.timer"),
        "vaultwarden-backup.path must arm non-blocking recovery timer"
    );
    assert!(
        !vw_path
            .lines()
            .any(|l| l.trim_start().starts_with("Wants=") && l.contains("vaultwarden-backup.service")),
        "vaultwarden-backup.path must not unconditionally start vaultwarden-backup.service"
    );
    assert!(
        !vw_path.contains("WantedBy=multi-user.target"),
        "vaultwarden-backup.path must activate in startx phase, not boot/multi-user.target"
    );
    assert!(vw_path.contains("PathModified=/home/asyraf/projects/infrastructure/vaultwarden/data/db.sqlite3"));
    assert!(vw_path.contains("PathModified=/home/asyraf/projects/infrastructure/vaultwarden/data/db.sqlite3-wal"));
    assert!(vw_path.contains("PathChanged=/home/asyraf/projects/infrastructure/vaultwarden/data/attachments"));

    let vw_timer = std::fs::read_to_string(
        repo.join("desired/host/zenbook/vaultwarden/vaultwarden-backup-check.timer"),
    )
    .unwrap();
    assert!(vw_timer.contains("PartOf=vaultwarden-backup.path"));
    assert!(vw_timer.contains("OnActiveSec=120s"));
    assert!(vw_timer.contains("OnUnitInactiveSec=120s"));

    let media_svc = std::fs::read_to_string(
        repo.join("desired/host/zenbook/audio/blueprint-media.service"),
    )
    .unwrap();
    assert!(!media_svc.contains("WantedBy=default.target"));
    assert!(media_svc.contains("PartOf=graphical-session.target"));

    let drive_timer = std::fs::read_to_string(
        repo.join("desired/host/zenbook/systemd/user/drive-sync.timer"),
    )
    .unwrap();
    assert!(!drive_timer.contains("WantedBy=timers.target"));
    assert!(drive_timer.contains("OnUnitInactiveSec=15min"));

    let sys_enabled = std::fs::read_to_string(
        repo.join("desired/host/zenbook/maintenance/system-enabled-units.json"),
    )
    .unwrap();
    for forbidden in ["vaultwarden-backup.path", "docker.service", "tailscaled.service"] {
        assert!(
            !sys_enabled.contains(forbidden),
            "system-enabled-units.json must not enable {forbidden} at boot"
        );
    }

    let user_enabled = std::fs::read_to_string(
        repo.join("desired/host/zenbook/maintenance/user-enabled-units.json"),
    )
    .unwrap();
    assert!(
        !user_enabled.contains("blueprint-media.service"),
        "user-enabled-units.json must not enable blueprint-media.service in TTY default.target"
    );

    // Root systemd services run with HOME unset; switch config must fall back cleanly to defaults.
    struct NoHomeFs;
    impl blueprint_ports::FileSystem for NoHomeFs {
        fn read_to_string(&self, _path: &std::path::Path) -> blueprint_domain::DomainResult<String> {
            Err(blueprint_domain::DomainError::NotFound("unused".into()))
        }
        fn write_string(&self, _path: &std::path::Path, _content: &str) -> blueprint_domain::DomainResult<()> {
            Ok(())
        }
        fn exists(&self, _path: &std::path::Path) -> bool {
            false
        }
        fn home_dir(&self) -> Option<std::path::PathBuf> {
            None
        }
    }
    let sw = blueprint_adapters::native::switch::FileSwitchConfigAdapter::new(NoHomeFs);
    assert!(blueprint_ports::SwitchConfigPort::load_modes(&sw).unwrap().is_empty());
}

#[test]
fn copilot_toggles_and_cleaned_rc_xml_shortcuts_match_operator_policy() {
    use blueprint_adapters::native::ai::NativeAiSystem;
    use blueprint_adapters::native::labwc::parse_labwc_keybinds;
    use blueprint_domain::ai::shortcut_label;
    use blueprint_domain::display::{parse_kbd_args, KbdAction};
    use blueprint_ports::{AiPort, CommandRunner, ProcessOutput, FileSystem};
    use std::sync::Mutex;

    // 1. Verify `kbd` argument parsing including background `_watch` worker.
    assert_eq!(parse_kbd_args(&[]).unwrap(), KbdAction::Status);
    assert_eq!(parse_kbd_args(&["on".into()]).unwrap(), KbdAction::On);
    assert_eq!(parse_kbd_args(&["off".into()]).unwrap(), KbdAction::Off);
    assert_eq!(
        parse_kbd_args(&["_watch".into(), "abc123".into()]).unwrap(),
        KbdAction::Watch("abc123".into())
    );
    assert!(shortcut_label("teks").is_none());
    assert_eq!(shortcut_label("audio"), Some("Audio AI (spatial & tuning)"));
    assert_eq!(shortcut_label("mic"), Some("Mic AI"));
    assert_eq!(shortcut_label("live-wallpaper"), Some("Live Wallpaper"));

    // 2. Verify canonical rc.xml cleanup + helpme deduplication of firmware W-period.
    let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let rc_xml = std::fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    assert!(
        rc_xml.contains("key=\"W-period\""),
        "W-period must stay in rc.xml so UM3406GA firmware F8 hotkey continues working"
    );
    assert!(
        rc_xml.contains("key=\"XF86Launch5\""),
        "XF86Launch5 must stay in rc.xml so UM3406GA physical F10 hotkey (event11 KEY_F14/184) triggers zenbook-f10"
    );
    let keybinds = parse_labwc_keybinds(&rc_xml);
    let entries = build_shortcuts(&keybinds, true, "/home/asyraf");
    for removed in [
        "Super + H",
        "Copilot + K",
        "Copilot + T",
        "Super + .",
        "Super + U",
        "Ctrl + Alt + ↑",
        "Ctrl + Alt + ↓",
        "Super + I",
        "Super + A",
        "Super + Ctrl + Enter",
        "Super + Ctrl + Q",
    ] {
        assert!(
            !entries.iter().any(|e| e.key == removed),
            "{removed} must be absent from helpme"
        );
    }
    for kept in [
        "Super + E",
        "Super + P",
        "F4",
        "F8",
        "F7",
        "F12",
        "Super + F",
        "Ctrl + Shift + Esc",
        "Copilot + R",
        "Copilot + M",
        "Copilot + F",
    ] {
        assert!(
            entries.iter().any(|e| e.key == kept),
            "{kept} must remain active in helpme"
        );
    }

    // The fallback runner is mocked. Execute it in a process detached from the real desktop.
    if std::env::var_os("BP_TEST_SHORTCUT_CHILD").is_none() {
        let status = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "copilot_toggles_and_cleaned_rc_xml_shortcuts_match_operator_policy"])
            .env("BP_TEST_SHORTCUT_CHILD", "1")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("DISPLAY")
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/dev/null")
            .status().unwrap();
        assert!(status.success());
        return;
    }
    struct DummyFs;
    impl FileSystem for DummyFs {
        fn read_to_string(&self, _p: &std::path::Path) -> blueprint_domain::DomainResult<String> {
            Err(blueprint_domain::DomainError::NotFound("none".into()))
        }
        fn write_string(
            &self,
            _p: &std::path::Path,
            _c: &str,
        ) -> blueprint_domain::DomainResult<()> {
            Ok(())
        }
        fn exists(&self, _p: &std::path::Path) -> bool {
            false
        }
        fn home_dir(&self) -> Option<std::path::PathBuf> {
            Some(std::path::PathBuf::from("/tmp"))
        }
    }

    struct SpyRunner {
        calls: std::sync::Arc<Mutex<Vec<Vec<String>>>>,
        status_stdout: &'static str,
    }
    impl CommandRunner for SpyRunner {
        fn run(&self, program: &str, args: &[&str]) -> blueprint_domain::DomainResult<ProcessOutput> {
            let mut rec = vec![program.to_string()];
            rec.extend(args.iter().map(|s| s.to_string()));
            self.calls.lock().unwrap().push(rec);
            Ok(ProcessOutput {
                status_code: Some(0),
                stdout: self.status_stdout.into(),
                stderr: String::new(),
            })
        }
        fn run_interactive(
            &self,
            _program: &str,
            _args: &[&str],
        ) -> blueprint_domain::DomainResult<i32> {
            Ok(0)
        }
    }
    for (feature, state, action) in [
        ("baca", "BACA=OFF", "on"), ("baca", "BACA=ON", "off"),
        ("malam", "MALAM=OFF", "on"), ("malam", "MALAM=AUTO", "off"),
        ("fokus", "FOKUS=OFF", "on"), ("fokus", "FOKUS=ON", "off"),
        ("kbd", "KBD=MANUAL", "on"), ("kbd", "KBD=AUTO", "off"),
    ] {
        let calls = std::sync::Arc::new(Mutex::new(Vec::new()));
        let ai = NativeAiSystem::new(
            SpyRunner { calls: calls.clone(), status_stdout: state }, DummyFs,
        );
        ai.run_shortcut(&[feature.into()]).unwrap();
        assert!(calls.lock().unwrap().iter().any(|call|
            call.ends_with(&[feature.to_owned(), action.to_owned()])
        ), "{state} must toggle to {action}");
        assert!(ai.run_shortcut(&["teks".into()]).is_err());
    }
}

#[test]
fn hp_copilot_h_auth_gate_requires_face_or_password_on_enter_only() {
    use blueprint_adapters::native::hp::run_hp_toggle_gated;
    use blueprint_adapters::native::security::authenticate_operator_with;
    use blueprint_domain::DomainError;

    // 1. Guest must ALWAYS be denied (never bypasses HP auth like guest browser profile).
    let mut face_called = false;
    let mut pw_called = false;
    let guest_ok = authenticate_operator_with(
        true,
        || {
            face_called = true;
            Ok(true)
        },
        || {
            pw_called = true;
            Ok(true)
        },
    )
    .unwrap();
    assert!(!guest_ok);
    assert!(!face_called && !pw_called);

    // 2. Face match passes without prompting for password.
    let mut pw_called = false;
    let face_ok = authenticate_operator_with(
        false,
        || Ok(true),
        || {
            pw_called = true;
            Ok(false)
        },
    )
    .unwrap();
    assert!(face_ok);
    assert!(!pw_called);

    // 3. Face miss or error falls back to PAM password prompt.
    assert!(
        authenticate_operator_with(false, || Ok(false), || Ok(true)).unwrap()
    );
    assert!(
        authenticate_operator_with(
            false,
            || Err(DomainError::Io("howdy unavailable".into())),
            || Ok(true)
        )
        .unwrap()
    );
    assert!(
        !authenticate_operator_with(false, || Ok(false), || Ok(false)).unwrap()
    );

    // 4. Copilot+H when scrcpy is ALREADY running turns OFF immediately without auth.
    let mut auth_called = false;
    let off_out = run_hp_toggle_gated(
        true,
        || {
            auth_called = true;
            Ok(false)
        },
        || Ok("HP=OFF\n".into()),
        || panic!("turn_on must not run when turning off"),
    )
    .unwrap();
    assert_eq!(off_out, "HP=OFF\n");
    assert!(!auth_called);

    // 5. Copilot+H when scrcpy is NOT running blocks entry if auth is cancelled/denied.
    let mut on_called = false;
    let denied = run_hp_toggle_gated(
        false,
        || Ok(false),
        || panic!("turn_off must not run"),
        || {
            on_called = true;
            Ok("HP=ON\n".into())
        },
    )
    .unwrap_err();
    assert!(denied.to_string().contains("HP_AUTH=DENIED"));
    assert!(!on_called);

    // 6. Copilot+H when scrcpy is NOT running succeeds once face/password passes.
    let on_out = run_hp_toggle_gated(
        false,
        || Ok(true),
        || panic!("turn_off must not run"),
        || Ok("HP=ON\n".into()),
    )
    .unwrap();
    assert_eq!(on_out, "HP=ON\n");
}

#[test]
fn altgr_media_shortcuts_helpme_selection_and_smart_prev_work() {
    use blueprint_adapters::native::ai::NativeAiSystem;
    use blueprint_domain::ai::{
        decide_previous_action, media_pause_fade_steps, media_play_fade_steps,
        parse_playerctl_status_lines, select_media_player, PlayerState, PreviousDecision,
    };
    use blueprint_ports::{AiPort, CommandRunner, FileSystem, ProcessOutput};
    use std::collections::HashMap;
    use std::path::{Path, PathBuf};
    use std::sync::{Arc, Mutex};

    // 1. Canonical rc.xml + helpme label check: Mod5 displays as physical `Alt Gr`, XF86Audio* stays hidden.
    assert_eq!(format_key_label("Mod5-8"), "Alt Gr + 8");
    assert_eq!(format_key_label("Mod5-9"), "Alt Gr + 9");
    assert_eq!(format_key_label("Mod5-0"), "Alt Gr + 0");

    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let rc_xml = std::fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    let keybinds = parse_labwc_keybinds(&rc_xml);
    let entries = build_shortcuts(&keybinds, true, "/home/asyraf");

    for (expected_key, expected_label) in [
        ("Alt Gr + 8", "Media: awal lagu / sebelumnya"),
        ("Alt Gr + 9", "Media: putar / jeda"),
        ("Alt Gr + 0", "Media: lagu berikutnya"),
    ] {
        assert!(
            entries
                .iter()
                .any(|e| e.key == expected_key && e.label == expected_label),
            "missing `{expected_key} -> {expected_label}` in helpme"
        );
    }
    assert!(
        !entries.iter().any(|e| e.key.contains("Mod5") || e.key.contains("XF86Audio")),
        "raw X11 Mod5 or absent XF86Audio names must never appear in helpme"
    );

    // 2. Pure player-priority and smart previous-or-restart decision tests.
    let players = parse_playerctl_status_lines("brave.instance1388579\tPaused\nspotify\tPlaying\n");
    assert_eq!(players.len(), 2);
    assert_eq!(players[0].state, PlayerState::Paused);
    assert_eq!(players[1].state, PlayerState::Playing);
    assert_eq!(select_media_player(&players, None), Some("spotify"));

    let both_paused =
        parse_playerctl_status_lines("brave.instance1388579\tPaused\nspotify\tPaused\n");
    assert_eq!(
        select_media_player(&both_paused, Some("spotify")),
        Some("spotify"),
        "resuming after pausing Spotify must target Spotify rather than Brave"
    );
    assert_eq!(
        select_media_player(&both_paused, None),
        Some("spotify"),
        "dedicated music player beats browser MPRIS stub when both are paused without prior choice"
    );
    assert_eq!(select_media_player(&[], Some("spotify")), None);

    assert_eq!(
        decide_previous_action(Some(45.0), None),
        PreviousDecision::RestartTrack
    );
    assert_eq!(
        decide_previous_action(Some(3.0), None),
        PreviousDecision::PreviousTrack
    );
    assert_eq!(
        decide_previous_action(Some(1.2), None),
        PreviousDecision::PreviousTrack
    );
    assert_eq!(
        decide_previous_action(Some(45.0), Some(400)),
        PreviousDecision::PreviousTrack,
        "rapid double-tap must jump to previous track even before MPRIS position updates"
    );
    assert_eq!(
        decide_previous_action(None, None),
        PreviousDecision::PreviousTrack
    );
    assert_eq!(
        media_pause_fade_steps(1.0),
        vec![0.9, 0.8, 0.7, 0.6, 0.5, 0.4, 0.3, 0.2, 0.1, 0.0]
    );
    assert_eq!(
        media_play_fade_steps(1.0),
        (0.5, vec![0.6, 0.7, 0.8, 0.9, 1.0])
    );

    // 3. End-to-end `zenbook-shortcut media-*` execution via mock CommandRunner + in-memory FileSystem.
    struct MediaState {
        status_stdout: String,
        single_player_pause_lag: usize,
        position_stdout: String,
        seek_succeeds: bool,
        failing_player: Option<String>,
        calls: Vec<Vec<String>>,
    }
    struct MediaMockRunner(Arc<Mutex<MediaState>>);
    impl CommandRunner for MediaMockRunner {
        fn run(&self, program: &str, args: &[&str]) -> DomainResult<ProcessOutput> {
            let mut st = self.0.lock().unwrap();
            let mut rec = vec![program.to_string()];
            rec.extend(args.iter().map(|s| s.to_string()));
            st.calls.push(rec);
            if args.last() == Some(&"status") {
                if args.len() >= 3 && args[0] == "-p" {
                    let out = if st.single_player_pause_lag > 0 {
                        st.single_player_pause_lag -= 1;
                        "Playing\n".to_string()
                    } else {
                        "Paused\n".to_string()
                    };
                    return Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: out,
                        stderr: String::new(),
                    });
                }
                return Ok(ProcessOutput {
                    status_code: Some(if st.status_stdout.is_empty() { 1 } else { 0 }),
                    stdout: st.status_stdout.clone(),
                    stderr: if st.status_stdout.is_empty() {
                        "No players found\n".into()
                    } else {
                        String::new()
                    },
                });
            }
            if let Some(ref broken) = st.failing_player {
                if args.len() >= 2 && args[0] == "-p" && args[1] == broken.as_str() {
                    return Ok(ProcessOutput {
                        status_code: Some(1),
                        stdout: String::new(),
                        stderr: "No player could handle this command\n".into(),
                    });
                }
            }
            if args.last() == Some(&"position") {
                return Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: st.position_stdout.clone(),
                    stderr: String::new(),
                });
            }
            if args.last() == Some(&"volume") {
                return Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: "1.000000\n".into(),
                    stderr: String::new(),
                });
            }
            if args.len() >= 2 && args[args.len() - 2] == "position" && args.last() == Some(&"0") {
                return Ok(ProcessOutput {
                    status_code: Some(if st.seek_succeeds { 0 } else { 1 }),
                    stdout: String::new(),
                    stderr: if st.seek_succeeds {
                        String::new()
                    } else {
                        "not seekable\n".into()
                    },
                });
            }
            Ok(ProcessOutput {
                status_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            })
        }
        fn run_interactive(&self, _p: &str, _a: &[&str]) -> DomainResult<i32> {
            Ok(0)
        }
    }
    #[derive(Default)]
    struct MemFs(Mutex<HashMap<PathBuf, String>>);
    impl FileSystem for MemFs {
        fn read_to_string(&self, p: &Path) -> DomainResult<String> {
            self.0
                .lock()
                .unwrap()
                .get(p)
                .cloned()
                .ok_or_else(|| blueprint_domain::DomainError::NotFound(p.display().to_string()))
        }
        fn write_string(&self, p: &Path, c: &str) -> DomainResult<()> {
            self.0.lock().unwrap().insert(p.to_path_buf(), c.to_string());
            Ok(())
        }
        fn exists(&self, p: &Path) -> bool {
            self.0.lock().unwrap().contains_key(p)
        }
        fn home_dir(&self) -> Option<PathBuf> {
            Some(PathBuf::from("/home/asyraf"))
        }
    }

    let state = Arc::new(Mutex::new(MediaState {
        status_stdout: "brave.instance1388579\tPaused\nspotify\tPlaying\n".into(),
        single_player_pause_lag: 2,
        position_stdout: "88.581008\n".into(),
        seek_succeeds: true,
        failing_player: None,
        calls: Vec::new(),
    }));
    let ai = NativeAiSystem::new(MediaMockRunner(state.clone()), MemFs::default());

    // Pause active Spotify (100->90..->0->pause->poll until Paused->restore 1.0),
    // then verify resuming (50->play->60..->100).
    let out = ai.run_shortcut(&["media-play-pause".into()]).unwrap();
    assert_eq!(out, "MEDIA=PLAY_PAUSE player=spotify\n");
    {
        let calls = &state.lock().unwrap().calls;
        let idx_zero = calls
            .iter()
            .position(|c| c == &["playerctl", "-p", "spotify", "volume", "0.000"])
            .expect("must fade volume to 0.000 before pause");
        let idx_pause = calls
            .iter()
            .position(|c| c == &["playerctl", "-p", "spotify", "pause"])
            .expect("must send pause");
        let status_polls: Vec<usize> = calls
            .iter()
            .enumerate()
            .filter_map(|(i, c)| {
                (c == &["playerctl", "-p", "spotify", "status"]).then_some(i)
            })
            .collect();
        let idx_restore = calls
            .iter()
            .rposition(|c| c == &["playerctl", "-p", "spotify", "volume", "1.000"])
            .expect("must restore volume after pause settles");
        assert!(calls.iter().any(|c| c == &["playerctl", "-p", "spotify", "volume", "0.900"]));
        assert!(idx_zero < idx_pause, "fade to 0.000 must happen before pause");
        assert_eq!(
            status_polls.len(),
            3,
            "must poll player status until lag clears and Paused is confirmed"
        );
        assert!(
            idx_pause < status_polls[0] && *status_polls.last().unwrap() < idx_restore,
            "volume must only be restored AFTER Paused status is confirmed"
        );
    }
    state.lock().unwrap().status_stdout =
        "brave.instance1388579\tPaused\nspotify\tPaused\n".into();
    let out = ai.run_shortcut(&["media-play-pause".into()]).unwrap();
    assert_eq!(out, "MEDIA=PLAY_PAUSE player=spotify\n");
    {
        let calls = &state.lock().unwrap().calls;
        assert!(calls.iter().any(|c| c == &["playerctl", "-p", "spotify", "volume", "0.500"]));
        assert!(calls.iter().any(|c| c == &["playerctl", "-p", "spotify", "play"]));
        assert!(calls.iter().any(|c| c == &["playerctl", "-p", "spotify", "volume", "1.000"]));
    }

    // First `media-prev` at 88.5s seeks to 0; rapid second press jumps to previous track even with stale position.
    let out = ai.run_shortcut(&["media-prev".into()]).unwrap();
    assert_eq!(out, "MEDIA=RESTART player=spotify\n");
    let out = ai.run_shortcut(&["media-prev".into()]).unwrap();
    assert_eq!(out, "MEDIA=PREVIOUS player=spotify\n");

    // Non-seekable stream falls back cleanly to `previous`.
    state.lock().unwrap().seek_succeeds = false;
    let out = ai.run_shortcut(&["media-prev".into()]).unwrap();
    assert_eq!(out, "MEDIA=PREVIOUS player=spotify\n");

    // `media-next` targets the active/remembered player.
    let out = ai.run_shortcut(&["media-next".into()]).unwrap();
    assert_eq!(out, "MEDIA=NEXT player=spotify\n");

    // Stale/non-controllable browser MPRIS stub (`No player could handle this command`) must
    // fall back automatically to Spotify instead of failing repeatedly.
    {
        let mut st = state.lock().unwrap();
        st.status_stdout = "brave.instance12730\tPlaying\nspotify\tPaused\n".into();
        st.failing_player = Some("brave.instance12730".into());
    }
    let out = ai.run_shortcut(&["media-play-pause".into()]).unwrap();
    assert_eq!(out, "MEDIA=PLAY_PAUSE player=spotify\n");
    let out = ai.run_shortcut(&["media-next".into()]).unwrap();
    assert_eq!(out, "MEDIA=NEXT player=spotify\n");
    state.lock().unwrap().failing_player = None;

    // No active players returns cleanly without error.
    state.lock().unwrap().status_stdout.clear();
    let out = ai.run_shortcut(&["media-play-pause".into()]).unwrap();
    assert_eq!(out, "MEDIA=NO_PLAYER\n");
}

#[test]
fn helpme_renders_grouped_sorted_layout_with_super_copilot_in_super() {
    use blueprint_domain::helpme::{render_shortcuts, ShortcutGroup};
    use std::path::PathBuf;

    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let rc_xml = std::fs::read_to_string(repo.join("desired/host/zenbook/wayland/labwc/rc.xml")).unwrap();
    let keybinds = parse_labwc_keybinds(&rc_xml);
    let entries = build_shortcuts(&keybinds, true, "/home/asyraf");

    // Super + Copilot belongs in SUPER, while standalone Copilot belongs in COPILOT.
    assert!(entries.iter().any(|e| {
        e.group == ShortcutGroup::Super
            && e.key == "Super + Copilot"
            && e.label == "Ganti mode PC: AI / Default"
    }));
    assert!(!entries
        .iter()
        .any(|e| e.group == ShortcutGroup::Copilot && e.key == "Super + Copilot"));
    assert!(entries.iter().any(|e| {
        e.group == ShortcutGroup::Copilot
            && e.key == "Copilot"
            && e.label == "Pilih aplikasi AI"
    }));

    let rendered = render_shortcuts(&entries);
    let expected = "\
SHORTCUT AKTIF

FUNCTION KEYS (F1–F12)
  F1                    → Speaker: bisukan / bunyikan
  F2                    → Volume turun
  F3                    → Volume naik
  F4                    → Atur lampu keyboard (× / 1–3 / auto)
  F5                    → Kecerahan turun
  F6                    → Kecerahan naik
  F7                    → Ganti mode layar
  F8                    → Pemilih emoji
  F9                    → Mic: bisukan / bunyikan
  F10                   → Mic: AI ANC on / off
  F12                   → Mode HDR (SDR / auto / HDR)

SUPER
  Super + Enter         → Terminal
  Super + Space         → Buka aplikasi
  Super + Copilot       → Ganti mode PC: AI / Default
  Super + B             → Brave
  Super + C             → Chromium
  Super + D             → Tampilkan / sembunyikan desktop
  Super + E             → Maia (file manager)
  Super + F             → Firefox
  Super + G             → GTA V
  Super + K             → Layar nirkabel
  Super + N             → Notifikasi terakhir
  Super + O             → OBS
  Super + P             → Putar layar 90°
  Super + Q             → Matikan PC
  Super + R             → Restart PC
  Super + S             → Spotify
  Super + T             → Telegram
  Super + V             → Riwayat clipboard
  Super + W             → ZapFast
  Super + =             → Kaca pembesar
  Super + 1–4           → Pindah desktop 1–4
  Super + F1–F4         → Pindah desktop 1–4
  Super + ←             → Tempel jendela ke kiri (dinamis)
  Super + →             → Tempel jendela ke kanan (dinamis)
  Super + ↑             → Maksimalkan / naikkan jendela (dinamis)
  Super + ↓             → Pulihkan / turunkan / minimalkan jendela (dinamis)

SUPER + SHIFT
  Super + Shift + G     → Tutup paksa GTA V
  Super + Shift + N     → Jeda / lanjutkan notifikasi
  Super + Shift + Q     → Tidurkan PC
  Super + Shift + R     → Always Standby (cegah tidur)
  Super + Shift + -     → Perkecil kaca pembesar
  Super + Shift + =     → Perbesar kaca pembesar
  Super + Shift + 1–4   → Kirim jendela ke desktop 1–4

SUPER + CTRL
  Super + Ctrl + O      → Keyboard di layar

COPILOT
  Copilot               → Pilih aplikasi AI
  Copilot + A           → Audio: spatial & AI tuning on / off
  Copilot + B           → Bluetooth
  Copilot + C           → Kamera AI
  Copilot + D           → Dikte suara AI
  Copilot + F           → Fokus
  Copilot + G           → Drive Sync
  Copilot + H           → Integrasi HP + layar Wi-Fi
  Copilot + J           → Hotspot
  Copilot + M           → Warna malam
  Copilot + R           → Mode baca
  Copilot + S           → Dev stack lokal
  Copilot + V           → VPN
  Copilot + W           → Wallpaper
  Copilot + Ctrl + C    → Bagi layar (Camera AI)
  Copilot + Ctrl + W    → Live wallpaper

ALT GR
  Alt Gr + 8            → Media: awal lagu / sebelumnya
  Alt Gr + 9            → Media: putar / jeda
  Alt Gr + 0            → Media: lagu berikutnya

ALT
  Alt + Esc             → Jendela ke belakang / fokus
  Alt + Space           → Menu jendela
  Alt + Tab             → Jendela berikutnya
  Alt + F4              → Tutup jendela
  Alt + M               → Maksimalkan / pulihkan jendela
  Alt + Shift + Tab     → Jendela sebelumnya

CTRL + ALT
  Ctrl + Alt + Tab      → Jendela berikutnya
  Ctrl + Alt + ←        → Pindah desktop ke kiri
  Ctrl + Alt + →        → Pindah desktop ke kanan

SHIFT + ALT
  Shift + Alt + ←       → Kirim jendela ke desktop kiri
  Shift + Alt + →       → Kirim jendela ke desktop kanan

LAINNYA
  PrtSc                 → Screenshot layar penuh
  Shift + PrtSc         → Screenshot area
  Ctrl + Shift + Esc    → Monitor proses
";
    assert_eq!(rendered, expected);
}

#[test]
fn howdy_toggle_policy_helpme_guides_and_security_hygiene_work() {
    use blueprint_adapters::native::security::howdy_toggle_with;
    use blueprint_domain::helpme::render_guides;
    use blueprint_domain::security::{
        is_howdy_disabled, parse_howdy_args, set_howdy_disabled_in_ini, HowdyAction,
    };
    use std::cell::Cell;

    // 1. CLI argument parsing + passthrough preservation for upstream /usr/bin/howdy.
    assert_eq!(parse_howdy_args(&[]), HowdyAction::Status);
    assert_eq!(parse_howdy_args(&["status".into()]), HowdyAction::Status);
    assert_eq!(parse_howdy_args(&["help".into()]), HowdyAction::Help);
    assert_eq!(parse_howdy_args(&["--help".into()]), HowdyAction::Help);
    assert_eq!(parse_howdy_args(&["on".into()]), HowdyAction::On);
    assert_eq!(parse_howdy_args(&["off".into()]), HowdyAction::Off);
    assert_eq!(
        parse_howdy_args(&["_set-disabled".into(), "true".into()]),
        HowdyAction::SetDisabledInternal(true)
    );
    assert_eq!(
        parse_howdy_args(&["list".into()]),
        HowdyAction::Passthrough(vec!["list".into()])
    );

    // 2. INI round-trip preserves comments and updates disabled cleanly.
    let sample_ini = "# header\n[core]\n# comment\ndisabled = false\n[video]\ncertainty = 3.5\n";
    let off_ini = set_howdy_disabled_in_ini(sample_ini, true);
    assert!(is_howdy_disabled(&off_ini));
    assert!(off_ini.contains("# header"));
    assert!(off_ini.contains("certainty = 3.5"));
    let on_ini = set_howdy_disabled_in_ini(&off_ini, false);
    assert!(!is_howdy_disabled(&on_ini));

    // Missing key fallback inserts under [core].
    let minimal_ini = "[core]\nworkaround = off\n";
    let minimal_off = set_howdy_disabled_in_ini(minimal_ini, true);
    assert!(is_howdy_disabled(&minimal_off));
    assert!(minimal_off.contains("workaround = off"));

    // 3. Policy: guest always denied; `off` instant without root prompt; `on` requires root password.
    assert!(howdy_toggle_with(true, true, false, || Ok(true), |_| Ok(())).is_err());
    assert!(howdy_toggle_with(true, false, true, || Ok(true), |_| Ok(())).is_err());

    let prompt_called = Cell::new(false);
    let written = Cell::new(None);
    let out_off = howdy_toggle_with(
        false,
        true,
        false,
        || {
            prompt_called.set(true);
            Ok(true)
        },
        |d| {
            written.set(Some(d));
            Ok(())
        },
    )
    .expect("howdy off must succeed immediately");
    assert!(out_off.contains("HOWDY=OFF"));
    assert!(!prompt_called.get(), "howdy off must not prompt for root password");
    assert_eq!(written.get(), Some(true));

    // `on` denied when root password verification fails (fail-closed, no write).
    let wrote_on_deny = Cell::new(false);
    let denied = howdy_toggle_with(
        false,
        false,
        true,
        || Ok(false),
        |_| {
            wrote_on_deny.set(true);
            Ok(())
        },
    );
    assert!(denied.is_err());
    assert!(!wrote_on_deny.get());

    // `on` succeeds when root password verifies.
    let wrote_on_ok = Cell::new(None);
    let out_on = howdy_toggle_with(
        false,
        false,
        true,
        || Ok(true),
        |d| {
            wrote_on_ok.set(Some(d));
            Ok(())
        },
    )
    .expect("howdy on must succeed after root password verification");
    assert!(out_on.contains("HOWDY=ON"));
    assert_eq!(wrote_on_ok.get(), Some(false));

    // `on` when already active is idempotent and does not prompt or write.
    let already_prompt = Cell::new(false);
    let out_same = howdy_toggle_with(
        false,
        true,
        true,
        || {
            already_prompt.set(true);
            Ok(false)
        },
        |_| Ok(()),
    )
    .expect("idempotent howdy on");
    assert!(out_same.contains("sudah aktif"));
    assert!(!already_prompt.get());

    // 4. helpme guides surface KEAMANAN and howdy controls.
    let guides = render_guides();
    assert!(guides.contains("KEAMANAN"));
    assert!(guides.contains("howdy [on|off|status]"));
    assert!(guides.contains("howdy help"));

    // 5. Canonical security hygiene artifacts.
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let sysctl = std::fs::read_to_string(
        repo.join("desired/host/zenbook/etc/sysctl.d/99-blueprint-hardening.conf"),
    )
    .unwrap();
    assert!(sysctl.contains("kernel.kptr_restrict = 1"));
    assert!(sysctl.contains("net.ipv4.conf.all.rp_filter = 1"));

    let capture = std::fs::read_to_string(
        repo.join("desired/host/zenbook/maintenance/capture-map.json"),
    )
    .unwrap();
    assert!(capture.contains("99-blueprint-hardening.conf"));

    let sys_enabled = std::fs::read_to_string(
        repo.join("desired/host/zenbook/maintenance/system-enabled-units.json"),
    )
    .unwrap();
    assert!(!sys_enabled.contains("sshd.service"));

    // 6. Auth prompt context & root password prompt contracts.
    use blueprint_domain::security::{
        AuthPromptContext, FACE_FAIL_ROOT_PROMPT, LOCK_HELP, SECURE_LAUNCH_HELP,
    };
    assert!(FACE_FAIL_ROOT_PROMPT.to_ascii_lowercase().contains("root"));
    assert!(AuthPromptContext::AwakeAppTrigger.allows_dismiss_shortcuts());
    assert!(!AuthPromptContext::AwakeAppTrigger.blocks_all_shortcuts());
    assert!(!AuthPromptContext::SleepOrScreenLock.allows_dismiss_shortcuts());
    assert!(AuthPromptContext::SleepOrScreenLock.blocks_all_shortcuts());
    assert!(SECURE_LAUNCH_HELP.contains("layar penuh") && SECURE_LAUNCH_HELP.contains("Esc"));
    assert!(LOCK_HELP.contains("blokir semua shortcut") && LOCK_HELP.contains("password root"));
    assert!(!sys_enabled.contains("touchegg.service"));
}

#[test]
fn universal_ai_switcher_manages_unlimited_profiles_and_isolation() {
    use std::collections::HashSet;
    use std::path::Path;

    use blueprint_adapters::native::ai_profiles::{
        parse_agy_login_status_identity, parse_agy_oauth_token_identity,
        parse_antigravity_app_storage_identity, parse_claude_config_json_identity,
        parse_codex_auth_json_identity, parse_qwen_credentials_identity, parse_registry_json,
        serialize_registry_json,
    };
    use blueprint_domain::ai::base64_encode;
    use blueprint_domain::ai_profiles::{
        build_isolation_spec, codex_should_inject_projects_cd, decode_jwt_payload_str,
        parse_tool_invocation, profile_data_dir, slugify_segment, unique_slug,
        validate_display_name, AiProfileRegistry, DetectedIdentity, ManagedAiTool, ToolInvocation,
        ADD_ANOTHER_LABEL, DEFAULT_WORKSPACE_NAME, SWITCH_USER_FLAG,
    };
    use blueprint_domain::helpme::render_guides;

    // 1. Consistent `-user` flag and all CLI + desktop command aliases.
    assert_eq!(SWITCH_USER_FLAG, "-user");
    for (cmd, expected) in [
        ("codex", ManagedAiTool::Codex),
        ("claude", ManagedAiTool::Claude),
        ("agy", ManagedAiTool::Agy),
        ("gpt", ManagedAiTool::Gpt),
        ("chatgpt", ManagedAiTool::Gpt),
        ("claude-desktop", ManagedAiTool::ClaudeDesktop),
        ("antigravity", ManagedAiTool::Antigravity),
        ("traycer", ManagedAiTool::Traycer),
        ("qwen", ManagedAiTool::Qwen),
    ] {
        assert_eq!(ManagedAiTool::parse_command(cmd), Some(expected));
        assert_eq!(DomainId::parse(cmd), Some(DomainId::Ai));
    }

    assert_eq!(
        parse_tool_invocation(&["-user".into()]),
        ToolInvocation::SelectThenLaunch {
            forwarded_args: vec![]
        }
    );
    assert_eq!(
        parse_tool_invocation(&["-user".into(), "--model".into(), "o3".into()]),
        ToolInvocation::SelectThenLaunch {
            forwarded_args: vec!["--model".into(), "o3".into()]
        }
    );
    assert_eq!(
        parse_tool_invocation(&["exec".into(), "-user".into()]),
        ToolInvocation::LaunchActive {
            forwarded_args: vec!["exec".into(), "-user".into()]
        }
    );

    // 2. Unlimited accounts and workspaces: 5 accounts x (1 personal + 3 workspaces) = 20 profiles.
    let mut reg = AiProfileRegistry::default();
    let data_home = Path::new("/home/asyraf/.local/share");
    let mut unique_dirs = HashSet::new();
    for acc_idx in 1..=5 {
        let acc_name = format!("Account {acc_idx}");
        let acc_id = reg.add_account(ManagedAiTool::Codex, &acc_name).unwrap();
        unique_dirs.insert(profile_data_dir(
            data_home,
            ManagedAiTool::Codex,
            &acc_id,
            DEFAULT_WORKSPACE_NAME,
        ));
        for ws_idx in 1..=3 {
            let ws_name = format!("Workspace {ws_idx}");
            let (aid, wid) = reg
                .add_workspace(ManagedAiTool::Codex, &acc_id, &ws_name)
                .unwrap();
            assert_eq!(aid, acc_id);
            unique_dirs.insert(profile_data_dir(data_home, ManagedAiTool::Codex, &aid, &wid));
        }
    }
    assert_eq!(reg.profile_count(ManagedAiTool::Codex), 20);
    assert_eq!(unique_dirs.len(), 20);

    // Adding a 6th account proves no hardcoded limit exists.
    let acc6 = reg.add_account(ManagedAiTool::Codex, "Account 6").unwrap();
    reg.set_active(ManagedAiTool::Codex, &acc6, DEFAULT_WORKSPACE_NAME)
        .unwrap();
    assert_eq!(reg.profile_count(ManagedAiTool::Codex), 21);

    // 3. JSON round-trip preserves all profiles and active selection.
    let json = serialize_registry_json(&reg);
    let parsed = parse_registry_json(&json).unwrap();
    assert_eq!(parsed, reg);
    let (active_acc, active_ws) = parsed.active_profile(ManagedAiTool::Codex).unwrap();
    assert_eq!(active_acc.name, "Account 6");
    assert_eq!(active_ws.name, "personal");

    // 4. Native default preservation (only when signed-in identity is detected), slug safety, rename, remove.
    assert!(!reg.ensure_native_default(ManagedAiTool::Agy, None));
    assert!(reg.ensure_native_default(
        ManagedAiTool::Agy,
        Some(DetectedIdentity {
            account_name: "asyraf@gmail.com".into(),
            workspace_name: Some("personal".into()),
            provider_key: Some("asyraf@gmail.com".into()),
        }),
    ));
    assert!(!reg.ensure_native_default(
        ManagedAiTool::Agy,
        Some(DetectedIdentity {
            account_name: "other@gmail.com".into(),
            workspace_name: Some("personal".into()),
            provider_key: None,
        }),
    ));
    let (agy_acc, agy_ws) = reg.active_profile(ManagedAiTool::Agy).unwrap();
    assert_eq!(agy_acc.name, "asyraf@gmail.com");
    assert!(agy_ws.native);

    // 4b. Auto-detection parsers (Codex JWT, Claude .claude.json, agy status, Antigravity app_storage).
    let make_jwt = |payload_json: &str| -> String {
        let h = base64_encode(br#"{"alg":"RS256","typ":"JWT"}"#)
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_string();
        let p = base64_encode(payload_json.as_bytes())
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_string();
        format!("{h}.{p}.sig")
    };
    let personal_jwt = make_jwt(
        r#"{"email":"liyay568@gmail.com","https://api.openai.com/auth":{"chatgpt_account_id":"acc-pers","chatgpt_plan_type":"plus","organizations":[{"id":"org-1","title":"Personal","is_default":true}]}}"#,
    );
    assert!(decode_jwt_payload_str(&personal_jwt)
        .unwrap()
        .contains("liyay568@gmail.com"));
    let codex_personal = parse_codex_auth_json_identity(&format!(
        r#"{{"auth_mode":"chatgpt","tokens":{{"id_token":"{personal_jwt}","account_id":"acc-pers"}}}}"#
    ))
    .unwrap();
    assert_eq!(codex_personal.account_name, "liyay568@gmail.com");
    assert_eq!(codex_personal.workspace_name.as_deref(), Some("personal"));
    assert_eq!(codex_personal.provider_key.as_deref(), Some("acc-pers"));

    let team_jwt = make_jwt(
        r#"{"email":"liyay568@gmail.com","https://api.openai.com/auth":{"chatgpt_account_id":"acc-team-1","chatgpt_plan_type":"team","organization_id":"org-t1","organizations":[{"id":"org-1","title":"Personal","is_default":true},{"id":"org-t1","title":"IDN Team","is_default":false}]}}"#,
    );
    let codex_team = parse_codex_auth_json_identity(&format!(
        r#"{{"auth_mode":"chatgpt","tokens":{{"id_token":"{team_jwt}","account_id":"acc-team-1"}}}}"#
    ))
    .unwrap();
    assert_eq!(codex_team.account_name, "liyay568@gmail.com");
    assert_eq!(codex_team.workspace_name.as_deref(), Some("IDN Team"));
    assert_eq!(codex_team.provider_key.as_deref(), Some("acc-team-1"));

    let untitled_team_jwt = make_jwt(
        r#"{"email":"liyay568@gmail.com","https://api.openai.com/auth":{"chatgpt_account_id":"acc-team-2","chatgpt_plan_type":"team","organizations":[{"id":"org-api","title":"Unrelated API Org","is_default":true}]}}"#,
    );
    let codex_team2 = parse_codex_auth_json_identity(&format!(
        r#"{{"auth_mode":"chatgpt","tokens":{{"id_token":"{untitled_team_jwt}","account_id":"acc-team-2"}}}}"#
    ))
    .unwrap();
    assert_eq!(codex_team2.account_name, "liyay568@gmail.com");
    assert_eq!(codex_team2.workspace_name, None);

    // Grouping 1 personal + 2 workspaces under one detected email without duplicates.
    let mut auto_reg = AiProfileRegistry::default();
    auto_reg
        .register_detected_profile(ManagedAiTool::Codex, "s-11111111".into(), codex_personal, None, true)
        .unwrap();
    auto_reg
        .register_detected_profile(ManagedAiTool::Codex, "s-22222222".into(), codex_team, None, true)
        .unwrap();
    auto_reg
        .register_detected_profile(ManagedAiTool::Codex, "s-33333333".into(), codex_team2, None, true)
        .unwrap();
    let st = auto_reg.app_state(ManagedAiTool::Codex).unwrap();
    assert_eq!(st.accounts.len(), 1);
    assert_eq!(st.accounts[0].name, "liyay568@gmail.com");
    let ws_names: Vec<&str> = st.accounts[0]
        .workspaces
        .iter()
        .map(|w| w.name.as_str())
        .collect();
    assert_eq!(ws_names, vec!["personal", "IDN Team", "workspace 1"]);

    let claude_id = parse_claude_config_json_identity(
        r#"{"oauthAccount":{"emailAddress":"dev@acme.io","organizationName":"Acme Corp","organizationUuid":"org-99"}}"#,
    )
    .unwrap();
    assert_eq!(claude_id.account_name, "dev@acme.io");
    assert_eq!(claude_id.workspace_name.as_deref(), Some("Acme Corp"));

    let agy_id =
        parse_agy_login_status_identity("Signed in as asyrafmubarak738@gmail.com (Google OAuth).\n")
            .unwrap();
    assert_eq!(agy_id.account_name, "asyrafmubarak738@gmail.com");

    let agy_tok_id = parse_agy_oauth_token_identity(
        r#"{"auth_method":"oauth","id_token_email":"asyrafmubarak738@gmail.com","token":"redacted"}"#,
    )
    .unwrap();
    assert_eq!(agy_tok_id.account_name, "asyrafmubarak738@gmail.com");
    assert_eq!(
        agy_tok_id.provider_key.as_deref(),
        Some("asyrafmubarak738@gmail.com")
    );

    let qwen_sub_id = parse_qwen_credentials_identity(
        r#"{"baseUrl":"https://auth.qwen.ai","revision":"rev-1234","tokens":{"access_token":"x"}}"#,
        "account 1",
    )
    .unwrap();
    assert_eq!(qwen_sub_id.account_name, "account 1");
    assert_eq!(qwen_sub_id.provider_key.as_deref(), Some("qwen-sub-rev-1234"));

    // Distinct Codex API keys get distinct non-reversible fingerprints (never collide).
    let api1 = parse_codex_auth_json_identity(r#"{"OPENAI_API_KEY":"sk-alpha-1"}"#).unwrap();
    let api2 = parse_codex_auth_json_identity(r#"{"OPENAI_API_KEY":"sk-beta-2"}"#).unwrap();
    assert_ne!(api1.provider_key, api2.provider_key);

    // Credential-mixing guard: matching by provider_key distinguishes Personal vs Team under 1 email.
    assert_eq!(
        auto_reg.find_workspace_for_identity(
            ManagedAiTool::Codex,
            &DetectedIdentity {
                account_name: "liyay568@gmail.com".into(),
                workspace_name: Some("personal".into()),
                provider_key: Some("acc-team-1".into()),
            }
        ),
        Some(("liyay568-gmail-com".into(), "idn-team".into()))
    );
    assert_eq!(
        auto_reg.find_workspace_for_identity(
            ManagedAiTool::Codex,
            &DetectedIdentity {
                account_name: "liyay568@gmail.com".into(),
                workspace_name: Some("personal".into()),
                provider_key: Some("brand-new-org".into()),
            }
        ),
        None
    );

    let agy_desk_id = parse_antigravity_app_storage_identity(
        r#"{"agy.onboarding.lastLoginUsername":"asyrafmubarak738@gmail.com"}"#,
    )
    .unwrap();
    assert_eq!(agy_desk_id.account_name, "asyrafmubarak738@gmail.com");

    assert!(validate_display_name("").is_err());
    assert!(validate_display_name("   ").is_err());
    assert!(validate_display_name(ADD_ANOTHER_LABEL).is_err());
    assert!(validate_display_name("bad\nname").is_err());
    assert_eq!(slugify_segment("Workspace 1 / Team"), "workspace-1-team");
    assert_eq!(unique_slug("a-1", &["a-1", "a-1-2"]), "a-1-3");

    reg.rename_entry(ManagedAiTool::Codex, "Account 6", None, "Kerja Utama")
        .unwrap();
    assert_eq!(
        reg.active_profile(ManagedAiTool::Codex).unwrap().0.name,
        "Kerja Utama"
    );
    reg.remove_entry(ManagedAiTool::Codex, "account-6", None)
        .unwrap();
    assert!(reg.active_profile(ManagedAiTool::Codex).is_none());
    assert_eq!(reg.profile_count(ManagedAiTool::Codex), 20);

    // 5. Shared-by-default Auth-Only Swap for CLIs; minimal proven isolation for Desktop apps.
    let pdir = Path::new("/data/ai-profiles/test/acc-b/ws-1");
    let codex_iso = build_isolation_spec(ManagedAiTool::Codex, pdir, false, "acc-b", "ws-1", &[]);
    assert!(codex_iso.prepend_args.is_empty());
    assert!(codex_iso.required_dirs.is_empty());
    assert!(!codex_iso.env.iter().any(|(k, _)| k == "CODEX_HOME"));

    let claude_iso = build_isolation_spec(ManagedAiTool::Claude, pdir, false, "acc-b", "ws-1", &[]);
    assert!(claude_iso.prepend_args.is_empty());
    assert!(claude_iso.required_dirs.is_empty());
    assert!(!claude_iso.env.iter().any(|(k, _)| k == "CLAUDE_CONFIG_DIR"));

    let agy_iso = build_isolation_spec(ManagedAiTool::Agy, pdir, false, "acc-b", "ws-1", &[]);
    assert!(agy_iso.prepend_args.is_empty());
    assert!(agy_iso.required_dirs.is_empty());
    assert!(agy_iso
        .env
        .contains(&("AGY_CLI_FORCE_FILE_TOKEN_STORAGE".into(), "1".into())));

    let qwen_iso = build_isolation_spec(ManagedAiTool::Qwen, pdir, false, "acc-b", "ws-1", &[]);
    assert!(qwen_iso.prepend_args.is_empty());
    assert!(qwen_iso.required_dirs.is_empty());
    assert!(!qwen_iso.env.iter().any(|(k, _)| k == "QWEN_HOME"));

    let gpt_iso = build_isolation_spec(ManagedAiTool::Gpt, pdir, false, "acc-b", "ws-1", &[]);
    assert!(gpt_iso
        .prepend_args
        .contains(&format!("--user-data-dir={}/user-data", pdir.display())));
    assert!(gpt_iso.env.contains(&(
        "CODEX_ELECTRON_USER_DATA_PATH".into(),
        format!("{}/user-data", pdir.display())
    )));
    assert!(gpt_iso.env.contains(&(
        "CODEX_HOME".into(),
        format!("{}/codex-home", pdir.display())
    )));

    let claude_desk_iso =
        build_isolation_spec(ManagedAiTool::ClaudeDesktop, pdir, false, "acc-b", "ws-1", &[]);
    assert!(claude_desk_iso
        .prepend_args
        .contains(&format!("--user-data-dir={}/user-data", pdir.display())));
    assert!(claude_desk_iso.env.contains(&(
        "CLAUDE_CONFIG_DIR".into(),
        format!("{}/claude-config", pdir.display())
    )));

    let agy_desk_iso =
        build_isolation_spec(ManagedAiTool::Antigravity, pdir, false, "acc-b", "ws-1", &[]);
    assert!(agy_desk_iso
        .prepend_args
        .contains(&format!("--user-data-dir={}/user-data", pdir.display())));
    assert!(agy_desk_iso.env.contains(&(
        "XDG_CONFIG_HOME".into(),
        format!("{}/xdg-config", pdir.display())
    )));
    assert!(agy_desk_iso.env.contains(&(
        "ANTIGRAVITY_GEMINI_DIR".into(),
        format!("{}/gemini-dir", pdir.display())
    )));
    assert!(agy_desk_iso
        .env
        .contains(&("AGY_CLI_FORCE_FILE_TOKEN_STORAGE".into(), "1".into())));

    let traycer_iso =
        build_isolation_spec(ManagedAiTool::Traycer, pdir, false, "acc-b", "ws-1", &[]);
    assert!(traycer_iso
        .prepend_args
        .contains(&format!("--user-data-dir={}/user-data", pdir.display())));

    // Native desktop profile does not inject overrides.
    let native_iso =
        build_isolation_spec(ManagedAiTool::Gpt, pdir, true, "default", "personal", &[]);
    assert!(native_iso.prepend_args.is_empty());
    assert!(!native_iso.env.iter().any(|(k, _)| k == "CODEX_HOME"));

    // 6. Codex home-launched ~/projects working root rule preserved safely.
    let home = Path::new("/home/asyraf");
    assert!(codex_should_inject_projects_cd(home, home, &[]));
    assert!(codex_should_inject_projects_cd(
        home,
        home,
        &["--model".into(), "o3".into()]
    ));
    assert!(!codex_should_inject_projects_cd(
        home,
        home,
        &["login".into()]
    ));
    assert!(!codex_should_inject_projects_cd(
        home,
        home,
        &["--version".into()]
    ));
    assert!(!codex_should_inject_projects_cd(
        Path::new("/home/asyraf/projects/app"),
        home,
        &[]
    ));

    // 7. helpme unifies AI CLI guides under `ai help`; AI_PROFILE_HELP reflects Auth-Only Swap.
    let guides = render_guides();
    assert!(guides.contains("ai help"));
    assert!(!guides.contains("ai-launcher help"));
    assert!(!guides.contains("ai profile help"));
    assert!(blueprint_domain::ai_profiles::AI_PROFILE_HELP.contains("1 shared environment"));
    assert!(!blueprint_domain::ai_profiles::AI_PROFILE_HELP.contains("hapus direktori data"));
    assert!(blueprint_domain::ai::AI_LAUNCHER_HELP.contains("<app> -user"));
    assert!(blueprint_domain::ai::PC_HEALTH_HELP.contains("pc-health"));
}

#[test]
fn universal_ai_switcher_shares_ui_policy_without_replacing_private_profile_files() {
    use blueprint_adapters::native::ai_profiles::prepare_isolation_on_disk;
    use blueprint_domain::ai_profiles::{build_isolation_spec_for_slot, ManagedAiTool};
    use std::fs;
    use std::os::unix::fs::symlink;

    let home = std::env::temp_dir().join(format!("bp-ui-{}", std::process::id()));
    fs::create_dir(&home).unwrap();
    let policy = home.join("UI.md");
    fs::write(&policy, "shared UI guidance").unwrap();
    for (tool, root, config, rule) in [
        (ManagedAiTool::Gpt, ".codex", "codex-home", "AGENTS.md"),
        (ManagedAiTool::ClaudeDesktop, ".claude", "claude-config", "rules/ui-design.md"),
        (ManagedAiTool::Antigravity, ".gemini/config", "gemini-dir/config", "rules/ui-design.md"),
    ] {
        let native = home.join(root).join(rule);
        fs::create_dir_all(native.parent().unwrap()).unwrap();
        symlink(&policy, native).unwrap();
        for slot in ["existing", "new", "custom"] {
            let dir = home.join(tool.id()).join(slot);
            let iso = dir.join(config);
            let target = iso.join(rule);
            if slot != "new" {
                fs::create_dir_all(target.parent().unwrap()).unwrap();
                fs::write(iso.join("private"), "keep").unwrap();
            }
            if slot == "custom" {
                fs::write(&target, "profile rule").unwrap();
            }
            let spec = build_isolation_spec_for_slot(tool, &dir, false, slot, &[]);
            for _ in 0..2 {
                prepare_isolation_on_disk(&home, tool, &dir, false, &spec).unwrap();
            }
            if slot == "custom" {
                assert_eq!(fs::read_to_string(&target).unwrap(), "profile rule");
            } else {
                assert_eq!(target.canonicalize().unwrap(), policy);
            }
            if slot != "new" {
                assert_eq!(fs::read_to_string(iso.join("private")).unwrap(), "keep");
            }
        }
    }
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn universal_ai_switcher_e2e_cli_and_desktop_dispatch() {
    use std::fs;
    use std::os::unix::fs::{symlink, PermissionsExt};
    use std::process::Command;
    use std::thread;
    use std::time::Duration;

    let bp_bin = std::path::PathBuf::from(env!("CARGO_BIN_EXE_blueprint"));
    let root = std::env::temp_dir().join(format!(
        "bp-ai-switcher-e2e-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let home = root.join("home");
    let wrap_bin = home.join("bin");
    let local_bin = home.join(".local/bin");
    let real_bin = root.join("real-bin");
    let traycer_dir = home.join("projects/ai/traycer");
    fs::create_dir_all(&wrap_bin).unwrap();
    fs::create_dir_all(&local_bin).unwrap();
    fs::create_dir_all(&real_bin).unwrap();
    fs::create_dir_all(&traycer_dir).unwrap();

    // Seed native shared configs/skills so we can prove Desktop minimal isolation symlinks them.
    fs::create_dir_all(home.join(".codex/skills")).unwrap();
    fs::write(home.join(".codex/config.toml"), "model = \"o3\"\n").unwrap();
    fs::write(home.join(".codex/AGENTS.md"), "# shared rules\n").unwrap();
    fs::create_dir_all(home.join(".claude/skills")).unwrap();
    fs::create_dir_all(home.join(".config/Claude")).unwrap();
    fs::write(
        home.join(".config/Claude/claude_desktop_config.json"),
        "{\"mcpServers\":{\"shared\":{}}}\n",
    )
    .unwrap();
    fs::create_dir_all(home.join(".gemini/antigravity/brain")).unwrap();
    fs::create_dir_all(home.join(".gemini/config")).unwrap();

    // Install stub upstream binaries that record their resolved path, env, and argv.
    let write_stub = |path: &std::path::Path, out_file: &std::path::Path| {
        let script = format!(
            "#!/bin/sh\n\
             printf 'BIN=%s\\nCODEX_HOME=%s\\nCODEX_ELECTRON_USER_DATA_PATH=%s\\nCLAUDE_CONFIG_DIR=%s\\nAGY_CLI_FORCE_FILE_TOKEN_STORAGE=%s\\nANTIGRAVITY_GEMINI_DIR=%s\\nQWEN_HOME=%s\\nXDG_CONFIG_HOME=%s\\nARGS=%s\\n' \
             \"$0\" \"$CODEX_HOME\" \"$CODEX_ELECTRON_USER_DATA_PATH\" \"$CLAUDE_CONFIG_DIR\" \"$AGY_CLI_FORCE_FILE_TOKEN_STORAGE\" \"$ANTIGRAVITY_GEMINI_DIR\" \"$QWEN_HOME\" \"$XDG_CONFIG_HOME\" \"$*\" > '{}'\n",
            out_file.display()
        );
        fs::write(path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    };

    let caps = root.join("caps");
    fs::create_dir_all(&caps).unwrap();
    write_stub(&real_bin.join("codex"), &caps.join("codex.txt"));
    write_stub(&local_bin.join("claude"), &caps.join("claude.txt"));
    write_stub(&real_bin.join("agy"), &caps.join("agy.txt"));
    write_stub(&real_bin.join("qwen"), &caps.join("qwen.txt"));
    write_stub(&real_bin.join("chatgpt"), &caps.join("gpt.txt"));
    write_stub(&real_bin.join("claude-desktop"), &caps.join("claude-desktop.txt"));
    write_stub(&real_bin.join("antigravity"), &caps.join("antigravity.txt"));
    write_stub(&traycer_dir.join("Traycer.AppImage"), &caps.join("traycer.txt"));

    // Multi-call symlinks placed ahead of real_bin in PATH (just like ~/bin on live OS).
    for name in [
        "codex",
        "claude",
        "agy",
        "gpt",
        "chatgpt",
        "claude-desktop",
        "antigravity",
        "traycer",
        "qwen",
        "ai",
        "ai-launcher",
        "ai-profile",
        "pc-health",
    ] {
        symlink(&bp_bin, wrap_bin.join(name)).unwrap();
    }

    let test_path = format!(
        "{}:{}:/usr/bin:/bin",
        wrap_bin.display(),
        real_bin.display()
    );
    let run_bp = |bin: &std::path::Path, args: &[&str]| {
        Command::new(bin)
            .args(args)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env("PATH", &test_path)
            .env("APP_LIFECYCLE_ACTIVE", "1")
            .env_remove("DISPLAY")
            .env_remove("WAYLAND_DISPLAY")
            .env_remove("CODEX_HOME")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("QWEN_HOME")
            .output()
            .unwrap()
    };

    // 1. Configure profiles across ALL CLI and Desktop apps and verify last-active launch.
    let add_and_use = |app: &str, acc: &str, ws: &str| {
        let o1 = run_bp(&wrap_bin.join("ai-profile"), &["add", app, acc, ws]);
        assert!(o1.status.success(), "{app} add failed: {:?}", o1);
        let o2 = run_bp(&wrap_bin.join("ai-profile"), &["use", app, acc, ws]);
        assert!(o2.status.success(), "{app} use failed: {:?}", o2);
    };

    add_and_use("codex", "Account B", "Workspace 2");
    let out = run_bp(&wrap_bin.join("codex"), &["--model", "o3"]);
    assert!(out.status.success(), "codex launch failed: {:?}", out);
    let codex_cap = fs::read_to_string(caps.join("codex.txt")).unwrap();
    assert!(codex_cap.contains("CODEX_HOME=\n"), "CLI must share ~/.codex: {codex_cap}");
    assert!(codex_cap.contains("ARGS=--model o3"));

    add_and_use("claude", "Team A", "Workspace 1");
    let out = run_bp(&wrap_bin.join("claude"), &["--version"]);
    assert!(out.status.success(), "claude launch failed: {:?}", out);
    let claude_cap = fs::read_to_string(caps.join("claude.txt")).unwrap();
    assert!(claude_cap.contains("CLAUDE_CONFIG_DIR=\n"), "CLI must share ~/.claude: {claude_cap}");
    assert!(claude_cap.contains("ARGS=--version"));

    add_and_use("agy", "Google B", "Personal");
    let out = run_bp(&wrap_bin.join("agy"), &["login", "--status"]);
    assert!(out.status.success(), "agy launch failed: {:?}", out);
    let agy_cap = fs::read_to_string(caps.join("agy.txt")).unwrap();
    assert!(agy_cap.contains("AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1"));
    assert!(agy_cap.contains("ARGS=login --status\n"), "agy CLI must share ~/.gemini/antigravity-cli: {agy_cap}");

    add_and_use("qwen", "Qwen A", "Workspace 1");
    let out = run_bp(&wrap_bin.join("qwen"), &["--help"]);
    assert!(out.status.success(), "qwen launch failed: {:?}", out);
    let qwen_cap = fs::read_to_string(caps.join("qwen.txt")).unwrap();
    assert!(qwen_cap.contains("QWEN_HOME=\n"), "qwen CLI must share ~/.qwen: {qwen_cap}");

    // Desktop apps spawn detached; poll briefly for stub output.
    let wait_cap = |name: &str| -> String {
        let path = caps.join(name);
        for _ in 0..50 {
            if let Ok(text) = fs::read_to_string(&path) {
                if !text.is_empty() {
                    return text;
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("desktop stub `{name}` did not write capture file");
    };

    // `gpt` and `chatgpt` share the same active profile state and wire shared Codex config/skills.
    add_and_use("gpt", "OpenAI B", "Workspace 3");
    let out = run_bp(&wrap_bin.join("chatgpt"), &[]);
    assert!(out.status.success(), "chatgpt launch failed: {:?}", out);
    let gpt_cap = wait_cap("gpt.txt");
    assert!(gpt_cap.contains("--user-data-dir="));
    assert!(gpt_cap.contains("ai-profiles/gpt/openai-b/workspace-3/user-data"));
    assert!(gpt_cap.contains("CODEX_ELECTRON_USER_DATA_PATH="));
    assert!(gpt_cap.contains("CODEX_HOME="));
    assert!(gpt_cap.contains("ai-profiles/gpt/openai-b/workspace-3/codex-home"));
    let gpt_codex_iso = home.join(".local/share/arch-blueprint/ai-profiles/gpt/openai-b/workspace-3/codex-home");
    assert!(gpt_codex_iso.join("config.toml").symlink_metadata().unwrap().file_type().is_symlink());
    assert!(gpt_codex_iso.join("AGENTS.md").symlink_metadata().unwrap().file_type().is_symlink());
    assert!(gpt_codex_iso.join("skills").symlink_metadata().unwrap().file_type().is_symlink());

    add_and_use("claude-desktop", "Anthropic B", "Personal");
    assert!(run_bp(&wrap_bin.join("claude-desktop"), &[]).status.success());
    let cd_cap = wait_cap("claude-desktop.txt");
    assert!(cd_cap.contains("ai-profiles/claude-desktop/anthropic-b/personal/user-data"));
    assert!(cd_cap.contains("ai-profiles/claude-desktop/anthropic-b/personal/claude-config"));
    let cd_root = home.join(".local/share/arch-blueprint/ai-profiles/claude-desktop/anthropic-b/personal");
    assert!(cd_root.join("user-data/claude_desktop_config.json").symlink_metadata().unwrap().file_type().is_symlink());
    assert!(cd_root.join("claude-config/skills").symlink_metadata().unwrap().file_type().is_symlink());

    add_and_use("antigravity", "Google Desk", "Workspace 1");
    assert!(run_bp(&wrap_bin.join("antigravity"), &[]).status.success());
    let agyd_cap = wait_cap("antigravity.txt");
    assert!(agyd_cap.contains("ai-profiles/antigravity/google-desk/workspace-1/user-data"));
    assert!(agyd_cap.contains("XDG_CONFIG_HOME="));
    assert!(agyd_cap.contains("ai-profiles/antigravity/google-desk/workspace-1/xdg-config"));
    assert!(agyd_cap.contains("ANTIGRAVITY_GEMINI_DIR="));
    assert!(agyd_cap.contains("ai-profiles/antigravity/google-desk/workspace-1/gemini-dir"));
    assert!(agyd_cap.contains("AGY_CLI_FORCE_FILE_TOKEN_STORAGE=1"));
    let agyd_gemini = home.join(".local/share/arch-blueprint/ai-profiles/antigravity/google-desk/workspace-1/gemini-dir");
    assert!(agyd_gemini.join("antigravity").symlink_metadata().unwrap().file_type().is_symlink());
    assert!(agyd_gemini.join("config").symlink_metadata().unwrap().file_type().is_symlink());

    add_and_use("traycer", "Traycer B", "Personal");
    assert!(run_bp(&wrap_bin.join("traycer"), &[]).status.success());
    let traycer_cap = wait_cap("traycer.txt");
    assert!(traycer_cap.contains("ai-profiles/traycer/traycer-b/personal/user-data"));

    // Non-TTY `-user` fails cleanly instead of hanging.
    let non_tty = run_bp(&wrap_bin.join("codex"), &["-user"]);
    assert!(!non_tty.status.success());
    assert!(String::from_utf8_lossy(&non_tty.stderr).contains("TTY"));

    // Unified `ai help`, `ai launcher help/--check`, `ai-launcher help`, `pc-health help`, and desktop `--help`.
    let ai_help = run_bp(&wrap_bin.join("ai"), &["help"]);
    assert!(ai_help.status.success());
    let ai_help_txt = String::from_utf8_lossy(&ai_help.stdout);
    assert!(ai_help_txt.contains("<app> -user"));
    assert!(ai_help_txt.contains("ai profile"));
    assert!(ai_help_txt.contains("ai launcher"));

    let ai_launcher_sub_help = run_bp(&wrap_bin.join("ai"), &["launcher", "help"]);
    assert!(ai_launcher_sub_help.status.success());
    assert!(String::from_utf8_lossy(&ai_launcher_sub_help.stdout).contains("ai-launcher"));

    let ai_launcher_sub_check = run_bp(&wrap_bin.join("ai"), &["launcher", "--check"]);
    assert!(ai_launcher_sub_check.status.success());
    assert!(String::from_utf8_lossy(&ai_launcher_sub_check.stdout).contains("GPT=READY"));

    let pc_health_help = run_bp(&wrap_bin.join("pc-health"), &["help"]);
    assert!(pc_health_help.status.success());
    assert!(String::from_utf8_lossy(&pc_health_help.stdout).contains("pc-health"));

    for desk in ["gpt", "chatgpt", "claude-desktop", "antigravity", "traycer"] {
        let help_out = run_bp(&wrap_bin.join(desk), &["--help"]);
        assert!(help_out.status.success(), "{desk} --help failed: {:?}", help_out);
        let txt = String::from_utf8_lossy(&help_out.stdout);
        assert!(txt.contains(&format!("{desk} -user")), "{desk} --help missing -user: {txt}");
        assert!(txt.contains("ai help"));
    }

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn universal_ai_switcher_auth_only_swap_refresh_migration_and_guards() {
    use std::fs;
    use std::os::unix::fs::{symlink, MetadataExt, PermissionsExt};
    use std::process::Command;

    use blueprint_adapters::native::ai_profiles::load_registry;
    use blueprint_domain::ai::base64_encode;
    use blueprint_domain::ai_profiles::ManagedAiTool;

    let bp_bin = std::path::PathBuf::from(env!("CARGO_BIN_EXE_blueprint"));
    let root = std::env::temp_dir().join(format!(
        "bp-ai-auth-swap-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let home = root.join("home");
    let wrap_bin = home.join("bin");
    let real_bin = root.join("real-bin");
    let tools_dir = home.join("projects/.tools");
    let codex_real = tools_dir.join("codex");
    let claude_real = tools_dir.join("claude");
    let gemini_real = tools_dir.join("gemini");
    let qwen_real = tools_dir.join("qwen");

    for d in [
        &wrap_bin,
        &real_bin,
        &codex_real,
        &claude_real,
        &gemini_real.join("antigravity-cli"),
        &qwen_real,
        &home.join(".local/bin"),
    ] {
        fs::create_dir_all(d).unwrap();
    }
    // Mirror the live Arch Blueprint symlink layout (~/.codex, ~/.claude, ~/.claude.json, ~/.gemini, ~/.qwen).
    symlink(&codex_real, home.join(".codex")).unwrap();
    symlink(&claude_real, home.join(".claude")).unwrap();
    symlink(&gemini_real, home.join(".gemini")).unwrap();
    symlink(&qwen_real, home.join(".qwen")).unwrap();
    fs::write(
        tools_dir.join("claude.json"),
        "{\n  \"mcpServers\": {\"shared-mcp\": {\"command\": \"echo\"}},\n  \"userID\": \"u-shared\"\n}\n",
    )
    .unwrap();
    symlink(tools_dir.join("claude.json"), home.join(".claude.json")).unwrap();

    // Shared non-account-bound state that must NEVER be split or altered across account switches.
    fs::write(codex_real.join("config.toml"), "model = \"gpt-5.4\"\n").unwrap();
    fs::write(codex_real.join("AGENTS.md"), "# Shared Agent Rules\n").unwrap();
    fs::write(codex_real.join("history.jsonl"), "{\"prompt\":\"keep-me\"}\n").unwrap();
    fs::write(gemini_real.join("antigravity-cli/settings.json"), "{\"theme\":\"dark\"}\n").unwrap();
    fs::write(qwen_real.join("settings.json"), "{\"ui\":\"compact\"}\n").unwrap();

    let daemon_log = root.join("codex-daemon-calls.log");
    let codex_stub = real_bin.join("codex");
    fs::write(
        &codex_stub,
        format!(
            "#!/bin/sh\n\
             if [ \"$1\" = \"app-server\" ] && [ \"$2\" = \"daemon\" ]; then\n\
               echo \"DAEMON:$*\" >> '{}'\n\
               exit 0\n\
             fi\n\
             exit 0\n",
            daemon_log.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&codex_stub, fs::Permissions::from_mode(0o755)).unwrap();

    for (name, path) in [
        ("claude", home.join(".local/bin/claude")),
        ("agy", real_bin.join("agy")),
        ("qwen", real_bin.join("qwen")),
    ] {
        fs::write(&path, format!("#!/bin/sh\n# {name}\nexit 0\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    for name in ["codex", "claude", "agy", "qwen", "ai-profile"] {
        symlink(&bp_bin, wrap_bin.join(name)).unwrap();
    }

    let make_codex_auth = |email: &str, acc_id: &str, plan: &str, access: &str, refresh: &str| -> String {
        let hdr = base64_encode(br#"{"alg":"RS256","typ":"JWT"}"#)
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_string();
        let pl_json = format!(
            r#"{{"email":"{email}","https://api.openai.com/auth":{{"chatgpt_account_id":"{acc_id}","chatgpt_plan_type":"{plan}"}}}}"#
        );
        let pl = base64_encode(pl_json.as_bytes())
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_string();
        format!(
            "{{\"auth_mode\":\"chatgpt\",\"tokens\":{{\"id_token\":\"{hdr}.{pl}.sig\",\"access_token\":\"{access}\",\"refresh_token\":\"{refresh}\",\"account_id\":\"{acc_id}\"}}}}\n"
        )
    };

    // 1. Seed legacy 3-profile Codex layout (no ~/.codex/auth.json yet, legacy dir with missing provider_key).
    let codex_vault_root = home.join(".local/share/arch-blueprint/ai-profiles/codex");
    let alice_dir = codex_vault_root.join("alice-gmail-com/personal");
    let bob_dir = codex_vault_root.join("s-22222222");
    let team_dir = codex_vault_root.join("s-33333333");
    for d in [&alice_dir, &bob_dir, &team_dir] {
        fs::create_dir_all(d).unwrap();
    }
    let alice_auth_v1 = make_codex_auth("alice@gmail.com", "acct-alice-pers", "plus", "acc_v1", "rt_v1");
    let alice_auth_refreshed = make_codex_auth("alice@gmail.com", "acct-alice-pers", "plus", "acc_v2_refreshed", "rt_v2_rotated");
    let bob_auth = make_codex_auth("bob@gmail.com", "acct-bob-pers", "prolite", "bob_tok", "bob_rt");
    let team_auth = make_codex_auth("alice@gmail.com", "acct-alice-team", "team", "team_tok", "team_rt");
    let carol_auth = make_codex_auth("carol@gmail.com", "acct-carol-new", "plus", "carol_tok", "carol_rt");

    fs::write(alice_dir.join("auth.json"), &alice_auth_v1).unwrap();
    fs::write(alice_dir.join("legacy-marker.txt"), "do-not-delete\n").unwrap();
    fs::write(bob_dir.join("auth.json"), &bob_auth).unwrap();
    fs::write(team_dir.join("auth.json"), &team_auth).unwrap();

    fs::create_dir_all(home.join(".config/arch-blueprint")).unwrap();
    fs::write(
        home.join(".config/arch-blueprint/ai-profiles.json"),
        r#"{
  "version": 1,
  "apps": {
    "codex": {
      "active_account": "alice-gmail-com",
      "active_workspace": "personal",
      "accounts": [
        {
          "id": "alice-gmail-com",
          "name": "alice@gmail.com",
          "workspaces": [
            { "id": "personal", "name": "personal", "native": false },
            { "id": "workspace-1", "name": "workspace 1", "native": false, "dir": "s-33333333", "provider_key": "acct-alice-team" }
          ]
        },
        {
          "id": "bob-gmail-com",
          "name": "bob@gmail.com",
          "workspaces": [
            { "id": "personal", "name": "personal", "native": false, "dir": "s-22222222", "provider_key": "acct-bob-pers" }
          ]
        }
      ]
    },
    "agy": {
      "active_account": "alice-gmail-com",
      "active_workspace": "personal",
      "accounts": [
        {
          "id": "alice-gmail-com",
          "name": "alice@gmail.com",
          "workspaces": [
            { "id": "personal", "name": "personal", "native": true }
          ]
        }
      ]
    }
  }
}
"#,
    )
    .unwrap();

    let test_path = format!("{}:{}:/usr/bin:/bin", wrap_bin.display(), real_bin.display());
    let run = |bin: &str, args: &[&str]| {
        Command::new(wrap_bin.join(bin))
            .args(args)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .env("XDG_DATA_HOME", home.join(".local/share"))
            .env("PATH", &test_path)
            .env_remove("CODEX_HOME")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("QWEN_HOME")
            .output()
            .unwrap()
    };

    // 1a. First `codex` launch migrates active legacy vault -> ~/.codex/auth.json (0600, regular file, nlink=1)
    //     without deleting old profile directories and backfills missing provider_key.
    assert!(run("codex", &["--version"]).status.success());
    let live_codex_auth = codex_real.join("auth.json");
    assert_eq!(fs::read_to_string(&live_codex_auth).unwrap(), alice_auth_v1);
    let meta = fs::symlink_metadata(&live_codex_auth).unwrap();
    assert!(!meta.file_type().is_symlink());
    assert_eq!(meta.nlink(), 1);
    assert_eq!(meta.permissions().mode() & 0o777, 0o600);
    assert!(alice_dir.join("legacy-marker.txt").exists(), "legacy profile data must never be deleted");
    let reg = load_registry(&home).unwrap();
    let (_, active_ws) = reg.active_profile(ManagedAiTool::Codex).unwrap();
    assert_eq!(active_ws.provider_key.as_deref(), Some("acct-alice-pers"));

    // 1b. Token refresh durability + daemon restart proof (only when daemon is running & auth changes).
    // Spawn a dummy background sleep invoked via a symlink named `codex` so daemon.pid detection is live.
    let sleep_codex = root.join("fake-codex-daemon/codex");
    fs::create_dir_all(sleep_codex.parent().unwrap()).unwrap();
    symlink("/bin/sleep", &sleep_codex).unwrap();
    let mut dummy_daemon = Command::new(&sleep_codex).arg("30").spawn().unwrap();
    fs::create_dir_all(codex_real.join("app-server-daemon")).unwrap();
    fs::write(
        codex_real.join("app-server-daemon/daemon.pid"),
        format!("{{\"pid\":{}}}\n", dummy_daemon.id()),
    )
    .unwrap();

    // Simulate Codex refreshing alice's access/refresh token in-place during a session.
    fs::write(&live_codex_auth, &alice_auth_refreshed).unwrap();

    // Fast path: plain `codex` with SAME active profile syncs refresh to vault with ZERO daemon restart!
    assert!(run("codex", &["--version"]).status.success());
    assert_eq!(fs::read_to_string(alice_dir.join("auth.json")).unwrap(), alice_auth_refreshed);
    assert!(!daemon_log.exists(), "fast path must NOT restart daemon when auth did not switch");

    // Switch to bob: must sync alice's refreshed token, install bob, AND restart running daemon once!
    assert!(run("ai-profile", &["use", "codex", "bob@gmail.com", "personal"]).status.success());
    assert_eq!(fs::read_to_string(&live_codex_auth).unwrap(), bob_auth);
    assert_eq!(fs::read_to_string(alice_dir.join("auth.json")).unwrap(), alice_auth_refreshed);
    let dlog = fs::read_to_string(&daemon_log).unwrap();
    assert_eq!(dlog.lines().count(), 1, "daemon must restart once on actual switch: {dlog}");
    assert!(dlog.contains("DAEMON:app-server daemon restart"));

    // Switch to alice's Team workspace under same email: distinct provider_key keeps Personal & Team separate!
    assert!(run("ai-profile", &["use", "codex", "alice@gmail.com", "workspace 1"]).status.success());
    assert_eq!(fs::read_to_string(&live_codex_auth).unwrap(), team_auth);

    // Switch back to alice/personal: must restore the REFRESHED token (not v1)!
    assert!(run("ai-profile", &["use", "codex", "alice@gmail.com", "personal"]).status.success());
    assert_eq!(fs::read_to_string(&live_codex_auth).unwrap(), alice_auth_refreshed);

    let _ = dummy_daemon.kill();
    let _ = dummy_daemon.wait();

    // 1c. Credential-mixing guard: external manual login as Carol must NOT overwrite Alice's vault!
    fs::write(&live_codex_auth, &carol_auth).unwrap();
    assert!(run("codex", &["--version"]).status.success());
    assert_eq!(
        fs::read_to_string(alice_dir.join("auth.json")).unwrap(),
        alice_auth_refreshed,
        "external Carol login must NEVER overwrite Alice's vault"
    );
    let reg = load_registry(&home).unwrap();
    let (carol_acc, _) = reg.active_profile(ManagedAiTool::Codex).unwrap();
    assert_eq!(carol_acc.name, "carol@gmail.com");

    // 1d. Shared Codex config/rules/history remained 100% untouched across all switches!
    assert_eq!(fs::read_to_string(codex_real.join("config.toml")).unwrap(), "model = \"gpt-5.4\"\n");
    assert_eq!(fs::read_to_string(codex_real.join("AGENTS.md")).unwrap(), "# Shared Agent Rules\n");
    assert_eq!(fs::read_to_string(codex_real.join("history.jsonl")).unwrap(), "{\"prompt\":\"keep-me\"}\n");

    // 1e. Dead `add another` crash recovery + live `add another` concurrency lock.
    let mut dummy_live = Command::new("/bin/sleep").arg("30").spawn().unwrap();
    {
        let mut r = load_registry(&home).unwrap();
        r.app_state_mut(ManagedAiTool::Codex).pending.push(
            blueprint_domain::ai_profiles::PendingProfile {
                dir: "__auth_login__".into(),
                hint_account_id: None,
                pid: Some(dummy_live.id()),
                prev_account: Some("alice-gmail-com".into()),
                prev_workspace: Some("personal".into()),
            },
        );
        let body = blueprint_adapters::native::ai_profiles::serialize_registry_json(&r);
        fs::write(home.join(".config/arch-blueprint/ai-profiles.json"), body).unwrap();
    }
    let blocked = run("ai-profile", &["use", "codex", "bob@gmail.com", "personal"]);
    assert!(!blocked.status.success(), "must refuse switch while another add-another is alive");
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("masih berjalan"));

    // Kill the fake login process and remove live auth.json to simulate SIGKILL mid-login -> auto-recovers alice!
    let _ = dummy_live.kill();
    let _ = dummy_live.wait();
    fs::remove_file(&live_codex_auth).unwrap();
    assert!(run("codex", &["--version"]).status.success());
    assert_eq!(fs::read_to_string(&live_codex_auth).unwrap(), alice_auth_refreshed);

    // 2. Claude Code Auth-Only Swap: preserves ~/.claude.json symlink & mcpServers, swaps ONLY
    //    .credentials.json (0600, regular file, nlink=1) + `oauthAccount`.
    fs::write(claude_real.join(".credentials.json"), "{\"claudeAiOauth\":{\"accessToken\":\"tok-a\"}}\n").unwrap();
    fs::write(
        tools_dir.join("claude.json"),
        "{\n  \"mcpServers\": {\"shared-mcp\": {\"command\": \"echo\"}},\n  \"oauthAccount\": {\"emailAddress\": \"devA@acme.io\", \"organizationName\": \"Org A\", \"organizationUuid\": \"org-a\"},\n  \"userID\": \"u-shared\"\n}\n",
    )
    .unwrap();
    assert!(run("claude", &["--version"]).status.success());

    // Pre-populate second Claude account vault and switch between A and B.
    let claude_b_dir = home.join(".local/share/arch-blueprint/ai-profiles/claude/devb-acme-io/org-b");
    fs::create_dir_all(&claude_b_dir).unwrap();
    fs::write(claude_b_dir.join(".credentials.json"), "{\"claudeAiOauth\":{\"accessToken\":\"tok-b\"}}\n").unwrap();
    fs::write(
        claude_b_dir.join("oauth_account.json"),
        "{\"oauthAccount\":{\"emailAddress\":\"devB@acme.io\",\"organizationName\":\"Org B\",\"organizationUuid\":\"org-b\"}}\n",
    )
    .unwrap();
    assert!(run("ai-profile", &["add", "claude", "devB@acme.io", "Org B"]).status.success());
    assert!(run("ai-profile", &["use", "claude", "devB@acme.io", "Org B"]).status.success());

    // Verify symlink preserved, shared mcpServers preserved, oauthAccount & .credentials.json swapped!
    assert!(home.join(".claude.json").symlink_metadata().unwrap().file_type().is_symlink());
    let claude_json_b = fs::read_to_string(tools_dir.join("claude.json")).unwrap();
    assert!(claude_json_b.contains("\"shared-mcp\""));
    assert!(claude_json_b.contains("\"u-shared\""));
    assert!(claude_json_b.contains("\"devB@acme.io\""));
    assert!(!claude_json_b.contains("\"devA@acme.io\""));
    let creds_meta = fs::symlink_metadata(claude_real.join(".credentials.json")).unwrap();
    assert!(!creds_meta.file_type().is_symlink());
    assert_eq!(creds_meta.nlink(), 1);
    assert_eq!(creds_meta.permissions().mode() & 0o777, 0o600);
    assert!(fs::read_to_string(claude_real.join(".credentials.json")).unwrap().contains("tok-b"));

    // Switch back to Account A and confirm A's credentials + shared mcpServers are both intact.
    assert!(run("ai-profile", &["use", "claude", "devA@acme.io", "Org A"]).status.success());
    let claude_json_a = fs::read_to_string(tools_dir.join("claude.json")).unwrap();
    assert!(claude_json_a.contains("\"shared-mcp\""));
    assert!(claude_json_a.contains("\"devA@acme.io\""));
    assert!(fs::read_to_string(claude_real.join(".credentials.json")).unwrap().contains("tok-a"));

    // 3. Agy Auth-Only Swap: migrates legacy `native: true` entry & swaps ONLY antigravity-oauth-token.
    let agy_tok_a = "{\"auth_method\":\"oauth\",\"id_token_email\":\"alice@gmail.com\",\"token\":\"agy-a\"}\n";
    let agy_tok_b = "{\"auth_method\":\"oauth\",\"id_token_email\":\"bob@gmail.com\",\"token\":\"agy-b\"}\n";
    fs::write(gemini_real.join("antigravity-cli/antigravity-oauth-token"), agy_tok_a).unwrap();
    assert!(run("agy", &["--version"]).status.success());
    let agy_b_dir = home.join(".local/share/arch-blueprint/ai-profiles/agy/bob-gmail-com/personal");
    fs::create_dir_all(&agy_b_dir).unwrap();
    fs::write(agy_b_dir.join("antigravity-oauth-token"), agy_tok_b).unwrap();
    assert!(run("ai-profile", &["add", "agy", "bob@gmail.com", "personal"]).status.success());
    assert!(run("ai-profile", &["use", "agy", "bob@gmail.com", "personal"]).status.success());
    assert_eq!(
        fs::read_to_string(gemini_real.join("antigravity-cli/antigravity-oauth-token")).unwrap(),
        agy_tok_b
    );
    assert_eq!(
        fs::read_to_string(gemini_real.join("antigravity-cli/settings.json")).unwrap(),
        "{\"theme\":\"dark\"}\n"
    );
    assert!(run("ai-profile", &["use", "agy", "alice@gmail.com", "personal"]).status.success());
    assert_eq!(
        fs::read_to_string(gemini_real.join("antigravity-cli/antigravity-oauth-token")).unwrap(),
        agy_tok_a
    );

    // 4. Qwen Auth-Only Swap: swaps ONLY subscription_credentials.json as regular 0600 file (O_NOFOLLOW safe).
    let qwen_a = "{\"baseUrl\":\"https://auth.qwen.ai\",\"revision\":\"rev-a\",\"tokens\":{\"access_token\":\"qa\"}}\n";
    let qwen_b = "{\"baseUrl\":\"https://auth.qwen.ai\",\"revision\":\"rev-b\",\"tokens\":{\"access_token\":\"qb\"}}\n";
    fs::write(qwen_real.join("subscription_credentials.json"), qwen_a).unwrap();
    assert!(run("qwen", &["--version"]).status.success());
    let qwen_b_dir = home.join(".local/share/arch-blueprint/ai-profiles/qwen/qwen-b/personal");
    fs::create_dir_all(&qwen_b_dir).unwrap();
    fs::write(qwen_b_dir.join("subscription_credentials.json"), qwen_b).unwrap();
    assert!(run("ai-profile", &["add", "qwen", "Qwen B", "personal"]).status.success());
    assert!(run("ai-profile", &["use", "qwen", "Qwen B", "personal"]).status.success());
    let qmeta = fs::symlink_metadata(qwen_real.join("subscription_credentials.json")).unwrap();
    assert!(!qmeta.file_type().is_symlink());
    assert_eq!(qmeta.nlink(), 1);
    assert_eq!(qmeta.permissions().mode() & 0o777, 0o600);
    assert_eq!(fs::read_to_string(qwen_real.join("subscription_credentials.json")).unwrap(), qwen_b);
    assert_eq!(fs::read_to_string(qwen_real.join("settings.json")).unwrap(), "{\"ui\":\"compact\"}\n");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn terminal_banner_cli_and_bash_init_contract() {
    let bin = env!("CARGO_BIN_EXE_blueprint");

    let help = std::process::Command::new(bin)
        .args(["banner", "--help"])
        .output()
        .unwrap();
    assert!(help.status.success());
    let help_text = String::from_utf8_lossy(&help.stdout);
    assert!(help_text.contains("blueprint banner"));

    let plain = std::process::Command::new(bin)
        .args(["banner", "--plain"])
        .output()
        .unwrap();
    assert!(plain.status.success(), "stderr: {}", String::from_utf8_lossy(&plain.stderr));
    let line = String::from_utf8(plain.stdout).unwrap();
    assert!(line.ends_with('\n'));
    let trimmed = line.trim_end_matches('\n');
    assert!(!trimmed.contains('\n'), "banner must be a single line: {trimmed:?}");
    assert!(!trimmed.contains('\x1b'), "--plain must not emit ANSI escapes: {trimmed:?}");

    let parts: Vec<&str> = trimmed.split(" • ").collect();
    assert_eq!(parts.len(), 6, "expected 6 fields (jam, tgl, baterai, ram, wifi, bt), got: {parts:?}");
    // HH.MM
    assert_eq!(parts[0].len(), 5);
    assert_eq!(&parts[0][2..3], ".");
    // hari/DD/MM/YYYY
    let date_segs: Vec<&str> = parts[1].split('/').collect();
    assert_eq!(date_segs.len(), 4, "invalid date format: {}", parts[1]);
    assert!(
        ["minggu", "senin", "selasa", "rabu", "kamis", "jumat", "sabtu"].contains(&date_segs[0]),
        "unexpected weekday: {}",
        date_segs[0]
    );
    // RAM contains gb/
    assert!(parts[3].contains("gb/"), "unexpected ram segment: {}", parts[3]);

    let colored = std::process::Command::new(bin)
        .args(["banner", "--color"])
        .output()
        .unwrap();
    assert!(colored.status.success());
    let colored_text = String::from_utf8(colored.stdout).unwrap();
    assert!(colored_text.contains("\x1b[1;97m"));
    assert!(colored_text.contains("\x1b[90m • \x1b[0m"));

    let repo = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let bash_init = std::fs::read_to_string(
        repo.join("desired/host/zenbook/bin/bash-init.bash"),
    )
    .unwrap();
    assert!(
        bash_init.contains("BLUEPRINT_BANNER_TTY"),
        "bash-init must scope banner deduplication per TTY so TTY1 -> labwc does not suppress Alacritty PTYs"
    );
    assert!(
        !bash_init.contains("BLUEPRINT_BANNER_SHOWN"),
        "global boolean BLUEPRINT_BANNER_SHOWN leaks from TTY1 login into labwc and breaks Super+Enter after reboot"
    );
    assert!(bash_init.contains("\"$HOME/.local/bin/blueprint\" banner"));
}

#[test]
fn wifi_pass_resolves_active_connection_named_profile_and_helpme_guides() {
    use blueprint_adapters::native::network::NativeNetworkManager;
    use blueprint_adapters::native::system::OsFileSystem;
    use blueprint_domain::helpme::render_guides;
    use blueprint_domain::network::{
        parse_wifi_args, select_active_wifi_profile, WifiAction, WIFI_HELP,
    };
    use blueprint_ports::{NetworkPort, ProcessOutput};

    // 1. Domain CLI argument parsing for active (`wifi pass`) and explicit (`wifi pass "PROFILE"`).
    assert_eq!(parse_wifi_args(&["pass".into()]).unwrap(), WifiAction::Pass(None));
    assert_eq!(
        parse_wifi_args(&["pass".into(), "Rumah 5G".into()]).unwrap(),
        WifiAction::Pass(Some("Rumah 5G".into()))
    );
    assert!(parse_wifi_args(&["pass".into(), "   ".into()]).is_err());
    assert!(parse_wifi_args(&["pass".into(), "A".into(), "B".into()]).is_err());

    // 2. Active Wi-Fi selection skips local hotspot and preserves colons in profile names.
    let active_table = "\
        11111111-1111-1111-1111-111111111111:loopback:lo\n\
        22222222-2222-2222-2222-222222222222:802-11-wireless:arch-blueprint-hotspot\n\
        33333333-3333-3333-3333-333333333333:802-11-wireless:Kantor:5G\n";
    assert_eq!(
        select_active_wifi_profile(active_table, "arch-blueprint-hotspot"),
        Some((
            "33333333-3333-3333-3333-333333333333".into(),
            "Kantor:5G".into()
        ))
    );
    assert_eq!(
        select_active_wifi_profile(
            "22222222-2222-2222-2222-222222222222:802-11-wireless:arch-blueprint-hotspot\n",
            "arch-blueprint-hotspot",
        ),
        None
    );

    // 3. Adapter resolves active Wi-Fi UUID without leaking hotspot, preserves PSK spaces, and renders QR.
    let connected_mgr = NativeNetworkManager::new(
        MockRunner {
            handler: Box::new(|prog, args| {
                assert_eq!(prog, "nmcli");
                if args.ends_with(&["connection", "show", "--active"]) {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "aaa-111:802-11-wireless:arch-blueprint-hotspot\nbbb-222:802-11-wireless:Kopi:Fast\n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-s", "-g", "802-11-wireless-security.psk", "connection", "show", "uuid", "bbb-222"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: " pass with space \n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-g", "802-11-wireless.ssid", "connection", "show", "uuid", "bbb-222"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "Kopi:Fast\n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-g", "802-11-wireless-security.key-mgmt", "connection", "show", "uuid", "bbb-222"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "wpa-psk\n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-g", "802-11-wireless.hidden", "connection", "show", "uuid", "bbb-222"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "no\n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-s", "-g", "802-11-wireless-security.psk", "connection", "show", "SavedWiFi"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "rahasia123\n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-g", "802-11-wireless.ssid", "connection", "show", "SavedWiFi"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "SavedWiFi\n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-g", "802-11-wireless-security.key-mgmt", "connection", "show", "SavedWiFi"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "wpa-psk\n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-g", "802-11-wireless.hidden", "connection", "show", "SavedWiFi"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "no\n".into(),
                        stderr: String::new(),
                    })
                } else if args == ["-s", "-g", "802-11-wireless-security.psk", "connection", "show", "OpenCafe"] {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "\n".into(),
                        stderr: String::new(),
                    })
                } else {
                    panic!("unexpected nmcli args: {args:?}");
                }
            }),
        },
        OsFileSystem,
    );
    let active_out = connected_mgr.wifi_pass(None).unwrap();
    assert!(active_out.starts_with("CONNECTION=Kopi:Fast\nPASSWORD= pass with space \n\n"));
    assert!(active_out.contains("\x1b[30;47m"));
    assert!(active_out.contains('█') || active_out.contains('▀') || active_out.contains('▄'));

    let saved_out = connected_mgr.wifi_pass(Some("SavedWiFi")).unwrap();
    assert!(saved_out.starts_with("CONNECTION=SavedWiFi\nPASSWORD=rahasia123\n\n"));
    assert!(saved_out.contains("\x1b[30;47m"));
    assert!(connected_mgr.wifi_pass(Some("OpenCafe")).is_err());

    // 4. Open connected Wi-Fi reports clearly with QR; disconnected Wi-Fi returns error.
    let open_mgr = NativeNetworkManager::new(
        MockRunner {
            handler: Box::new(|_, args| {
                if args.ends_with(&["connection", "show", "--active"]) {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "ccc-333:802-11-wireless:AirportFree\n".into(),
                        stderr: String::new(),
                    })
                } else if args.contains(&"802-11-wireless.ssid") {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "AirportFree\n".into(),
                        stderr: String::new(),
                    })
                } else {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "\n".into(),
                        stderr: String::new(),
                    })
                }
            }),
        },
        OsFileSystem,
    );
    let open_out = open_mgr.wifi_pass(None).unwrap();
    assert!(open_out.starts_with("CONNECTION=AirportFree\nPASSWORD=(tidak ada / jaringan terbuka)\n\n"));
    assert!(open_out.contains("\x1b[30;47m"));

    let offline_mgr = NativeNetworkManager::new(
        MockRunner {
            handler: Box::new(|_, _| {
                Ok(ProcessOutput {
                    status_code: Some(0),
                    stdout: "111:loopback:lo\n".into(),
                    stderr: String::new(),
                })
            }),
        },
        OsFileSystem,
    );
    assert!(offline_mgr.wifi_pass(None).is_err());

    // 5. `wifi help` and `helpme` surface `wifi pass [PROFILE]` and `wifi qr`.
    assert!(WIFI_HELP.contains("wifi pass [\"PROFILE\"]"));
    assert!(WIFI_HELP.contains("wifi qr [FILE]"));
    assert!(WIFI_HELP.contains("Wi-Fi yang sedang terhubung"));
    let guides = render_guides();
    assert!(guides.contains("JARINGAN"));
    assert!(guides.contains("wifi pass [PROFILE]"));
    assert!(guides.contains("wifi qr"));
}

#[test]
fn f4_keyboard_backlight_cycles_off_1_2_3_auto_and_osd_handles_auto_off() {
    use blueprint_adapters::native::audio::NativeWirePlumberAudio;
    use blueprint_adapters::native::daemons::kbd_auto_was_active_in;
    use blueprint_domain::display::{next_kbd_hw_cycle, KbdCycleStep, KBD_HELP};
    use blueprint_ports::{AudioPort, CommandRunner, ProcessOutput};
    use std::sync::{Arc, Mutex};

    // 1. Pure 5-state F4 hardware transition table: × -> 1 -> 2 -> 3 -> auto -> ×.
    assert_eq!(next_kbd_hw_cycle(false, 1), KbdCycleStep::Manual(1));
    assert_eq!(next_kbd_hw_cycle(false, 2), KbdCycleStep::Manual(2));
    assert_eq!(next_kbd_hw_cycle(false, 3), KbdCycleStep::Manual(3));
    assert_eq!(next_kbd_hw_cycle(false, 0), KbdCycleStep::Auto);
    // Exiting AUTO in dark room (EC wrapped 3 -> 0) and bright/idle room (EC stepped 0 -> 1) both land on ×.
    assert_eq!(next_kbd_hw_cycle(true, 0), KbdCycleStep::Manual(0));
    assert_eq!(next_kbd_hw_cycle(true, 1), KbdCycleStep::Manual(0));
    assert_eq!(KbdCycleStep::Manual(0).osd_label(), "×");
    assert_eq!(KbdCycleStep::Manual(1).osd_label(), "1");
    assert_eq!(KbdCycleStep::Manual(2).osd_label(), "2");
    assert_eq!(KbdCycleStep::Manual(3).osd_label(), "3");
    assert_eq!(KbdCycleStep::Auto.osd_label(), "auto");
    assert!(KBD_HELP.contains("× -> 1 -> 2 -> 3 -> auto"));

    // 2. Owner-state detection used by `zenbook-kbd-osd-watch` to avoid races with `kbd _watch`.
    let tmp = std::env::temp_dir().join(format!("bp-kbd-cycle-test-{}", std::process::id()));
    let kbd_dir = tmp.join("arch-blueprint/kbd");
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&kbd_dir).unwrap();
    let owner = kbd_dir.join("owner.json");
    assert!(!kbd_auto_was_active_in(&tmp));

    std::fs::write(&owner, "{\"state\":\"OFF\",\"level\":0,\"typing_idle\":false}\n").unwrap();
    assert!(!kbd_auto_was_active_in(&tmp));

    // Fresh MANUAL record (written milliseconds earlier by `kbd _watch` on the same F4 event) counts as active.
    std::fs::write(&owner, "{\"state\":\"MANUAL\",\"level\":0,\"typing_idle\":false}\n").unwrap();
    assert!(kbd_auto_was_active_in(&tmp));

    // Dead PID in AUTO record must not falsely report active.
    std::fs::write(
        &owner,
        "{\"state\":\"AUTO\",\"pid\":99999999,\"start\":\"0\",\"token\":\"deadbeef\",\"typing_idle\":false}\n",
    )
    .unwrap();
    assert!(!kbd_auto_was_active_in(&tmp));
    let _ = std::fs::remove_dir_all(&tmp);

    // 3. `zenbook-osd keyboard auto` and `zenbook-osd keyboard off`.
    struct KbdOsdMock {
        cur: Arc<Mutex<u32>>,
        calls: Arc<Mutex<Vec<Vec<String>>>>,
    }
    impl CommandRunner for KbdOsdMock {
        fn run(&self, program: &str, args: &[&str]) -> blueprint_domain::DomainResult<ProcessOutput> {
            let mut rec = vec![program.to_string()];
            rec.extend(args.iter().map(|s| s.to_string()));
            self.calls.lock().unwrap().push(rec);
            if program == "brightnessctl" {
                if args.ends_with(&["get"]) {
                    return Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: format!("{}\n", *self.cur.lock().unwrap()),
                        stderr: String::new(),
                    });
                }
                if args.ends_with(&["max"]) {
                    return Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "3\n".into(),
                        stderr: String::new(),
                    });
                }
                if args.len() >= 2 && args[args.len() - 2] == "set" {
                    *self.cur.lock().unwrap() = args[args.len() - 1].parse().unwrap();
                }
            }
            Ok(ProcessOutput {
                status_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
            })
        }
        fn run_interactive(&self, _: &str, _: &[&str]) -> blueprint_domain::DomainResult<i32> {
            Ok(0)
        }
    }

    let cur = Arc::new(Mutex::new(1));
    let calls = Arc::new(Mutex::new(Vec::new()));
    let osd = NativeWirePlumberAudio::new(KbdOsdMock {
        cur: cur.clone(),
        calls: calls.clone(),
    });

    assert_eq!(osd.run_osd("keyboard", "auto").unwrap(), "auto\n");
    assert_eq!(osd.run_osd("keyboard", "off").unwrap(), "×\n");
    assert_eq!(*cur.lock().unwrap(), 0);
    assert!(calls
        .lock()
        .unwrap()
        .iter()
        .any(|c| c.first().map(String::as_str) == Some("brightnessctl") && c.ends_with(&["set".into(), "0".into()])));

    // When LED is already 0, `off` skips redundant brightnessctl set and still reports ×.
    calls.lock().unwrap().clear();
    assert_eq!(osd.run_osd("keyboard", "off").unwrap(), "×\n");
    assert!(!calls
        .lock()
        .unwrap()
        .iter()
        .any(|c| c.ends_with(&["set".into(), "0".into()])));
}

#[test]
fn smart_auto_bat_policy_hysteresis_process_matching_and_manual_override_work() {
    use blueprint_app::NativePowerAdapter;
    use blueprint_domain::power::{
        compute_cpu_percent, is_heavy_workload_process, parse_bat_args,
        parse_proc_stat_cpu_totals, AutoBatAction, AutoBatSample, AutoBatState, AutoBatTracker,
        BatAction, EppLevel, FullChargeGuard, IdlePolicy, ThermalProfile, VramPreset, BAT_HELP,
    };
    use blueprint_ports::{
        BatterySnapshot, CommandInvocation, DomainAdapter, EppSnapshot, PowerPort, VramSnapshot,
    };
    use std::sync::{Arc, Mutex};

    // 1. CLI parsing for `bat auto`.
    assert_eq!(
        parse_bat_args(&["auto".into()]).unwrap(),
        vec![BatAction::Auto(AutoBatAction::Status)]
    );
    assert_eq!(
        parse_bat_args(&["auto".into(), "on".into()]).unwrap(),
        vec![BatAction::Auto(AutoBatAction::On)]
    );
    assert_eq!(
        parse_bat_args(&["auto".into(), "off".into()]).unwrap(),
        vec![BatAction::Auto(AutoBatAction::Off)]
    );
    assert!(parse_bat_args(&["auto".into(), "bogus".into()]).is_err());
    assert!(BAT_HELP.contains("bat auto [on|off|status]"));

    // 2. Hysteresis state machine: everyday normal, low battery <=10% (exit >=15% / AC), <=5% hard lock, heavy apps, AC sustained load.
    let mut tr = AutoBatTracker::default();
    let d = tr.step(
        AutoBatSample {
            on_ac: false,
            battery_percent: 20,
            heavy_app_active: false,
            cpu_percent: 5,
            gpu_percent: 2,
        },
        5,
    );
    assert_eq!((d.profile, d.epp), (ThermalProfile::Balanced, EppLevel::BalancePerformance));

    // Drop to 10% on battery -> Quiet + Power.
    let d = tr.step(
        AutoBatSample {
            on_ac: false,
            battery_percent: 10,
            heavy_app_active: false,
            cpu_percent: 10,
            gpu_percent: 0,
        },
        5,
    );
    assert_eq!((d.profile, d.epp, d.reason), (ThermalProfile::Quiet, EppLevel::Power, "low-battery"));

    // Hysteresis at 12% on battery keeps Quiet even if heavy app opens.
    let d = tr.step(
        AutoBatSample {
            on_ac: false,
            battery_percent: 12,
            heavy_app_active: true,
            cpu_percent: 50,
            gpu_percent: 50,
        },
        5,
    );
    assert_eq!(d.profile, ThermalProfile::Quiet);

    // Drop to 5% on battery -> critical-battery-lock.
    let d = tr.step(
        AutoBatSample {
            on_ac: false,
            battery_percent: 5,
            heavy_app_active: true,
            cpu_percent: 50,
            gpu_percent: 50,
        },
        5,
    );
    assert_eq!(
        (d.profile, d.epp, d.reason),
        (ThermalProfile::Quiet, EppLevel::Power, "critical-battery-lock")
    );

    // Plugging AC at 8% (5-15%) clears critical lock & low-battery quiet and returns to Balanced (or Performance if heavy app).
    let d = tr.step(
        AutoBatSample {
            on_ac: true,
            battery_percent: 8,
            heavy_app_active: false,
            cpu_percent: 10,
            gpu_percent: 5,
        },
        5,
    );
    assert_eq!((d.profile, d.epp, d.reason), (ThermalProfile::Balanced, EppLevel::BalancePerformance, "balanced"));

    // Heavy app on AC boosts immediately to Performance.
    let d = tr.step(
        AutoBatSample {
            on_ac: true,
            battery_percent: 8,
            heavy_app_active: true,
            cpu_percent: 40,
            gpu_percent: 40,
        },
        5,
    );
    assert_eq!((d.profile, d.epp, d.reason), (ThermalProfile::Performance, EppLevel::Performance, "heavy-app"));

    // Closing heavy app returns immediately to Balanced.
    let d = tr.step(
        AutoBatSample {
            on_ac: true,
            battery_percent: 25,
            heavy_app_active: false,
            cpu_percent: 10,
            gpu_percent: 5,
        },
        5,
    );
    assert_eq!((d.profile, d.epp), (ThermalProfile::Balanced, EppLevel::BalancePerformance));

    // Sustained compute load on AC: 10s burst stays Balanced, 15s sustained enters Performance.
    for _ in 0..2 {
        let d = tr.step(
            AutoBatSample {
                on_ac: true,
                battery_percent: 80,
                heavy_app_active: false,
                cpu_percent: 85,
                gpu_percent: 10,
            },
            5,
        );
        assert_eq!(d.profile, ThermalProfile::Balanced);
    }
    let d = tr.step(
        AutoBatSample {
            on_ac: true,
            battery_percent: 80,
            heavy_app_active: false,
            cpu_percent: 85,
            gpu_percent: 10,
        },
        5,
    );
    assert_eq!((d.profile, d.epp, d.reason), (ThermalProfile::Performance, EppLevel::Performance, "ac-sustained-load"));

    // Cooldown hysteresis: stays boosted for 15s below 45%, steps down at 20s.
    for _ in 0..3 {
        let d = tr.step(
            AutoBatSample {
                on_ac: true,
                battery_percent: 80,
                heavy_app_active: false,
                cpu_percent: 20,
                gpu_percent: 5,
            },
            5,
        );
        assert_eq!(d.profile, ThermalProfile::Performance);
    }
    let d = tr.step(
        AutoBatSample {
            on_ac: true,
            battery_percent: 80,
            heavy_app_active: false,
            cpu_percent: 20,
            gpu_percent: 5,
        },
        5,
    );
    assert_eq!(d.profile, ThermalProfile::Balanced);

    // High CPU/GPU on battery NEVER boosts to Performance (no heavy app).
    for _ in 0..5 {
        let d = tr.step(
            AutoBatSample {
                on_ac: false,
                battery_percent: 70,
                heavy_app_active: false,
                cpu_percent: 95,
                gpu_percent: 90,
            },
            5,
        );
        assert_eq!(d.profile, ThermalProfile::Balanced);
    }

    // 3. Heavy workload process matcher & /proc/stat CPU parser.
    assert!(is_heavy_workload_process("GTA5.exe", &[]));
    assert!(is_heavy_workload_process(
        "wine64-preloader",
        &[
            "/usr/bin/wine64-preloader".into(),
            "C:\\Games\\GTA5\\PlayGTAV.exe".into(),
        ]
    ));
    assert!(is_heavy_workload_process("llama-server", &[]));
    assert!(is_heavy_workload_process("obs", &[]));
    assert!(!is_heavy_workload_process("rg", &["rg".into(), "GTA5.exe".into()]));
    assert!(!is_heavy_workload_process("brave", &["brave".into()]));

    let p0 = parse_proc_stat_cpu_totals("cpu  100 0 50 850 0 0 0 0 0 0").unwrap();
    let p1 = parse_proc_stat_cpu_totals("cpu  180 0 70 850 0 0 0 0 0 0").unwrap();
    assert_eq!(compute_cpu_percent(p0, p1), 100);
    let p2 = parse_proc_stat_cpu_totals("cpu  180 0 70 950 0 0 0 0 0 0").unwrap();
    assert_eq!(compute_cpu_percent(p1, p2), 0);

    // 4. Manual `bat 1` pauses auto-bat, `<=5%` discharging hard-locks to `bat 1`, charger unlocks freely.
    struct FakePower {
        capacity: Mutex<u8>,
        bat_state: Mutex<String>,
        profile: Mutex<ThermalProfile>,
        auto_state: Mutex<AutoBatState>,
    }
    impl PowerPort for FakePower {
        fn battery_status(&self) -> blueprint_domain::DomainResult<BatterySnapshot> {
            Ok(BatterySnapshot {
                capacity_percent: *self.capacity.lock().unwrap(),
                state: self.bat_state.lock().unwrap().clone(),
                charge_limit_percent: 80,
                thermal_profile: Some(self.profile.lock().unwrap().as_sysfs().into()),
                idle: IdlePolicy::default(),
            })
        }
        fn set_charge_limit(&self, l: u8) -> blueprint_domain::DomainResult<u8> {
            Ok(l)
        }
        fn set_thermal_profile(&self, p: ThermalProfile) -> blueprint_domain::DomainResult<ThermalProfile> {
            *self.profile.lock().unwrap() = p;
            Ok(p)
        }
        fn load_idle_policy(&self) -> blueprint_domain::DomainResult<IdlePolicy> {
            Ok(IdlePolicy::default())
        }
        fn save_idle_policy(&self, _: IdlePolicy) -> blueprint_domain::DomainResult<()> {
            Ok(())
        }
        fn apply_display_idle(&self, _: u32) -> blueprint_domain::DomainResult<()> {
            Ok(())
        }
        fn run_idle_daemon(&self) -> blueprint_domain::DomainResult<()> {
            Ok(())
        }
        fn auto_bat_state(&self) -> blueprint_domain::DomainResult<AutoBatState> {
            Ok(*self.auto_state.lock().unwrap())
        }
        fn set_auto_bat(&self, enabled: bool) -> blueprint_domain::DomainResult<AutoBatState> {
            let st = if enabled {
                AutoBatState::On
            } else {
                AutoBatState::Off
            };
            *self.auto_state.lock().unwrap() = st;
            Ok(st)
        }
        fn pause_auto_bat_manual(&self) -> blueprint_domain::DomainResult<()> {
            let mut st = self.auto_state.lock().unwrap();
            if *st == AutoBatState::On {
                *st = AutoBatState::PausedManual;
            }
            Ok(())
        }
        fn epp_status(&self) -> blueprint_domain::DomainResult<EppSnapshot> {
            Ok(EppSnapshot {
                summary_value: "balance_performance".into(),
                policies: vec![],
            })
        }
        fn set_epp(&self, l: EppLevel) -> blueprint_domain::DomainResult<EppSnapshot> {
            Ok(EppSnapshot {
                summary_value: l.as_sysfs().into(),
                policies: vec![],
            })
        }
        fn vram_status(&self) -> blueprint_domain::DomainResult<VramSnapshot> {
            Ok(VramSnapshot {
                setting: VramPreset::Gb2,
                actual_mib: 2048,
                used_mib: None,
                gtt_total_mib: None,
                dpm_level: None,
                matches_effective: true,
            })
        }
        fn set_vram(&self, p: VramPreset) -> blueprint_domain::DomainResult<VramSnapshot> {
            Ok(VramSnapshot {
                setting: p,
                actual_mib: p.size_mib() as u64,
                used_mib: None,
                gtt_total_mib: None,
                dpm_level: None,
                matches_effective: true,
            })
        }
    }

    let fake = Arc::new(FakePower {
        capacity: Mutex::new(60),
        bat_state: Mutex::new("Discharging".into()),
        profile: Mutex::new(ThermalProfile::Balanced),
        auto_state: Mutex::new(AutoBatState::On),
    });
    let power = NativePowerAdapter::new(fake.clone());

    let st0 = power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec![],
        })
        .unwrap();
    assert!(st0.stdout.contains("AUTO_BAT=ON"));

    power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["1".into()],
        })
        .unwrap();
    let st1 = power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["status".into()],
        })
        .unwrap();
    assert!(st1.stdout.contains("PROFILE=quiet"));
    assert!(st1.stdout.contains("AUTO_BAT=PAUSED (manual override)"));

    let res_on = power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["auto".into(), "on".into()],
        })
        .unwrap();
    assert!(res_on.stdout.contains("AUTO_BAT=ON"));

    let res_off = power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["auto".into(), "off".into()],
        })
        .unwrap();
    assert!(res_off.stdout.contains("AUTO_BAT=OFF"));

    // Hard lock at <= 5% while Discharging: rejects bat 2/3, power2/3, epp 2/3; allows bat 1 / epp 1.
    *fake.capacity.lock().unwrap() = 5;
    *fake.bat_state.lock().unwrap() = "Discharging".into();
    let locked_status = power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["status".into()],
        })
        .unwrap();
    assert!(locked_status.stdout.contains("BATTERY_LOCK=ACTIVE"));
    assert!(power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["2".into()],
        })
        .is_err());
    assert!(power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["3".into()],
        })
        .is_err());
    assert!(power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["power2".into()],
        })
        .is_err());
    assert!(power
        .execute(&CommandInvocation {
            command: "epp".into(),
            args: vec!["3".into()],
        })
        .is_err());
    assert!(power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["1".into()],
        })
        .is_ok());
    assert!(power
        .execute(&CommandInvocation {
            command: "epp".into(),
            args: vec!["1".into()],
        })
        .is_ok());

    // Plugging charger at 5% immediately unlocks free control (bat 2/3 and epp 3 allowed).
    *fake.bat_state.lock().unwrap() = "Charging".into();
    assert!(power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["2".into()],
        })
        .is_ok());
    assert!(power
        .execute(&CommandInvocation {
            command: "bat".into(),
            args: vec!["3".into()],
        })
        .is_ok());
    assert!(power
        .execute(&CommandInvocation {
            command: "epp".into(),
            args: vec!["3".into()],
        })
        .is_ok());

    // 5. FullChargeGuard: plugged in at 100% with limit > 80% drops limit to 80% after 5 minutes (300s).
    let mut guard = FullChargeGuard::default();
    // Charging 99% -> never triggers.
    assert_eq!(guard.step(true, 99, 100, 300), None);
    // Already <= 80% (e.g. desk 60% or mobile 80%) -> never touches limit.
    assert_eq!(guard.step(true, 100, 80, 300), None);
    assert_eq!(guard.step(true, 100, 60, 300), None);
    // Plugged in at 100% with limit 100%: 295s does not trigger yet.
    assert_eq!(guard.step(true, 100, 100, 200), None);
    assert_eq!(guard.step(true, 100, 100, 95), None);
    // Unplugging resets timer cleanly.
    assert_eq!(guard.step(false, 100, 100, 5), None);
    assert_eq!(guard.full_plugged_secs, 0);
    // Full 5 minutes (300s) plugged in at 100% triggers target 80%.
    assert_eq!(guard.step(true, 100, 100, 295), None);
    assert_eq!(guard.step(true, 100, 100, 5), Some(80));
    assert_eq!(guard.full_plugged_secs, 0);
    assert!(BAT_HELP.contains("cas penuh 100% 5 mnt -> batas 80%"));
}

#[test]
fn wifi_qr_payload_roundtrip_halfblock_render_and_image_connect() {
    use blueprint_adapters::native::network::NativeNetworkManager;
    use blueprint_adapters::native::system::OsFileSystem;
    use blueprint_domain::network::{
        format_wifi_qr_payload, parse_wifi_args, parse_wifi_qr_payload, render_qr_halfblock,
        WifiAction, WifiQrSecurity,
    };
    use blueprint_ports::{NetworkPort, ProcessOutput};
    use std::sync::{Arc, Mutex};

    // 1. CLI argument parsing for `wifi qr` and `wifi qr <image>`.
    assert_eq!(parse_wifi_args(&["qr".into()]).unwrap(), WifiAction::Qr(None));
    assert_eq!(
        parse_wifi_args(&["qr".into(), "/tmp/wifi.png".into()]).unwrap(),
        WifiAction::Qr(Some("/tmp/wifi.png".into()))
    );
    assert!(parse_wifi_args(&["qr".into(), "  ".into()]).is_err());
    assert!(parse_wifi_args(&["qr".into(), "a".into(), "b".into()]).is_err());

    // 2. Wi-Fi QR escaping + roundtrip parsing with special chars (`;`, `:`, `\`, `,`, `"`).
    let payload = format_wifi_qr_payload(
        r#"Kopi;5G:A\B"#,
        Some(r#"p@ss;w:rd,1"2"#),
        "wpa-psk",
        true,
    );
    assert_eq!(
        payload,
        r#"WIFI:T:WPA;S:Kopi\;5G\:A\\B;P:p@ss\;w\:rd\,1\"2;H:true;;"#
    );
    let parsed = parse_wifi_qr_payload(&payload).unwrap();
    assert_eq!(parsed.ssid, r#"Kopi;5G:A\B"#);
    assert_eq!(parsed.password.as_deref(), Some(r#"p@ss;w:rd,1"2"#));
    assert_eq!(parsed.security, WifiQrSecurity::Wpa);
    assert!(parsed.hidden);

    // Open network QR.
    let open_payload = format_wifi_qr_payload("MasjidFree", None, "open", false);
    assert_eq!(open_payload, "WIFI:T:nopass;S:MasjidFree;;");
    let parsed_open = parse_wifi_qr_payload(&open_payload).unwrap();
    assert_eq!(parsed_open.ssid, "MasjidFree");
    assert_eq!(parsed_open.password, None);
    assert_eq!(parsed_open.security, WifiQrSecurity::NoPass);
    assert!(!parsed_open.hidden);

    // Reject non-Wi-Fi QR and missing SSID.
    assert!(parse_wifi_qr_payload("https://example.com").is_err());
    assert!(parse_wifi_qr_payload("WIFI:T:WPA;P:secret;;").is_err());

    // 3. Half-block QR renderer produces high-contrast ANSI quiet zone and square cells.
    let qr_txt = render_qr_halfblock(2, &[1, 0, 0, 1]).unwrap();
    assert!(qr_txt.contains("\x1b[30;47m"));
    assert!(qr_txt.contains("\x1b[0m\n"));
    assert!(qr_txt.contains('▀') && qr_txt.contains('▄'));
    assert!(render_qr_halfblock(0, &[]).is_err());

    // 4. `wifi qr <image>` decodes via zbarimg and connects via nmcli.
    let recorded: Arc<Mutex<Vec<(String, Vec<String>)>>> = Arc::new(Mutex::new(Vec::new()));
    let rec_clone = recorded.clone();
    let mgr = NativeNetworkManager::new(
        MockRunner {
            handler: Box::new(move |prog, args| {
                rec_clone
                    .lock()
                    .unwrap()
                    .push((prog.to_string(), args.iter().map(|s| s.to_string()).collect()));
                if prog == "zbarimg" {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "WIFI:T:WPA;S:RumahKita;P:sandi1234;H:true;;\n".into(),
                        stderr: String::new(),
                    })
                } else if prog == "id" {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "asyraf\n".into(),
                        stderr: String::new(),
                    })
                } else if prog == "nmcli" {
                    Ok(ProcessOutput {
                        status_code: Some(0),
                        stdout: "Device 'wlan0' successfully activated.\n".into(),
                        stderr: String::new(),
                    })
                } else {
                    panic!("unexpected program: {prog}");
                }
            }),
        },
        OsFileSystem,
    );
    let out = mgr.wifi_qr(Some("/tmp/test-wifi.png")).unwrap();
    assert!(out.contains("WIFI_QR_SSID=RumahKita"));
    assert!(out.contains("WIFI_QR_CONNECT=PASS"));
    let calls = recorded.lock().unwrap();
    assert!(calls.iter().any(|(p, a)| {
        p == "nmcli"
            && a == &[
                "device",
                "wifi",
                "connect",
                "RumahKita",
                "password",
                "sandi1234",
                "hidden",
                "yes",
            ]
    }));
}

#[test]
fn jadwal_sholat_kemenag_schedule_timers_and_helpme_contract() {
    use blueprint_domain::helpme::render_guides;
    use blueprint_domain::sholat::{
        find_due_prayer, find_next_prayer, normalize_hhmm, normalize_ip_city_candidates,
        parse_jadwal_args, render_today_schedule, select_best_kabkota,
        title_case_kemenag_location, CivilDate, PrayerDay, PrayerSlot, SholatAction, SholatStore,
        SHOLAT_WINDOW_DAYS,
    };
    use std::collections::BTreeMap;
    use std::fs;
    use std::path::Path;

    // 1. CLI parsing for `jadwal sholat` and subcommands.
    assert_eq!(
        parse_jadwal_args(&["sholat".into()]).unwrap(),
        SholatAction::Show
    );
    assert_eq!(
        parse_jadwal_args(&["sholat".into(), "sync".into()]).unwrap(),
        SholatAction::Sync
    );
    assert_eq!(
        parse_jadwal_args(&["sholat".into(), "kota".into(), "Kota".into(), "Bandung".into()])
            .unwrap(),
        SholatAction::SetCity("Kota Bandung".into())
    );
    assert_eq!(
        parse_jadwal_args(&["sholat".into(), "kota".into(), "auto".into()]).unwrap(),
        SholatAction::SetCityAuto
    );
    assert_eq!(
        parse_jadwal_args(&["sholat".into(), "notify".into()]).unwrap(),
        SholatAction::Notify
    );
    assert_eq!(
        parse_jadwal_args(&["sholat".into(), "on-wifi-up".into()]).unwrap(),
        SholatAction::OnWifiUp
    );
    assert!(parse_jadwal_args(&["lain".into()]).is_err());

    // 2. Calendar math (including leap year & year rollover) and 30-day window retention.
    let dec31 = CivilDate::new(2026, 12, 31).unwrap();
    assert_eq!(dec31.add_days(1), CivilDate::new(2027, 1, 1).unwrap());
    assert_eq!(dec31.next_month(), (2027, 1));
    let feb28_leap = CivilDate::new(2028, 2, 28).unwrap();
    assert_eq!(feb28_leap.add_days(1), CivilDate::new(2028, 2, 29).unwrap());
    assert_eq!(normalize_hhmm("04:14 WIB").as_deref(), Some("04.14"));
    assert_eq!(title_case_kemenag_location("KOTA BANDUNG"), "Kota Bandung");
    assert_eq!(title_case_kemenag_location("KAB. CILACAP"), "Kab. Cilacap");

    // 3. IP city normalization and Kemenag kab/kota disambiguation.
    let cands = normalize_ip_city_candidates("South Jakarta", "DKI Jakarta");
    assert_eq!(cands.first().map(String::as_str), Some("Jakarta"));
    let bandung_list = vec![
        ("1".into(), "KAB. BANDUNG".into()),
        ("2".into(), "KAB. BANDUNG BARAT".into()),
        ("3".into(), "KOTA BANDUNG".into()),
    ];
    assert_eq!(
        select_best_kabkota("Bandung", &bandung_list).unwrap().0,
        "3"
    );
    assert_eq!(
        select_best_kabkota("Kab Bandung", &bandung_list).unwrap().0,
        "1"
    );

    // 4. 30-day retention, plain rendering, chained next prayer, and suspend-safe due check.
    let day1 = PrayerDay {
        subuh: "04.14".into(),
        terbit: "05.30".into(),
        zuhur: "11.56".into(),
        ashar: "15.22".into(),
        maghrib: "18.16".into(),
        isya: "19.27".into(),
    };
    let day2 = PrayerDay {
        subuh: "04.15".into(),
        terbit: "05.30".into(),
        zuhur: "11.57".into(),
        ashar: "15.23".into(),
        maghrib: "18.16".into(),
        isya: "19.28".into(),
    };
    let today = CivilDate::new(2027, 1, 1).unwrap();
    let mut days = BTreeMap::new();
    days.insert("2026-12-31".into(), day1.clone());
    days.insert("2027-01-01".into(), day1.clone());
    days.insert("2027-01-02".into(), day2);
    days.insert("2027-02-15".into(), day1.clone());

    let mut store = SholatStore {
        source: "kemenag-myquran-v3".into(),
        city_mode: "auto".into(),
        city_query: "Bandung".into(),
        city_id: "fc221309746013ac554571fbd180e1c8".into(),
        city_name: "Kota Bandung".into(),
        province: "Jawa Barat".into(),
        wifi_ssid: "Rumah".into(),
        synced_date: "2027-01-01".into(),
        days,
    };
    store.retain_window(today, SHOLAT_WINDOW_DAYS);
    assert!(!store.days.contains_key("2026-12-31"));
    assert!(store.days.contains_key("2027-01-01"));
    assert!(store.days.contains_key("2027-01-02"));
    assert!(!store.days.contains_key("2027-02-15"));

    let rendered = render_today_schedule(&store.city_name, today, &day1);
    assert_eq!(
        rendered,
        "Kota Bandung • 01/01/2027\n\
         subuh   04.14\n\
         terbit  05.30\n\
         zuhur   11.56\n\
         ashar   15.22\n\
         maghrib 18.16\n\
         isya    19.27\n"
    );

    // Next prayer during the day and rolling over after Isya to tomorrow's Subuh.
    let next_noon = find_next_prayer(&store, today, 11, 56, true).unwrap();
    assert_eq!(next_noon.slot, PrayerSlot::Ashar);
    assert_eq!(next_noon.on_calendar(), "2027-01-01 15:22:00");

    let next_after_isya = find_next_prayer(&store, today, 19, 27, true).unwrap();
    assert_eq!(next_after_isya.slot, PrayerSlot::Subuh);
    assert_eq!(next_after_isya.on_calendar(), "2027-01-02 04:15:00");

    // Due check fires on time (0..5m) and suppresses stale alerts hours after suspend.
    let due_ok = find_due_prayer(&store, today, 11, 58, 5).unwrap();
    assert_eq!(due_ok.slot, PrayerSlot::Zuhur);
    assert!(find_due_prayer(&store, today, 14, 0, 5).is_none());

    // 5. `helpme` lists `jadwal sholat` plainly without extra description, and systemd/NM contracts exist.
    let guides = render_guides();
    assert!(guides.contains("jadwal sholat"));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let dispatcher = fs::read_to_string(
        root.join("desired/host/zenbook/etc/NetworkManager/dispatcher.d/80-blueprint-wifi-smart"),
    )
    .unwrap();
    assert!(dispatcher.contains("blueprint-sholat-wifi.service"));
    let sync_timer = fs::read_to_string(
        root.join("desired/host/zenbook/systemd/user/blueprint-sholat-sync.timer"),
    )
    .unwrap();
    assert!(sync_timer.contains("OnCalendar=daily"));
    assert!(sync_timer.contains("Persistent=true"));
}
