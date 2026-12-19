use super::{repository::discover, runner::GitRunner};
use crate::domain::{errors::GitError, repository::RepositoryRecord};
use std::{ffi::OsString, path::Path};

pub fn init(runner: &GitRunner, path: &Path, branch: &str) -> Result<RepositoryRecord, GitError> {
    if !path.is_dir() {
        return Err(GitError::InvalidTarget(
            "Choose an existing destination folder".into(),
        ));
    }
    if branch.trim().is_empty() || branch.starts_with('-') {
        return Err(GitError::InvalidTarget("Invalid branch name".into()));
    }
    runner.run(
        path,
        None,
        ["init", &format!("--initial-branch={branch}")],
        None,
        false,
    )?;
    discover(runner, path)
}

pub fn clone(
    runner: &GitRunner,
    source: &str,
    destination: &Path,
) -> Result<RepositoryRecord, GitError> {
    if source.trim().is_empty() || destination.as_os_str().is_empty() {
        return Err(GitError::InvalidTarget(
            "Source and destination are required".into(),
        ));
    }
    let parent = destination
        .parent()
        .filter(|p| p.is_dir())
        .ok_or_else(|| GitError::InvalidTarget("Destination parent does not exist".into()))?;
    runner.run(
        parent,
        None,
        [
            OsString::from("clone"),
            OsString::from("--"),
            OsString::from(source),
            destination.as_os_str().to_owned(),
        ],
        None,
        false,
    )?;
    discover(runner, destination)
}
