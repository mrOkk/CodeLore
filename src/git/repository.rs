use super::{
    history,
    parsers::{self, oid, text},
    runner::GitRunner,
};
use crate::domain::{
    errors::GitError,
    files::FileState,
    ids::{RepositoryId, SnapshotVersion},
    repository::{
        ActiveOperation, GitRef, RefKind, Remote, RepositoryAvailability, RepositoryRecord,
        RepositorySnapshot, StashEntry,
    },
};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub fn discover(runner: &GitRunner, path: &Path) -> Result<RepositoryRecord, GitError> {
    if !path.is_dir() {
        return Err(GitError::InvalidRepo(path.display().to_string()));
    }
    let root_bytes = runner
        .query(path, None, ["rev-parse", "--show-toplevel"])
        .map_err(|_| GitError::InvalidRepo(path.display().to_string()))?;
    let root = PathBuf::from(text(&root_bytes)?.trim_end_matches(['\r', '\n'])).canonicalize()?;
    let output = runner.query(
        &root,
        None,
        [
            "rev-parse",
            "--path-format=absolute",
            "--absolute-git-dir",
            "--git-common-dir",
        ],
    )?;
    let paths: Vec<_> = text(&output)?.lines().collect();
    if paths.len() != 2 {
        return Err(GitError::Parse("Cannot resolve Git metadata paths".into()));
    }
    let git_dir = PathBuf::from(paths[0]).canonicalize()?;
    let common_git_dir = PathBuf::from(paths[1]).canonicalize()?;
    Ok(RepositoryRecord {
        id: RepositoryId(git_dir.clone()),
        display_name: root
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string()),
        worktree_path: root,
        git_dir,
        common_git_dir,
        availability: RepositoryAvailability::Available,
        last_opened_at: Some(std::time::SystemTime::now()),
        pull_strategy: Default::default(),
        preferred_remote: None,
    })
}

pub fn refresh(
    runner: &GitRunner,
    repo: RepositoryRecord,
    version: SnapshotVersion,
) -> Result<RepositorySnapshot, GitError> {
    let cwd = &repo.worktree_path;
    let id = Some(&repo.id);
    let mut status = parsers::parse_status(
        &runner.query(
            cwd,
            id,
            [
                "status",
                "--porcelain=v2",
                "-z",
                "--branch",
                "--show-stash",
                "--untracked-files=all",
            ],
        )?,
        &repo.id,
    )?;
    super::file_metadata::enrich(runner, &repo, &mut status.files);
    let mut catalog = runner
        .query(cwd, id, ["ls-files", "-z", "--cached", "--deduplicate"])?
        .split(|byte| *byte == 0)
        .filter(|p| !p.is_empty())
        .map(parsers::path)
        .collect::<Result<HashSet<_>, _>>()?;
    catalog.extend(status.files.iter().map(|file| file.path.clone()));
    let mut catalog: Vec<_> = catalog.into_iter().collect();
    catalog.sort_by(|a, b| a.as_path().cmp(b.as_path()));
    let refs_bytes = runner.query(
        cwd,
        id,
        [
            "for-each-ref",
            "--format=%(refname)%00%(objectname)%00%(upstream:short)%00%(symref)%00%(*objectname)",
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ],
    )?;
    let mut refs = Vec::new();
    for row in refs_bytes.split(|b| *b == b'\n').filter(|r| !r.is_empty()) {
        let fields: Vec<_> = row.split(|b| *b == 0).collect();
        if fields.len() != 5 {
            continue;
        }
        if !fields[3].is_empty() {
            continue;
        }
        let full_name = text(fields[0])?.to_owned();
        let (kind, name) = if let Some(n) = full_name.strip_prefix("refs/heads/") {
            (RefKind::Local, n)
        } else if let Some(n) = full_name.strip_prefix("refs/remotes/") {
            (RefKind::Remote, n)
        } else if let Some(n) = full_name.strip_prefix("refs/tags/") {
            (RefKind::Tag, n)
        } else {
            continue;
        };
        refs.push(GitRef {
            name: name.to_owned(),
            full_name,
            kind,
            oid: oid(fields[1])?,
            peeled_oid: if fields[4].is_empty() {
                None
            } else {
                Some(oid(fields[4])?)
            },
            upstream: if fields[2].is_empty() {
                None
            } else {
                Some(text(fields[2])?.into())
            },
        });
    }
    let remotes: Vec<String> = text(&runner.query(cwd, id, ["remote"])?)?
        .lines()
        .map(str::to_owned)
        .collect();
    let remote_details = remotes
        .iter()
        .map(|name| {
            let fetch = runner
                .query(cwd, id, ["remote", "get-url", "--", name])
                .ok()
                .map(|bytes| super::redaction::redact(String::from_utf8_lossy(&bytes).trim()));
            Remote {
                name: name.clone(),
                can_fetch: fetch.is_some(),
                can_push: fetch.is_some(),
                redacted_url: fetch,
            }
        })
        .collect();
    let stash_bytes = runner.query(
        cwd,
        id,
        ["stash", "list", "--format=%H%x00%gd%x00%aI%x00%gs"],
    )?;
    let mut stashes = Vec::new();
    for row in stash_bytes.split(|b| *b == b'\n').filter(|r| !r.is_empty()) {
        let fields: Vec<_> = row.split(|b| *b == 0).collect();
        if fields.len() == 4 {
            stashes.push(StashEntry {
                repo_id: repo.id.clone(),
                oid: oid(fields[0])?,
                selector: text(fields[1])?.into(),
                timestamp: text(fields[2])?.into(),
                subject: text(fields[3])?.into(),
            });
        }
    }
    let active_operation = if repo.git_dir.join("rebase-merge").exists()
        || repo.git_dir.join("rebase-apply").exists()
    {
        ActiveOperation::Rebasing
    } else if repo.git_dir.join("MERGE_HEAD").exists() {
        ActiveOperation::Merging
    } else if repo.git_dir.join("CHERRY_PICK_HEAD").exists() {
        ActiveOperation::CherryPicking
    } else if repo.git_dir.join("REVERT_HEAD").exists() {
        ActiveOperation::Reverting
    } else if status.files.iter().any(|f| f.index == FileState::Conflict) {
        ActiveOperation::UnmergedOther
    } else {
        ActiveOperation::Idle
    };
    let journal = history::journal(runner, &repo, &status.head)?;
    Ok(RepositorySnapshot {
        repo,
        version,
        head: status.head,
        upstream: status.upstream,
        ahead_behind: status.ahead_behind,
        remotes,
        remote_details,
        refs,
        stashes,
        files: status.files,
        catalog,
        journal,
        active_operation,
        captured_at: std::time::SystemTime::now(),
    })
}
