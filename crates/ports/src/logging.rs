use blueprint_domain::{DomainResult, LogEvent};

pub trait LogPort: Send + Sync {
    fn record(&self, event: &LogEvent);
    fn tail(&self, max_lines: usize) -> DomainResult<Vec<String>>;
    fn location(&self) -> String;
}
