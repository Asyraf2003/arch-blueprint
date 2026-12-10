use blueprint_domain::security::ProtectedApp;
use blueprint_domain::DomainResult;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecuritySnapshot {
    pub lock_service_active: bool,
    pub face_auth_ready: bool,
}

pub trait SecurityPort: Send + Sync {
    fn is_guest_user(&self) -> bool;
    fn security_status(&self) -> DomainResult<SecuritySnapshot>;
    fn face_authenticate(&self) -> DomainResult<bool>;
    fn password_prompt_fullscreen(&self) -> DomainResult<bool>;
    fn run_inline_password_prompt(&self) -> DomainResult<i32>;
    fn launch_protected_app(&self, app: ProtectedApp) -> DomainResult<i32>;
    fn lock_available(&self) -> DomainResult<()>;
    fn lock_now(&self) -> DomainResult<String>;
    fn lock_daemon(&self) -> DomainResult<()>;
    fn lock_internal(&self, _args: &[String]) -> DomainResult<i32> {
        Ok(0)
    }
    fn howdy_status(&self) -> DomainResult<bool> {
        Ok(self.security_status()?.face_auth_ready)
    }
    fn howdy_set_enabled(&self, _enabled: bool) -> DomainResult<String> {
        Err(blueprint_domain::DomainError::Unsupported(
            "howdy toggle unsupported".into(),
        ))
    }
    fn howdy_set_disabled_internal(&self, _disabled: bool) -> DomainResult<String> {
        Err(blueprint_domain::DomainError::Unsupported(
            "howdy internal setter unsupported".into(),
        ))
    }
    fn howdy_passthrough(&self, _args: &[String]) -> DomainResult<i32> {
        Err(blueprint_domain::DomainError::Unsupported(
            "howdy passthrough unsupported".into(),
        ))
    }
}
