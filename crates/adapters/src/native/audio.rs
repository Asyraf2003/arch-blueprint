use blueprint_domain::audio::{AudioEndpoint, MicAiMode};
use blueprint_domain::media::MIC_AI_SOURCE;
use blueprint_domain::{DomainError, DomainResult};
use blueprint_ports::{AudioPort, CommandRunner};

use super::media;

pub struct NativeWirePlumberAudio<R: CommandRunner> {
    runner: R,
}

impl<R: CommandRunner> NativeWirePlumberAudio<R> {
    pub fn new(runner: R) -> Self {
        Self { runner }
    }

    fn wpctl(&self, args: &[&str]) -> DomainResult<String> {
        let out = self.runner.run("wpctl", args)?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "wpctl".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(out.stdout)
    }

    fn mic_ai_node_present(&self) -> bool {
        self.runner
            .run("pactl", &["list", "short", "sources"])
            .ok()
            .filter(|o| o.success())
            .map(|o| o.stdout.contains(MIC_AI_SOURCE))
            .unwrap_or(false)
    }
}

impl<R: CommandRunner> AudioPort for NativeWirePlumberAudio<R> {
    fn get_volume(&self, endpoint: AudioEndpoint) -> DomainResult<String> {
        self.wpctl(&["get-volume", endpoint.wpctl_node()])
    }

    fn set_mute(&self, endpoint: AudioEndpoint, muted: bool) -> DomainResult<()> {
        let flag = if muted { "1" } else { "0" };
        self.wpctl(&["set-mute", endpoint.wpctl_node(), flag])?;
        Ok(())
    }

    fn set_volume_percent(&self, endpoint: AudioEndpoint, percent: u8) -> DomainResult<()> {
        let pct = format!("{percent}%");
        self.wpctl(&["set-volume", "-l", "1.0", endpoint.wpctl_node(), &pct])?;
        Ok(())
    }

    fn sync_ai_mic_mute(&self, muted: bool) -> DomainResult<()> {
        if !self.mic_ai_node_present() {
            return Ok(());
        }
        let flag = if muted { "1" } else { "0" };
        let out = self
            .runner
            .run("pactl", &["set-source-mute", MIC_AI_SOURCE, flag])?;
        if !out.success() {
            return Err(DomainError::CommandFailed {
                program: "pactl set-source-mute".into(),
                code: out.status_code,
                stderr: out.stderr,
            });
        }
        Ok(())
    }

    fn set_mic_ai(&self, mode: MicAiMode) -> DomainResult<String> {
        match mode {
            MicAiMode::Status => media::control_mic_ai("status", None),
            MicAiMode::On => {
                let out = self
                    .runner
                    .run("systemctl", &["--user", "start", "blueprint-media.service"])?;
                if !out.success() {
                    return Err(DomainError::CommandFailed {
                        program: "systemctl --user start blueprint-media.service".into(),
                        code: out.status_code,
                        stderr: if out.stderr.trim().is_empty() {
                            out.stdout
                        } else {
                            out.stderr
                        },
                    });
                }
                let active = self.runner.run(
                    "systemctl",
                    &["--user", "is-active", "blueprint-media.service"],
                )?;
                if !active.success() {
                    return Err(DomainError::CommandFailed {
                        program: "systemctl --user is-active blueprint-media.service".into(),
                        code: active.status_code,
                        stderr: format!(
                            "service failed to become active ({})",
                            active.stdout.trim()
                        ),
                    });
                }
                media::control_mic_ai("on", None)
            }
            MicAiMode::Off => media::control_mic_ai("off", None),
            MicAiMode::Auto => media::control_mic_ai("auto", None),
            MicAiMode::Preset(preset) => media::control_mic_ai("preset", Some(preset.as_str())),
        }
    }

    fn toggle_mic_ai(&self) -> DomainResult<String> {
        media::toggle_mic_ai_shortcut()
    }

    fn dsp_control(&self, args: &[String]) -> DomainResult<String> {
        media::run_audio_command(args)
    }

    fn media_control(&self, args: &[String]) -> DomainResult<String> {
        media::run_media_command(args)
    }

    fn run_osd(&self, kind: &str, op: &str) -> DomainResult<String> {
        let notify = |val: &str| {
            if super::posix::active_graphical_session().is_some() {
                let _ = self.runner.run(
                    "notify-send",
                    &[
                        "-a",
                        "zenbook-osd",
                        "-t",
                        "800",
                        "-h",
                        "string:x-dunst-stack-tag:zenbook-hardware",
                        val,
                    ],
                );
            }
            format!("{val}\n")
        };

        let parse_wpctl_pct = |resp: &str| -> DomainResult<u32> {
            let token = resp
                .split_whitespace()
                .nth(1)
                .ok_or_else(|| DomainError::Unsupported("unrecognized wpctl response".into()))?;
            let v = token
                .parse::<f64>()
                .map_err(|_| DomainError::Unsupported("invalid wpctl float".into()))?;
            let pct = (v * 100.0 + 0.5).floor().clamp(0.0, 100.0) as u32;
            Ok(pct)
        };

        match kind {
            "volume" | "mic" => {
                let endpoint = if kind == "volume" {
                    AudioEndpoint::Sink
                } else {
                    AudioEndpoint::Source
                };
                let node = endpoint.wpctl_node();
                match op {
                    "up" => {
                        self.wpctl(&["set-volume", "-l", "1.0", node, "5%+"])?;
                    }
                    "down" => {
                        self.wpctl(&["set-volume", "-l", "1.0", node, "5%-"])?;
                    }
                    "toggle" => {
                        self.wpctl(&["set-mute", node, "toggle"])?;
                    }
                    "mute" => {
                        self.set_mute(endpoint, true)?;
                        if endpoint == AudioEndpoint::Source {
                            self.sync_ai_mic_mute(true)?;
                        }
                    }
                    "unmute" => {
                        if endpoint == AudioEndpoint::Source {
                            self.sync_ai_mic_mute(false)?;
                        }
                        self.set_mute(endpoint, false)?;
                    }
                    "status" => {}
                    _ => {
                        return Err(DomainError::InvalidArgument(
                            "Usage: zenbook-osd {volume|mic|screen|keyboard} {up|down|toggle|mute|unmute|status}".into(),
                        ));
                    }
                }
                let resp = self.get_volume(endpoint)?;
                let muted = resp.contains("[MUTED]");
                if op == "toggle" && endpoint == AudioEndpoint::Source {
                    self.sync_ai_mic_mute(muted)?;
                }
                let symbol = if matches!(op, "toggle" | "mute" | "unmute") {
                    if muted { "×".to_string() } else { "○".to_string() }
                } else if muted {
                    "×".to_string()
                } else {
                    parse_wpctl_pct(&resp)?.to_string()
                };
                Ok(notify(&symbol))
            }
            "screen" => {
                match op {
                    "up" => {
                        let out = self.runner.run(
                            "brightnessctl",
                            &["-d", "amdgpu_bl1", "--min-value=0", "set", "+5%"],
                        )?;
                        if !out.success() {
                            return Err(DomainError::CommandFailed {
                                program: "brightnessctl".into(),
                                code: out.status_code,
                                stderr: out.stderr,
                            });
                        }
                    }
                    "down" => {
                        let out = self.runner.run(
                            "brightnessctl",
                            &["-d", "amdgpu_bl1", "--min-value=0", "set", "5%-"],
                        )?;
                        if !out.success() {
                            return Err(DomainError::CommandFailed {
                                program: "brightnessctl".into(),
                                code: out.status_code,
                                stderr: out.stderr,
                            });
                        }
                    }
                    "status" => {}
                    _ => {
                        return Err(DomainError::InvalidArgument(
                            "Usage: zenbook-osd screen {up|down|status}".into(),
                        ));
                    }
                }
                if op != "status" && super::wayland::is_wayland_active() {
                    let _ = super::wayland::labwc_hdr("sync-backlight");
                }
                let cur: u64 = self
                    .runner
                    .run("brightnessctl", &["-d", "amdgpu_bl1", "get"])?
                    .stdout
                    .trim()
                    .parse()
                    .map_err(|_| DomainError::Unsupported("invalid backlight get".into()))?;
                let max: u64 = self
                    .runner
                    .run("brightnessctl", &["-d", "amdgpu_bl1", "max"])?
                    .stdout
                    .trim()
                    .parse()
                    .map_err(|_| DomainError::Unsupported("invalid backlight max".into()))?;
                if max == 0 {
                    return Err(DomainError::Unsupported("invalid backlight max=0".into()));
                }
                let pct = ((cur * 100 + max / 2) / max).min(100);
                Ok(notify(&pct.to_string()))
            }
            "keyboard" => {
                if op == "auto" {
                    return Ok(notify("auto"));
                }
                let cur: u32 = self
                    .runner
                    .run("brightnessctl", &["-c", "leds", "-d", "asus::kbd_backlight", "get"])?
                    .stdout
                    .trim()
                    .parse()
                    .map_err(|_| DomainError::Unsupported("invalid kbd get".into()))?;
                let max: u32 = self
                    .runner
                    .run("brightnessctl", &["-c", "leds", "-d", "asus::kbd_backlight", "max"])?
                    .stdout
                    .trim()
                    .parse::<u32>()
                    .map_err(|_| DomainError::Unsupported("invalid kbd max".into()))?
                    .min(3);
                let cur = cur.min(max);
                let next = match op {
                    "up" => (cur + 1).min(max),
                    "down" => cur.saturating_sub(1),
                    "off" => 0,
                    "status" => cur,
                    _ => {
                        return Err(DomainError::InvalidArgument(
                            "Usage: zenbook-osd keyboard {up|down|off|auto|status}".into(),
                        ));
                    }
                };
                if op != "status" && (op != "off" || cur != 0) {
                    let s = next.to_string();
                    let out = self.runner.run(
                        "brightnessctl",
                        &["-c", "leds", "-d", "asus::kbd_backlight", "set", &s],
                    )?;
                    if !out.success() {
                        let mut fallback_ok = false;
                        if let Ok(mut child) = std::process::Command::new("sudo")
                            .args([
                                "-n",
                                "tee",
                                "--",
                                "/sys/class/leds/asus::kbd_backlight/brightness",
                            ])
                            .stdin(std::process::Stdio::piped())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .spawn()
                        {
                            if let Some(mut stdin) = child.stdin.take() {
                                use std::io::Write;
                                let _ = stdin.write_all(format!("{s}\n").as_bytes());
                            }
                            if child.wait().map(|st| st.success()).unwrap_or(false) {
                                fallback_ok = true;
                            }
                        }
                        if !fallback_ok {
                            return Err(DomainError::CommandFailed {
                                program: "brightnessctl kbd".into(),
                                code: out.status_code,
                                stderr: out.stderr,
                            });
                        }
                    }
                }
                let sym = if next == 0 {
                    "×".to_string()
                } else {
                    next.to_string()
                };
                Ok(notify(&sym))
            }
            _ => Err(DomainError::InvalidArgument(
                "Usage: zenbook-osd {volume|mic|screen|keyboard} {up|down|toggle|mute|unmute|status}".into(),
            )),
        }
    }
}
