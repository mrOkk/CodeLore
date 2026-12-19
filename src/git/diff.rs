use super::{diff_parser, runner::GitRunner};
use crate::domain::{
    diff::{Comparison, DiffDocument, DiffKey},
    errors::GitError,
    ids::{RepoPath, SnapshotVersion},
    repository::{Head, RepositoryRecord},
};
use sha2::{Digest, Sha256};
use std::{ffi::OsString, io::Read};

pub fn read_diff(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    path: &RepoPath,
    comparison: Comparison,
    version: SnapshotVersion,
) -> Result<DiffDocument, GitError> {
    let cwd = &repo.worktree_path;
    let id = Some(&repo.id);
    let mut current_head = None;
    let old_path = if !matches!(comparison, Comparison::ParentToCommit { .. }) {
        use crate::domain::files::FileState;
        let mut args: Vec<OsString> = [
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--untracked-files=all",
        ]
        .into_iter()
        .map(Into::into)
        .collect();
        args.push("--".into());
        args.push(path.as_path().as_os_str().into());
        let mut status =
            super::parsers::parse_status(&runner.query(cwd, id, args.clone())?, &repo.id)?;
        // A path-limited status can omit the source of a rename. Only added or
        // untracked paths require the full scan to disambiguate a rename.
        if status.files.iter().any(|file| {
            matches!(file.index, FileState::Added)
                || matches!(file.worktree, FileState::Added | FileState::Untracked)
        }) {
            args.truncate(args.len() - 2);
            status = super::parsers::parse_status(&runner.query(cwd, id, args)?, &repo.id)?;
        }
        current_head = match &status.head {
            Head::Branch { oid, .. } | Head::Detached(oid) => Some(oid.clone()),
            Head::Unborn(_) => None,
        };
        status
            .files
            .iter()
            .find(|file| &file.path == path)
            .and_then(|file| file.previous_path.clone())
    } else if let Comparison::ParentToCommit { parent, commit } = &comparison {
        super::historical_files::changed_files(runner, repo, commit, parent.as_ref())?
            .into_iter()
            .find(|file| &file.path == path)
            .and_then(|file| file.old_path)
    } else {
        None
    };
    let mut args = vec![
        OsString::from("diff"),
        "--no-ext-diff".into(),
        "--no-textconv".into(),
        "--no-color".into(),
        "--full-index".into(),
        "--binary".into(),
    ];
    match &comparison {
        Comparison::HeadToIndex => args.push("--cached".into()),
        Comparison::IndexToWorktree => {}
        Comparison::ParentToCommit { parent, commit } => {
            if let Some(parent) = parent {
                args.push(parent.as_str().into());
                args.push(commit.as_str().into());
            } else {
                args = vec![
                    "diff-tree".into(),
                    "--root".into(),
                    "--no-commit-id".into(),
                    "-r".into(),
                    "-p".into(),
                    "--full-index".into(),
                    commit.as_str().into(),
                ];
            }
        }
    }
    args.push("--".into());
    args.push(path.as_path().as_os_str().into());
    if let Some(old) = &old_path {
        args.push(old.as_path().as_os_str().into());
    }
    let mut raw = runner.query(cwd, id, args)?;
    if raw.is_empty()
        && comparison == Comparison::IndexToWorktree
        && cwd.join(path.as_path()).is_file()
    {
        let tracked = runner.query(
            cwd,
            id,
            [
                OsString::from("ls-files"),
                "-z".into(),
                "--".into(),
                path.as_path().as_os_str().into(),
            ],
        )?;
        if tracked.is_empty() {
            raw = runner.run_accept(
                cwd,
                id,
                [
                    OsString::from("diff"),
                    "--no-index".into(),
                    "--no-color".into(),
                    "--full-index".into(),
                    "--binary".into(),
                    "--".into(),
                    "/dev/null".into(),
                    path.as_path().as_os_str().into(),
                ],
                None,
                true,
                &[0, 1],
            )?;
        }
    }
    let mut hash = Sha256::new();
    hash.update(&raw);
    if !matches!(&comparison, Comparison::ParentToCommit { .. }) {
        if let Some(head) = current_head {
            hash.update(head.as_str());
        }
        let index = runner.query(
            cwd,
            id,
            [
                OsString::from("ls-files"),
                "-s".into(),
                "-z".into(),
                "--".into(),
                path.as_path().as_os_str().into(),
            ],
        )?;
        hash.update(index);
        if comparison == Comparison::IndexToWorktree
            && let Ok(mut file) = std::fs::File::open(cwd.join(path.as_path()))
        {
            let mut buffer = [0u8; 65536];
            loop {
                let count = file.read(&mut buffer)?;
                if count == 0 {
                    break;
                }
                hash.update(&buffer[..count]);
            }
        }
    }
    let size = raw.len();
    let (header, hunks, unsupported) = if size > 8 * 1024 * 1024 {
        (
            Vec::new(),
            Vec::new(),
            Some("Diff exceeds the 8 MiB display limit".into()),
        )
    } else {
        diff_parser::parse(&raw)
    };
    let unsupported = if old_path.is_some() {
        Some("Renamed files require a whole-file operation".into())
    } else {
        unsupported
    };
    Ok(DiffDocument {
        key: DiffKey {
            repo_id: repo.id.clone(),
            path: path.clone(),
            old_path,
            comparison,
            source_revision: version,
            content_token: hash.finalize().into(),
        },
        header,
        hunks,
        unsupported,
        size,
    })
}
