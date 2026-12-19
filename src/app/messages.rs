use crate::domain::{
    errors::GitError,
    ids::{RequestId, SnapshotVersion},
    repository::{RepositoryRecord, RepositorySnapshot},
};
use crate::git::runner::CancellationToken;
use crate::{
    domain::{
        diff::{Comparison, DiffDocument, PatchIntent},
        files::FileEntry,
        ids::RepoPath,
    },
    git::file_operations::FileAction,
};
use std::path::PathBuf;

pub enum Query {
    Open(PathBuf),
    Refresh(RepositoryRecord),
    Init {
        path: PathBuf,
        branch: String,
    },
    Clone {
        source: String,
        destination: PathBuf,
    },
    Diff {
        repo: RepositoryRecord,
        path: RepoPath,
        comparison: Comparison,
        version: SnapshotVersion,
    },
    FileAction {
        repo: RepositoryRecord,
        entries: Vec<FileEntry>,
        action: FileAction,
    },
    Patch {
        repo: RepositoryRecord,
        intent: PatchIntent,
    },
    Commit {
        repo: RepositoryRecord,
        message: String,
        push: Option<crate::git::remote::RemoteAction>,
    },
    Remote {
        repo: RepositoryRecord,
        action: crate::git::remote::RemoteAction,
    },
    Ref {
        repo: RepositoryRecord,
        action: crate::git::ref_operations::RefAction,
    },
    Stash {
        repo: RepositoryRecord,
        action: crate::git::stash::StashAction,
    },
    Advanced {
        repo: RepositoryRecord,
        action: crate::git::advanced::AdvancedAction,
    },
}

pub struct Request {
    pub id: RequestId,
    pub version: SnapshotVersion,
    pub query: Query,
    pub cancellation: CancellationToken,
}
pub struct QueryResult {
    pub id: RequestId,
    pub result: Result<QueryPayload, GitError>,
    pub add_to_list: bool,
    pub is_diff: bool,
    pub committed_draft: Option<(crate::domain::ids::RepositoryId, String)>,
}

pub enum QueryPayload {
    Snapshot {
        snapshot: Box<RepositorySnapshot>,
        mutation_error: Option<GitError>,
    },
    Diff(Box<DiffDocument>),
}
