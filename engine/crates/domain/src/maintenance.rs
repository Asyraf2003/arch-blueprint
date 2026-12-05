use crate::{DomainError, DomainResult};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MaintenanceRoute {
    Help(&'static str),
    UpdatePc(Vec<String>),
    InfoPc(Vec<String>),
    CleanPc(Vec<String>),
    RamAudit(Vec<String>),
    HardwareSnapshot(Vec<String>),
}

pub fn parse_maintenance_args(command: &str, args: &[String]) -> DomainResult<MaintenanceRoute> {
    match command {
        "update" => match args.first().map(String::as_str) {
            Some("pc") => Ok(MaintenanceRoute::UpdatePc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: update pc [options]\nDetails: update-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: update pc [options]".into())),
        },
        "update-pc" => Ok(MaintenanceRoute::UpdatePc(args.to_vec())),
        "info" => match args.first().map(String::as_str) {
            Some("pc") => Ok(MaintenanceRoute::InfoPc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: info pc [options]\nDetails: info-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: info pc [options]".into())),
        },
        "info-pc" => Ok(MaintenanceRoute::InfoPc(args.to_vec())),
        "clean" => match args.first().map(String::as_str) {
            None => Ok(MaintenanceRoute::CleanPc(vec!["--preview".to_string()])),
            Some("pc" | "system") => Ok(MaintenanceRoute::CleanPc(args[1..].to_vec())),
            Some("-h" | "--help" | "help") => {
                Ok(MaintenanceRoute::Help("Usage: clean pc [options]\nDetails: clean-pc --help\n"))
            }
            _ => Err(DomainError::InvalidArgument("Usage: clean pc [options]".into())),
        },
        "clean-pc" => Ok(MaintenanceRoute::CleanPc(args.to_vec())),
        "ram-audit" => Ok(MaintenanceRoute::RamAudit(args.to_vec())),
        "laptop-hardware-snapshot" => Ok(MaintenanceRoute::HardwareSnapshot(args.to_vec())),
        other => Err(DomainError::NotFound(format!(
            "maintenance: unknown command `{other}`"
        ))),
    }
}
