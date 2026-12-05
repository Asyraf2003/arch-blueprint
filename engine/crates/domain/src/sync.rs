use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DsAction {
    Help,
    Status,
    On,
    Off,
    Now,
}

pub fn parse_ds_args(args: &[String]) -> DomainResult<DsAction> {
    match args.first().map(String::as_str) {
        None | Some("status") => Ok(DsAction::Status),
        Some("-h" | "--help" | "help") => Ok(DsAction::Help),
        Some("on") => Ok(DsAction::On),
        Some("off") => Ok(DsAction::Off),
        Some("now") => Ok(DsAction::Now),
        Some(other) => Err(DomainError::InvalidArgument(format!(
            "Usage: ds {{on|off|now|status}} (got `{other}`)"
        ))),
    }
}

pub const DS_HELP: &str = "\
ds [on|off|now|status]
on/off mengendalikan timer Drive Sync; now menjalankan sync saat ini; status hanya membaca.
Tanpa argumen: status. Data tetap memakai engine MYPC dan recovery yang sudah terinisialisasi.\n";
