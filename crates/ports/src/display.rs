use blueprint_domain::display::{
    KbdAction, LayarMode, MalamAction, OledAction, RandrOutput, ToggleAction, WpAction,
};
use blueprint_domain::DomainResult;

pub trait DisplayPort: Send + Sync {
    fn backlight_status(&self) -> DomainResult<String>;
    fn set_backlight_percent(&self, percent: u8) -> DomainResult<String>;
    fn query_randr(&self) -> DomainResult<Vec<RandrOutput>>;
    fn apply_layar_mode(
        &self,
        mode: LayarMode,
        panel: &RandrOutput,
        external: Option<&RandrOutput>,
    ) -> DomainResult<()>;
    fn run_wp(&self, action: WpAction) -> DomainResult<String>;
    fn run_oled(&self, action: OledAction) -> DomainResult<String>;
    fn run_malam(&self, action: MalamAction) -> DomainResult<String>;
    fn run_baca(&self, action: ToggleAction) -> DomainResult<String>;
    fn run_fokus(&self, action: ToggleAction) -> DomainResult<String>;
    fn run_kbd(&self, action: KbdAction) -> DomainResult<String>;
    fn run_kbd_osd_watch(&self, args: &[String]) -> DomainResult<String>;
    fn run_openbox_session(&self) -> DomainResult<i32>;
    fn run_wayland_session(&self) -> DomainResult<i32> {
        Err(blueprint_domain::DomainError::Unsupported(
            "wayland-session-start belum diimplementasikan di adapter ini".into(),
        ))
    }
    fn run_hdr(&self, _action: ToggleAction) -> DomainResult<String> {
        Err(blueprint_domain::DomainError::Unsupported(
            "HDR hanya didukung pada sesi Wayland (Labwc Vulkan).".into(),
        ))
    }
    fn rotate_layar(&self) -> DomainResult<String> {
        Err(blueprint_domain::DomainError::Unsupported(
            "Rotasi layar hanya didukung pada sesi Wayland (wlr-randr).".into(),
        ))
    }
    fn run_oled_shift(&self, args: &[String]) -> DomainResult<String>;
}
