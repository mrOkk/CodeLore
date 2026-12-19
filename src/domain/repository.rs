use super::{
    files::FileEntry,
    history::CommitRecord,
    ids::{ObjectId, RepoPath, RepositoryId, SnapshotVersion},
};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, time::SystemTime};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RepositoryAvailability {
    #[default]
    Unknown,
    Available,
    Unavailable,
}

#[derive(Clone, Debug)]
pub struct Remote {
    pub name: String,
    pub redacted_url: Option<String>,
    pub can_fetch: bool,
    pub can_push: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PullStrategy {
    #[default]
    Merge,
    Rebase,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RepositoryRecord {
    pub id: RepositoryId,
    pub display_name: String,
    pub worktree_path: PathBuf,
    pub git_dir: PathBuf,
    pub common_git_dir: PathBuf,
    #[serde(default)]
    pub availability: RepositoryAvailability,
    #[serde(default)]
    pub last_opened_at: Option<SystemTime>,
    pub pull_strategy: PullStrategy,
    pub preferred_remote: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Head {
    Unborn(String),
    Branch { name: String, oid: ObjectId },
    Detached(ObjectId),
}

impl Head {
    pub fn label(&self) -> &str {
        match self {
            Self::Unborn(name) | Self::Branch { name, .. } => name,
            Self::Detached(_) => "Detached HEAD",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefKind {
    Local,
    Remote,
    Tag,
}

#[derive(Clone, Debug)]
pub struct GitRef {
    pub name: String,
    pub full_name: String,
    pub kind: RefKind,
    pub oid: ObjectId,
    pub peeled_oid: Option<ObjectId>,
    pub upstream: Option<String>,
}

#[derive(Clone, Debug)]
pub struct StashEntry {
    pub repo_id: RepositoryId,
    pub selector: String,
    pub oid: ObjectId,
    pub subject: String,
    pub timestamp: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum ActiveOperation {
    #[default]
    Idle,
    Merging,
    Rebasing,
    CherryPicking,
    Reverting,
    UnmergedOther,
}

impl ActiveOperation {
    pub fn can_continue(&self) -> bool {
        matches!(
            self,
            Self::Merging | Self::Rebasing | Self::CherryPicking | Self::Reverting
        )
    }
    pub fn can_skip(&self) -> bool {
        matches!(self, Self::Rebasing | Self::CherryPicking | Self::Reverting)
    }
    pub fn can_abort(&self) -> bool {
        self.can_continue()
    }
}

#[derive(Clone, Debug)]
pub struct RepositorySnapshot {
    pub repo: RepositoryRecord,
    pub version: SnapshotVersion,
    pub head: Head,
    pub upstream: Option<String>,
    pub ahead_behind: Option<(u32, u32)>,
    pub remotes: Vec<String>,
    pub remote_details: Vec<Remote>,
    pub refs: Vec<GitRef>,
    pub stashes: Vec<StashEntry>,
    pub files: Vec<FileEntry>,
    pub catalog: Vec<RepoPath>,
    pub journal: Vec<CommitRecord>,
    pub active_operation: ActiveOperation,
    pub captured_at: SystemTime,
}

impl RepositorySnapshot {
    pub fn hidden_count(&self) -> usize {
        self.catalog.len().saturating_sub(self.files.len())
    }
}
