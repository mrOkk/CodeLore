use super::{
    parsers::{oid, parse_status},
    runner::GitRunner,
};
use crate::domain::{errors::GitError, ids::ObjectId, repository::RepositoryRecord};

pub fn commit(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    message: &str,
) -> Result<ObjectId, GitError> {
    if message.trim().is_empty() || message.contains('\0') {
        return Err(GitError::InvalidTarget(
            "Enter a non-empty commit message".into(),
        ));
    }
    let cwd = &repo.worktree_path;
    let id = Some(&repo.id);
    let status = parse_status(
        &runner.query(
            cwd,
            id,
            [
                "status",
                "--porcelain=v2",
                "-z",
                "--branch",
                "--untracked-files=all",
            ],
        )?,
        &repo.id,
    )?;
    if status
        .files
        .iter()
        .any(|file| file.index == crate::domain::files::FileState::Conflict)
    {
        return Err(GitError::ConflictDetected);
    }
    if !status.files.iter().any(|file| file.staged()) {
        return Err(GitError::InvalidTarget(
            "Stage files before committing".into(),
        ));
    }
    runner.query(cwd, id, ["var", "GIT_AUTHOR_IDENT"])?;
    let previous = runner
        .query(cwd, id, ["rev-parse", "--verify", "HEAD"])
        .ok();
    runner.run(
        cwd,
        id,
        ["commit", "--file=-"],
        Some(message.as_bytes()),
        false,
    )?;
    let head = runner.query(cwd, id, ["rev-parse", "--verify", "HEAD"])?;
    if previous.as_ref() == Some(&head) {
        return Err(GitError::InvalidTarget(
            "Git did not create a new commit".into(),
        ));
    }
    oid(String::from_utf8_lossy(&head).trim().as_bytes())
}
