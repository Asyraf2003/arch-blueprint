use std::sync::Arc;

use blueprint_domain::audio::{
    parse_mic_args, parse_vol_args, AudioEndpoint, LevelAction, MicAction, MIC_HELP, VOL_HELP,
};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{AudioPort, CommandInvocation, CommandOutput, DomainAdapter};

pub struct NativeAudioAdapter {
    audio: Arc<dyn AudioPort>,
}

impl NativeAudioAdapter {
    pub fn new(audio: Arc<dyn AudioPort>) -> Self {
        Self { audio }
    }

    fn run_vol(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_vol_args(args)? {
            LevelAction::Help => Ok(CommandOutput::ok(VOL_HELP)),
            LevelAction::Status => Ok(CommandOutput::ok(
                self.audio.get_volume(AudioEndpoint::Sink)?,
            )),
            LevelAction::Mute => {
                self.audio.set_mute(AudioEndpoint::Sink, true)?;
                Ok(CommandOutput::ok(""))
            }
            LevelAction::Unmute => {
                self.audio.set_mute(AudioEndpoint::Sink, false)?;
                Ok(CommandOutput::ok(""))
            }
            LevelAction::SetPercent(pct) => {
                self.audio.set_volume_percent(AudioEndpoint::Sink, pct)?;
                Ok(CommandOutput::ok(""))
            }
        }
    }

    fn run_mic(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_mic_args(args)? {
            MicAction::Ai(mode) => Ok(CommandOutput::ok(self.audio.set_mic_ai(mode)?)),
            MicAction::Level(LevelAction::Help) => Ok(CommandOutput::ok(MIC_HELP)),
            MicAction::Level(LevelAction::Status) => Ok(CommandOutput::ok(
                self.audio.get_volume(AudioEndpoint::Source)?,
            )),
            MicAction::Level(LevelAction::Mute) => {
                self.audio.set_mute(AudioEndpoint::Source, true)?;
                self.audio.sync_ai_mic_mute(true)?;
                Ok(CommandOutput::ok(""))
            }
            MicAction::Level(LevelAction::Unmute) => {
                self.audio.sync_ai_mic_mute(false)?;
                self.audio.set_mute(AudioEndpoint::Source, false)?;
                Ok(CommandOutput::ok(""))
            }
            MicAction::Level(LevelAction::SetPercent(pct)) => {
                self.audio.set_volume_percent(AudioEndpoint::Source, pct)?;
                Ok(CommandOutput::ok(""))
            }
        }
    }
}

impl DomainAdapter for NativeAudioAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Audio
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        match self.audio.get_volume(AudioEndpoint::Sink) {
            Ok(vol) => Ok(DomainStatus {
                domain: DomainId::Audio,
                mode: AdapterMode::Native,
                healthy: true,
                summary: format!("native Rust (WirePlumber: {})", vol.trim()),
            }),
            Err(err) => Ok(DomainStatus {
                domain: DomainId::Audio,
                mode: AdapterMode::Native,
                healthy: false,
                summary: format!("native Rust (WirePlumber unavailable: {err})"),
            }),
        }
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        match invocation.command.as_str() {
            "vol" => self.run_vol(&invocation.args),
            "mic" => self.run_mic(&invocation.args),
            "audio" => Ok(CommandOutput::ok(
                self.audio.dsp_control(&invocation.args)?,
            )),
            "media" => Ok(CommandOutput::ok(
                self.audio.media_control(&invocation.args)?,
            )),
            "zenbook-f10" => {
                if matches!(
                    invocation.args.first().map(String::as_str),
                    Some("-h" | "--help" | "help")
                ) {
                    return Ok(CommandOutput::ok(
                        "zenbook-f10: F10 menyalakan/unmute mic yang dipilih, termasuk Mic AI.\n\
                         Idempotent: tidak men-toggle mute atau mengubah mode peredam.\n",
                    ));
                }
                Ok(CommandOutput::ok(self.audio.run_osd("mic", "unmute")?))
            }
            "zenbook-osd" => {
                if matches!(
                    invocation.args.first().map(String::as_str),
                    Some("-h" | "--help" | "help")
                ) {
                    return Ok(CommandOutput::ok(
                        "zenbook-osd {volume|mic|screen|keyboard} {up|down|toggle|mute|unmute|status}\n\
                         Handler tombol media. Mic: mute/unmute deterministik (F9/F10); status membaca nilai OSD.\n",
                    ));
                }
                if invocation.args.len() != 2 {
                    return Err(DomainError::InvalidArgument(
                        "Usage: zenbook-osd {volume|mic|screen|keyboard} {up|down|toggle|mute|unmute|status}".into(),
                    ));
                }
                Ok(CommandOutput::ok(
                    self.audio
                        .run_osd(&invocation.args[0], &invocation.args[1])?,
                ))
            }
            other => Err(DomainError::NotFound(format!(
                "audio: unknown command `{other}`"
            ))),
        }
    }
}
