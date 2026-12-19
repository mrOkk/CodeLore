use thiserror::Error;

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum GitError {
    #[error("Git executable not found. Choose git.exe in Settings.")]
    MissingGit,
    #[error("Git {0} is unsupported. Version 2.43 or newer is required.")]
    UnsupportedGitVersion(String),
    #[error("Invalid or inaccessible repository: {0}")]
    InvalidRepo(String),
    #[error("Invalid operation target: {0}")]
    InvalidTarget(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("Repository changed. Refresh and try again.")]
    StaleSelection,
    #[error("Repository already has an operation in progress")]
    OperationInProgress,
    #[error("Git index is locked by another process")]
    IndexLocked,
    #[error("Authentication required: {0}")]
    AuthRequired(String),
    #[error("Authentication cancelled")]
    AuthCancelled,
    #[error("Network failure: {0}")]
    NetworkFailure(String),
    #[error("Remote rejected the command: {0}")]
    RemoteRejected(String),
    #[error("Git operation failed ({code}): {message}")]
    Failed { code: i32, message: String },
    #[error("Cannot parse Git output: {0}")]
    Parse(String),
    #[error("Unsupported diff: {0}")]
    UnsupportedDiff(String),
    #[error("Git reported conflicts")]
    ConflictDetected,
    #[error("Operation cancelled")]
    Cancelled,
    #[error("I/O error: {0}")]
    Io(String),
}

impl From<std::io::Error> for GitError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value.to_string())
    }
}
