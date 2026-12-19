use crate::{
    domain::{
        errors::GitError,
        files::{FileState, HistoricalFile},
        ids::{ObjectId, RepoPath},
        repository::RepositoryRecord,
    },
    git::{parsers::path, runner::GitRunner},
};
pub fn changed_files(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    commit: &ObjectId,
    parent: Option<&ObjectId>,
) -> Result<Vec<HistoricalFile>, GitError> {
    let args = if let Some(parent) = parent {
        vec![
            "diff",
            "--name-status",
            "-z",
            "--find-renames",
            parent.as_str(),
            commit.as_str(),
        ]
    } else {
        vec![
            "diff-tree",
            "--root",
            "--no-commit-id",
            "-r",
            "--name-status",
            "-z",
            "--find-renames",
            commit.as_str(),
        ]
    };
    let bytes = runner.query(&repo.worktree_path, Some(&repo.id), args)?;
    let mut chunks = bytes.split(|b| *b == 0).filter(|p| !p.is_empty());
    let mut files = Vec::new();
    while let Some(status) = chunks.next() {
        let kind = FileState::from_status(status[0]);
        let first = path(
            chunks
                .next()
                .ok_or_else(|| GitError::Parse("Missing historical path".into()))?,
        )?;
        let (current, old_path) = if matches!(kind, FileState::Renamed | FileState::Copied) {
            (
                path(
                    chunks
                        .next()
                        .ok_or_else(|| GitError::Parse("Missing rename destination".into()))?,
                )?,
                Some(first),
            )
        } else {
            (first, None)
        };
        files.push(HistoricalFile {
            commit_oid: commit.clone(),
            parent_oid: parent.cloned(),
            path: current,
            old_path,
            status: kind,
        });
    }
    Ok(files)
}
pub fn catalog(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    commit: &ObjectId,
) -> Result<Vec<RepoPath>, GitError> {
    let bytes = runner.query(
        &repo.worktree_path,
        Some(&repo.id),
        ["ls-tree", "-r", "-z", "--name-only", commit.as_str()],
    )?;
    bytes
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .map(path)
        .collect()
}
