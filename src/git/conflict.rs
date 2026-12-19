use crate::{
    domain::{
        conflict::{ConflictSession, ConflictSource},
        errors::GitError,
        ids::RepoPath,
        repository::RepositoryRecord,
    },
    git::{
        parsers::{oid, text},
        runner::GitRunner,
    },
};
use sha2::{Digest, Sha256};
use std::{ffi::OsString, path::PathBuf};
fn worktree_path(repo: &RepositoryRecord, path: &RepoPath) -> Result<PathBuf, GitError> {
    let path = repo.worktree_path.join(path.as_path());
    let root = repo.worktree_path.canonicalize()?;
    let parent = path
        .parent()
        .ok_or_else(|| GitError::InvalidTarget("Missing parent".into()))?
        .canonicalize()?;
    if !parent.starts_with(&root) {
        return Err(GitError::InvalidTarget(
            "Conflict path escapes worktree".into(),
        ));
    }
    if let Ok(meta) = std::fs::symlink_metadata(&path)
        && (!meta.is_file()
            || meta.file_type().is_symlink()
            || !path.canonicalize()?.starts_with(&root))
    {
        return Err(GitError::InvalidTarget(
            "Conflict target is not a regular worktree file".into(),
        ));
    }
    Ok(path)
}
pub fn load(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    path: &RepoPath,
) -> Result<ConflictSession, GitError> {
    let target = worktree_path(repo, path)?;
    let raw = runner.query(
        &repo.worktree_path,
        Some(&repo.id),
        [
            OsString::from("ls-files"),
            "-u".into(),
            "-z".into(),
            "--".into(),
            path.as_path().as_os_str().into(),
        ],
    )?;
    if raw.is_empty() {
        return Err(GitError::InvalidTarget("File is not conflicted".into()));
    }
    let mut stages: [Option<ConflictSource>; 3] = [None, None, None];
    for row in raw.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let tab = row
            .iter()
            .position(|b| *b == b'\t')
            .ok_or_else(|| GitError::Parse("Invalid index stage".into()))?;
        let header = row[..tab].split(|b| *b == b' ').collect::<Vec<_>>();
        if header.len() != 3 {
            return Err(GitError::Parse("Invalid index stage header".into()));
        }
        let stage = text(header[2])?
            .parse::<usize>()
            .map_err(|_| GitError::Parse("Invalid stage".into()))?;
        if !(1..=3).contains(&stage) {
            continue;
        }
        let oid = oid(header[1])?;
        let bytes = runner.query(
            &repo.worktree_path,
            Some(&repo.id),
            ["cat-file", "blob", oid.as_str()],
        )?;
        if bytes.len() > 16 * 1024 * 1024 {
            return Err(GitError::UnsupportedDiff(
                "Conflict exceeds editor size limit".into(),
            ));
        }
        stages[stage - 1] = Some(ConflictSource {
            oid,
            mode: text(header[0])?.into(),
            bytes,
        });
    }
    let result = match std::fs::read(&target) {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(error) => return Err(error.into()),
    };
    let mut hash = Sha256::new();
    hash.update(raw);
    if let Some(bytes) = &result {
        hash.update([1]);
        hash.update(bytes);
    } else {
        hash.update([0]);
    }
    let [base, ours, theirs] = stages;
    Ok(ConflictSession {
        repo_id: repo.id.clone(),
        path: path.clone(),
        base,
        ours,
        theirs,
        result,
        source_version: hash.finalize().into(),
    })
}
pub fn save(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    session: &ConflictSession,
    result: Option<&[u8]>,
) -> Result<ConflictSession, GitError> {
    if session.repo_id != repo.id
        || load(runner, repo, &session.path)?.source_version != session.source_version
    {
        return Err(GitError::StaleSelection);
    }
    let path = worktree_path(repo, &session.path)?;
    if let Some(bytes) = result {
        crate::platform::files::atomic_write(&path, bytes)?;
    } else if path.exists() {
        std::fs::remove_file(path)?;
    }
    load(runner, repo, &session.path)
}
pub fn mark_resolved(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    session: &ConflictSession,
    allow_markers: bool,
) -> Result<(), GitError> {
    if session.repo_id != repo.id
        || load(runner, repo, &session.path)?.source_version != session.source_version
    {
        return Err(GitError::StaleSelection);
    }
    if !allow_markers
        && session.result.as_ref().is_some_and(|b| {
            String::from_utf8_lossy(b).lines().any(|l| {
                l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>") || l.starts_with("=======")
            })
        })
    {
        return Err(GitError::InvalidTarget("Conflict markers remain".into()));
    }
    let path = session.path.as_path().as_os_str().to_owned();
    runner.run(
        &repo.worktree_path,
        Some(&repo.id),
        [
            if session.result.is_some() {
                OsString::from("add")
            } else {
                OsString::from("rm")
            },
            "--".into(),
            path,
        ],
        None,
        false,
    )?;
    Ok(())
}
