use blueprint_domain::ai::{AiApp, PcMode};
use blueprint_domain::DomainResult;

pub trait AiPort: Send + Sync {
    fn read_pc_mode(&self) -> DomainResult<PcMode>;
    fn set_pc_mode(&self, mode: PcMode) -> DomainResult<String>;
    fn resolve_ai_app(&self, app: AiApp) -> Option<Vec<String>>;
    fn launch_ai_menu(&self) -> DomainResult<i32>;
    fn run_app_lifecycle(&self, args: &[String]) -> DomainResult<i32>;
    fn run_pc_subcommand(&self, args: &[String]) -> DomainResult<String>;
    fn run_pc_health(&self) -> DomainResult<String>;
    fn run_shortcut(&self, args: &[String]) -> DomainResult<String>;
    fn run_ai_feature(&self, args: &[String]) -> DomainResult<String>;
    fn run_ocr(&self, args: &[String]) -> DomainResult<String>;
    fn run_copilot_watch(&self, args: &[String]) -> DomainResult<String>;
    fn run_emoji(&self, args: &[String]) -> DomainResult<i32>;
    fn run_captions(&self, args: &[String]) -> DomainResult<String>;
    fn run_camera(&self, args: &[String]) -> DomainResult<String>;
    fn run_ai_tool(&self, command: &str, args: &[String]) -> DomainResult<i32>;
    fn run_ai_profile(&self, args: &[String]) -> DomainResult<String>;
}
