use super::{
    parsers::{oid, text},
    runner::GitRunner,
};
use crate::domain::{
    errors::GitError,
    history::CommitRecord,
    ids::{ObjectId, RepoPath},
    repository::{Head, RepositoryRecord},
};
use std::ffi::OsString;

pub fn journal(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    head: &Head,
) -> Result<Vec<CommitRecord>, GitError> {
    if matches!(head, Head::Unborn(_)) {
        return Ok(Vec::new());
    }
    read_history(runner, repo, &[], None, 200, 0)
}

pub fn read_history(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    roots: &[ObjectId],
    path: Option<&RepoPath>,
    limit: usize,
    offset: usize,
) -> Result<Vec<CommitRecord>, GitError> {
    let mut args = vec![
        OsString::from("log"),
        format!("--max-count={}", limit.min(1000)).into(),
        format!("--skip={offset}").into(),
        "--topo-order".into(),
        "-z".into(),
        "--format=%H%x00%P%x00%an%x00%ae%x00%aI%x00%cI%x00%s%x00%B".into(),
    ];
    if roots.is_empty() {
        args.push("HEAD".into());
    } else {
        args.extend(roots.iter().map(|oid| OsString::from(oid.as_str())));
    }
    if let Some(path) = path {
        args.push("--".into());
        args.push(path.as_path().as_os_str().into());
    }
    let output = runner.query(&repo.worktree_path, Some(&repo.id), args)?;
    let fields: Vec<_> = output.split(|byte| *byte == 0).collect();
    let mut commits = Vec::new();
    for row in fields.as_chunks::<8>().0 {
        let parents = row[1]
            .split(|byte| *byte == b' ')
            .filter(|p| !p.is_empty())
            .map(oid)
            .collect::<Result<Vec<_>, _>>()?;
        commits.push(CommitRecord {
            oid: oid(row[0])?,
            parents,
            author: text(row[2])?.into(),
            email: text(row[3])?.into(),
            date: text(row[4])?.into(),
            committer_date: text(row[5])?.into(),
            subject: text(row[6])?.into(),
            message: text(row[7])?.into(),
            refs: Vec::new(),
        });
    }
    Ok(commits)
}
