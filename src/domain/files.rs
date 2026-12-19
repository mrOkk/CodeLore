use crate::domain::ids::{ObjectId, RepoPath, RepositoryId, SnapshotVersion};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FileState {
    Clean,
    Added,
    Modified,
    Deleted,
    Renamed,
    Copied,
    TypeChanged,
    Untracked,
    Conflict,
    Unknown,
}

impl FileState {
    pub fn from_status(value: u8) -> Self {
        match value {
            b'.' | b' ' => Self::Clean,
            b'A' => Self::Added,
            b'M' => Self::Modified,
            b'D' => Self::Deleted,
            b'R' => Self::Renamed,
            b'C' => Self::Copied,
            b'T' => Self::TypeChanged,
            b'?' => Self::Untracked,
            b'U' => Self::Conflict,
            _ => Self::Unknown,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Clean => "—",
            Self::Added => "Added",
            Self::Modified => "Modified",
            Self::Deleted => "Deleted",
            Self::Renamed => "Renamed",
            Self::Copied => "Copied",
            Self::TypeChanged => "Type changed",
            Self::Untracked => "Untracked",
            Self::Conflict => "Conflict",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileEntry {
    pub repo_id: RepositoryId,
    pub path: RepoPath,
    pub previous_path: Option<RepoPath>,
    pub index: FileState,
    pub worktree: FileState,
    pub conflict_stages: Vec<Option<ObjectId>>,
    pub modes: Vec<String>,
    pub object_ids: Vec<Option<ObjectId>>,
    pub tracked: bool,
    pub size: Option<u64>,
    pub changed_at: Option<std::time::SystemTime>,
    pub lfs_status: Option<bool>,
}

impl FileEntry {
    pub fn staged(&self) -> bool {
        self.index != FileState::Clean && self.index != FileState::Conflict
    }
    pub fn unstaged(&self) -> bool {
        self.worktree != FileState::Clean
    }
    pub fn stage_label(&self) -> &'static str {
        if self.index == FileState::Conflict {
            "Conflict"
        } else {
            match (self.staged(), self.unstaged()) {
                (true, true) => "Partial",
                (true, false) => "Staged",
                (false, true) => "Unstaged",
                (false, false) => "—",
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FileContext {
    WorkingTree,
    Historical {
        commit: ObjectId,
        parent: Option<ObjectId>,
    },
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FileIdentity {
    pub repo_id: RepositoryId,
    pub path: RepoPath,
    pub context: FileContext,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FileGroup {
    Combined,
    Staged,
    Unstaged,
    Clean,
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FileRowId {
    pub identity: FileIdentity,
    pub group: FileGroup,
}
#[derive(Clone, Debug)]
pub struct FileCatalog {
    pub repo_id: RepositoryId,
    pub version: SnapshotVersion,
    pub paths: Vec<RepoPath>,
}

#[derive(Clone, Debug)]
pub struct HistoricalFile {
    pub commit_oid: ObjectId,
    pub parent_oid: Option<ObjectId>,
    pub path: RepoPath,
    pub old_path: Option<RepoPath>,
    pub status: FileState,
}

#[derive(Clone, Debug)]
pub struct FileView {
    pub source_version: SnapshotVersion,
    pub context: FileContext,
    pub query: String,
    pub preferences: TablePreferences,
    pub selected_rows: Vec<FileRowId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileColumn {
    Name,
    Stage,
    Directory,
    Extension,
    Index,
    Lfs,
    Changed,
    Path,
    RenamedPath,
    Size,
    WorkingTree,
}
impl FileColumn {
    pub const ALL: [Self; 11] = [
        Self::Name,
        Self::Stage,
        Self::Directory,
        Self::Extension,
        Self::Index,
        Self::Lfs,
        Self::Changed,
        Self::Path,
        Self::RenamedPath,
        Self::Size,
        Self::WorkingTree,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Name",
            Self::Stage => "Stage",
            Self::Directory => "Relative directory",
            Self::Extension => "Extension",
            Self::Index => "Index state",
            Self::Lfs => "LFS",
            Self::Changed => "Last changed on",
            Self::Path => "Relative path",
            Self::RenamedPath => "Renamed path",
            Self::Size => "Size",
            Self::WorkingTree => "Working tree state",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnPreference {
    pub id: FileColumn,
    pub width: f32,
    pub visible: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TablePreferences {
    pub columns: Vec<ColumnPreference>,
    pub sort: FileColumn,
    pub ascending: bool,
    pub grouping_enabled: bool,
}
impl Default for TablePreferences {
    fn default() -> Self {
        Self {
            columns: FileColumn::ALL
                .into_iter()
                .map(|id| ColumnPreference {
                    id,
                    width: if id == FileColumn::Name { 150.0 } else { 100.0 },
                    visible: matches!(
                        id,
                        FileColumn::Name
                            | FileColumn::Stage
                            | FileColumn::Directory
                            | FileColumn::Index
                            | FileColumn::WorkingTree
                    ),
                })
                .collect(),
            sort: FileColumn::Name,
            ascending: true,
            grouping_enabled: false,
        }
    }
}
impl TablePreferences {
    pub fn validate(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.columns.retain(|c| seen.insert(c.id));
        for c in &mut self.columns {
            if !c.width.is_finite() {
                c.width = 100.0;
            }
            c.width = c.width.clamp(40.0, 800.0);
        }
        for id in FileColumn::ALL {
            if !seen.contains(&id) {
                self.columns.push(ColumnPreference {
                    id,
                    width: 100.0,
                    visible: false,
                });
            }
        }
        if !self.columns.iter().any(|c| c.visible) {
            self.columns[0].visible = true;
        }
    }
}
