use crate::domain::ids::{ObjectId, RepoPath, RepositoryId, SnapshotVersion};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Comparison {
    HeadToIndex,
    IndexToWorktree,
    ParentToCommit {
        parent: Option<ObjectId>,
        commit: ObjectId,
    },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffKey {
    pub repo_id: RepositoryId,
    pub path: RepoPath,
    pub old_path: Option<RepoPath>,
    pub comparison: Comparison,
    pub source_revision: SnapshotVersion,
    pub content_token: [u8; 32],
}
#[derive(Clone, Debug)]
pub struct Hunk {
    pub id: usize,
    pub header: String,
    pub old_start: u64,
    pub new_start: u64,
    pub raw: Vec<u8>,
    pub lines: Vec<DiffLine>,
    pub alignment: Vec<LineAlignment>,
}
#[derive(Clone, Debug)]
pub struct DiffLine {
    pub kind: LineKind,
    pub old: Option<u64>,
    pub new: Option<u64>,
    pub text: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineKind {
    Context,
    Added,
    Removed,
    Marker,
}
#[derive(Clone, Debug)]
pub struct DiffDocument {
    pub key: DiffKey,
    pub header: Vec<u8>,
    pub hunks: Vec<Hunk>,
    pub unsupported: Option<String>,
    pub size: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatchAction {
    Stage,
    Unstage,
    Discard,
}
#[derive(Clone, Debug)]
pub struct PatchIntent {
    pub key: DiffKey,
    pub hunk_id: usize,
    pub action: PatchAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineAlignment {
    pub old: Option<usize>,
    pub new: Option<usize>,
}

pub fn align_lines(lines: &[DiffLine]) -> Vec<LineAlignment> {
    let mut rows = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if matches!(lines[index].kind, LineKind::Context | LineKind::Marker) {
            rows.push(LineAlignment {
                old: Some(index),
                new: Some(index),
            });
            index += 1;
            continue;
        }
        let mut removed = Vec::new();
        let mut added = Vec::new();
        while index < lines.len() {
            match lines[index].kind {
                LineKind::Removed => removed.push(index),
                LineKind::Added => added.push(index),
                _ => break,
            }
            index += 1;
        }
        for offset in 0..removed.len().max(added.len()) {
            rows.push(LineAlignment {
                old: removed.get(offset).copied(),
                new: added.get(offset).copied(),
            });
        }
    }
    rows
}
