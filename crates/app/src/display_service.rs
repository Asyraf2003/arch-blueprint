use std::sync::Arc;

use blueprint_domain::display::{
    detect_layout, parse_kbd_args, parse_layar_args, parse_light_args, parse_malam_args,
    parse_oled_args, parse_toggle_args, parse_wp_args, KbdAction, LayarAction, LayarMode,
    LightAction, MalamAction, OledAction, RandrOutput, ToggleAction, WpAction, BACA_HELP,
    FOKUS_HELP, KBD_HELP, LAYAR_HELP, LIGHT_HELP, MALAM_HELP, OLED_HELP, WP_HELP,
};
use blueprint_domain::{AdapterMode, DomainError, DomainId, DomainResult, DomainStatus};
use blueprint_ports::{CommandInvocation, CommandOutput, DisplayPort, DomainAdapter};

pub struct NativeDisplayAdapter {
    display: Arc<dyn DisplayPort>,
}

impl NativeDisplayAdapter {
    pub fn new(display: Arc<dyn DisplayPort>) -> Self {
        Self { display }
    }

    fn run_light(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_light_args(args)? {
            LightAction::Help => Ok(CommandOutput::ok(LIGHT_HELP)),
            LightAction::Status => Ok(CommandOutput::ok(self.display.backlight_status()?)),
            LightAction::SetPercent(pct) => {
                Ok(CommandOutput::ok(self.display.set_backlight_percent(pct)?))
            }
        }
    }

    fn pick_pair(
        outputs: &[RandrOutput],
    ) -> DomainResult<(&RandrOutput, Option<&RandrOutput>)> {
        let panels: Vec<&RandrOutput> = outputs
            .iter()
            .filter(|o| o.connected && o.name.starts_with("eDP"))
            .collect();
        if panels.len() != 1 {
            return Err(DomainError::Unsupported(
                "perlu satu panel eDP laptop yang jelas.".into(),
            ));
        }
        let panel = panels[0];
        let externals: Vec<&RandrOutput> = outputs
            .iter()
            .filter(|o| o.connected && o.name != panel.name)
            .collect();
        if externals.len() > 1 {
            return Err(DomainError::Unsupported(
                "lebih dari satu layar eksternal; atur layout secara manual dahulu.".into(),
            ));
        }
        Ok((panel, externals.first().copied()))
    }

    fn run_layar(&self, args: &[String]) -> DomainResult<CommandOutput> {
        match parse_layar_args(args)? {
            LayarAction::Help => Ok(CommandOutput::ok(LAYAR_HELP)),
            LayarAction::Status => {
                let outputs = self.display.query_randr()?;
                let (panel, ext) = Self::pick_pair(&outputs)?;
                let mode = detect_layout(panel, ext);
                let ext_name = ext.map(|e| e.name.as_str()).unwrap_or("none");
                Ok(CommandOutput::ok(format!(
                    "LAYAR={mode}\nPANEL={}\nEXTERNAL={ext_name}\n",
                    panel.name
                )))
            }
            LayarAction::Next => {
                let outputs = self.display.query_randr()?;
                let (panel, ext) = Self::pick_pair(&outputs)?;
                let current = detect_layout(panel, ext);
                let target = LayarMode::parse(current)
                    .map(LayarMode::next)
                    .unwrap_or(LayarMode::Laptop);
                let final_target = if ext.is_none() {
                    LayarMode::Laptop
                } else {
                    target
                };
                self.display.apply_layar_mode(final_target, panel, ext)?;
                Ok(CommandOutput::ok(format!(
                    "LAYAR={} ({})\n",
                    final_target.as_str(),
                    final_target.label()
                )))
            }
            LayarAction::Set(mode) => {
                let outputs = self.display.query_randr()?;
                let (panel, ext) = Self::pick_pair(&outputs)?;
                self.display.apply_layar_mode(mode, panel, ext)?;
                Ok(CommandOutput::ok(format!(
                    "LAYAR={} ({})\n",
                    mode.as_str(),
                    mode.label()
                )))
            }
            LayarAction::Hdr(act) => match act {
                ToggleAction::Help => Ok(CommandOutput::ok(LAYAR_HELP)),
                other => Ok(CommandOutput::ok(self.display.run_hdr(other)?)),
            },
            LayarAction::Rotate => Ok(CommandOutput::ok(self.display.rotate_layar()?)),
        }
    }
}

impl DomainAdapter for NativeDisplayAdapter {
    fn domain(&self) -> DomainId {
        DomainId::Display
    }

    fn mode(&self) -> AdapterMode {
        AdapterMode::Native
    }

    fn status(&self) -> DomainResult<DomainStatus> {
        match self.display.backlight_status() {
            Ok(info) => {
                let summary_line = info
                    .lines()
                    .find(|l| l.contains("Current brightness"))
                    .unwrap_or("backlight ready")
                    .trim();
                Ok(DomainStatus {
                    domain: DomainId::Display,
                    mode: AdapterMode::Native,
                    healthy: true,
                    summary: format!("native Rust ({summary_line})"),
                })
            }
            Err(err) => Ok(DomainStatus {
                domain: DomainId::Display,
                mode: AdapterMode::Native,
                healthy: false,
                summary: format!("native Rust (backlight unavailable: {err})"),
            }),
        }
    }

    fn execute(&self, invocation: &CommandInvocation) -> DomainResult<CommandOutput> {
        match invocation.command.as_str() {
            "light" => self.run_light(&invocation.args),
            "layar" => self.run_layar(&invocation.args),
            "wp" => match parse_wp_args(&invocation.args)? {
                WpAction::Help => Ok(CommandOutput::ok(WP_HELP)),
                act => Ok(CommandOutput::ok(self.display.run_wp(act)?)),
            },
            "oled" => match parse_oled_args(&invocation.args)? {
                OledAction::Help => Ok(CommandOutput::ok(OLED_HELP)),
                act => Ok(CommandOutput::ok(self.display.run_oled(act)?)),
            },
            "malam" => match parse_malam_args(&invocation.args)? {
                MalamAction::Help => Ok(CommandOutput::ok(MALAM_HELP)),
                act => Ok(CommandOutput::ok(self.display.run_malam(act)?)),
            },
            "baca" => match parse_toggle_args("baca", &invocation.args)? {
                ToggleAction::Help => Ok(CommandOutput::ok(BACA_HELP)),
                act => Ok(CommandOutput::ok(self.display.run_baca(act)?)),
            },
            "fokus" => match parse_toggle_args("fokus", &invocation.args)? {
                ToggleAction::Help => Ok(CommandOutput::ok(FOKUS_HELP)),
                act => Ok(CommandOutput::ok(self.display.run_fokus(act)?)),
            },
            "kbd" => match parse_kbd_args(&invocation.args)? {
                KbdAction::Help => Ok(CommandOutput::ok(KBD_HELP)),
                act => Ok(CommandOutput::ok(self.display.run_kbd(act)?)),
            },
            "zenbook-kbd-osd-watch" => Ok(CommandOutput::ok(
                self.display.run_kbd_osd_watch(&invocation.args)?,
            )),
            "openbox-session-start" => Ok(CommandOutput::from_code(
                self.display.run_openbox_session()?,
            )),
            "wayland-session-start" => Ok(CommandOutput::from_code(
                self.display.run_wayland_session()?,
            )),
            "oled-shift" => Ok(CommandOutput::ok(
                self.display.run_oled_shift(&invocation.args)?,
            )),
            other => Err(DomainError::NotFound(format!(
                "display: unknown command `{other}`"
            ))),
        }
    }
}
