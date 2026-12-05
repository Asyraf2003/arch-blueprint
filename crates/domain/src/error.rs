use std::fmt;

pub type DomainResult<T> = Result<T, DomainError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DomainError {
    InvalidArgument(String),
    NotFound(String),
    Io(String),
    CommandFailed {
        program: String,
        code: Option<i32>,
        stderr: String,
    },
    Unsupported(String),
}

impl fmt::Display for DomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(msg) => write!(f, "invalid argument: {msg}"),
            Self::NotFound(msg) => write!(f, "not found: {msg}"),
            Self::Io(msg) => write!(f, "i/o error: {msg}"),
            Self::CommandFailed {
                program,
                code,
                stderr,
            } => write!(
                f,
                "command `{program}` failed (exit {:?}): {}",
                code,
                stderr.trim()
            ),
            Self::Unsupported(msg) => write!(f, "unsupported: {msg}"),
        }
    }
}

impl std::error::Error for DomainError {}
