pub mod ai;
pub mod audio;
pub mod display;
pub mod domain_adapter;
pub mod logging;
pub mod network;
pub mod openbox;
pub mod ops;
pub mod power;
pub mod security;
pub mod switch;
pub mod system;

pub use ai::AiPort;
pub use audio::AudioPort;
pub use display::DisplayPort;
pub use domain_adapter::{CommandInvocation, CommandOutput, DomainAdapter};
pub use logging::LogPort;
pub use network::{NetworkPort, WifiStatusSnapshot};
pub use openbox::{OpenboxConfigPort, OpenboxSnapshot};
pub use ops::{
    DevPort, DriveSyncSnapshot, GuestPort, GuestSnapshot, MaintenancePort, MaintenanceSnapshot,
    PhonePort, PhoneSnapshot, SyncPort,
};
pub use power::{BatterySnapshot, EppSnapshot, PowerPort, VramSnapshot};
pub use security::{SecurityPort, SecuritySnapshot};
pub use switch::{SwitchConfigPort, SwitchMap};
pub use system::{CommandRunner, FileSystem, ProcessOutput, SystemdPort, UnitScope};
