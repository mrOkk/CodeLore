use crate::{
    domain::{
        errors::GitError,
        files::{FileEntry, FileState},
        repository::RepositoryRecord,
    },
    git::{parsers::parse_status, runner::GitRunner},
};
use std::ffi::OsString;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAction {
    Stage,
    Unstage,
    Discard,
    DeleteUntracked,
    DiscardAll,
}

pub fn apply_files(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    entries: &[FileEntry],
    action: FileAction,
) -> Result<(), GitError> {
    if entries.is_empty() {
        return Err(GitError::InvalidTarget("Select files first".into()));
    }
    let cwd = &repo.worktree_path;
    let id = Some(&repo.id);
    let mut status = parse_status(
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
    super::file_metadata::enrich(runner, repo, &mut status.files);
    let mut paths = Vec::<OsString>::new();
    for expected in entries {
        if expected.repo_id != repo.id {
            return Err(GitError::StaleSelection);
        }
        let current = status
            .files
            .iter()
            .find(|file| file.path == expected.path)
            .ok_or(GitError::StaleSelection)?;
        if current.index != expected.index
            || current.worktree != expected.worktree
            || current.previous_path != expected.previous_path
            || current.object_ids != expected.object_ids
            || (matches!(
                action,
                FileAction::Discard | FileAction::DiscardAll | FileAction::DeleteUntracked
            ) && (current.size != expected.size || current.changed_at != expected.changed_at))
        {
            return Err(GitError::StaleSelection);
        }
        if current.index == FileState::Conflict {
            return Err(GitError::InvalidTarget("Resolve the conflict first".into()));
        }
        let supported = match action {
            FileAction::Stage => current.unstaged(),
            FileAction::Unstage => current.staged(),
            FileAction::Discard => current.unstaged() && current.tracked,
            FileAction::DeleteUntracked => {
                !current.tracked && current.worktree == FileState::Untracked
            }
            FileAction::DiscardAll => {
                current.tracked
                    && (current.staged() || current.unstaged())
                    && !matches!(status.head, crate::domain::repository::Head::Unborn(_))
            }
        };
        if !supported {
            return Err(GitError::InvalidTarget(format!(
                "{} is not applicable to this file",
                current.path.display()
            )));
        }
        paths.push(current.path.as_path().as_os_str().into());
        if let Some(old) = &current.previous_path
            && matches!(
                action,
                FileAction::Stage | FileAction::Unstage | FileAction::DiscardAll
            )
        {
            paths.push(old.as_path().as_os_str().into());
        }
    }
    if action == FileAction::DeleteUntracked {
        let root = cwd.canonicalize()?;
        let mut validated = Vec::new();
        for entry in entries {
            let path = cwd.join(entry.path.as_path());
            let metadata = std::fs::symlink_metadata(&path)?;
            if !metadata.is_file()
                || metadata.file_type().is_symlink()
                || !path.canonicalize()?.starts_with(&root)
            {
                return Err(GitError::InvalidTarget(
                    "Untracked target is not a regular file within the worktree".into(),
                ));
            }
            validated.push(path);
        }
        for path in validated {
            std::fs::remove_file(path)?;
        }
        return Ok(());
    }
    let mut args: Vec<OsString> = match action {
        FileAction::Stage => vec!["add".into(), "-A".into()],
        FileAction::Unstage
            if matches!(status.head, crate::domain::repository::Head::Unborn(_)) =>
        {
            vec!["rm".into(), "--cached".into(), "-f".into()]
        }
        FileAction::Unstage => vec!["restore".into(), "--staged".into()],
        FileAction::Discard => vec!["restore".into(), "--worktree".into()],
        FileAction::DiscardAll => vec![
            "restore".into(),
            "--source=HEAD".into(),
            "--staged".into(),
            "--worktree".into(),
        ],
        FileAction::DeleteUntracked => unreachable!(),
    };
    args.push("--".into());
    args.extend(paths);
    runner.run(cwd, id, args, None, false)?;
    Ok(())
}
