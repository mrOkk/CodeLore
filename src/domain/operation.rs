use super::ids::{OperationId, RepositoryId};
use crate::domain::errors::GitError;
use std::{path::PathBuf, time::SystemTime};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationStatus {
    Queued,
    Running,
    Cancelling,
    Succeeded,
    Failed,
    Conflicted,
    Cancelled,
}

#[derive(Clone, Debug)]
pub struct GitOperation {
    pub operation_id: OperationId,
    pub repo_id: Option<RepositoryId>,
    pub cwd: PathBuf,
    pub command: String,
    pub kind: String,
    pub arguments: Vec<String>,
    pub scope: Option<PathBuf>,
    pub requested_at: SystemTime,
    pub status: OperationStatus,
    pub started: SystemTime,
    pub finished: Option<SystemTime>,
    pub exit_code: Option<i32>,
    pub stage_results: Vec<StageResult>,
    pub error: Option<GitError>,
    pub safe_output: String,
}

#[derive(Clone, Debug)]
pub struct StageResult {
    pub kind: String,
    pub status: OperationStatus,
    pub exit_code: Option<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputStream {
    Status,
    Stdout,
    Stderr,
}

#[derive(Clone, Debug)]
pub struct OutputEntry {
    pub operation_id: OperationId,
    pub repo_id: Option<RepositoryId>,
    pub timestamp: SystemTime,
    pub command: String,
    pub detail: String,
    pub status: OperationStatus,
    pub stream: OutputStream,
    pub completion: bool,
}
