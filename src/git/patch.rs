use crate::{
    domain::{
        diff::{Comparison, DiffKey, PatchAction},
        errors::GitError,
        repository::RepositoryRecord,
    },
    git::{diff::read_diff, runner::GitRunner},
};

pub fn apply_hunk(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    key: &DiffKey,
    hunk_id: usize,
    action: PatchAction,
) -> Result<(), GitError> {
    if repo.id != key.repo_id
        || !matches!(
            (&key.comparison, action),
            (
                Comparison::IndexToWorktree,
                PatchAction::Stage | PatchAction::Discard
            ) | (Comparison::HeadToIndex, PatchAction::Unstage)
        )
    {
        return Err(GitError::InvalidTarget(
            "Hunk action does not match the selected version".into(),
        ));
    }
    let document = read_diff(
        runner,
        repo,
        &key.path,
        key.comparison.clone(),
        key.source_revision,
    )?;
    if document.key.content_token != key.content_token {
        return Err(GitError::StaleSelection);
    }
    if let Some(reason) = document.unsupported {
        return Err(GitError::UnsupportedDiff(reason));
    }
    let hunk = document
        .hunks
        .get(hunk_id)
        .ok_or(GitError::StaleSelection)?;
    if document.hunks.len() > 1
        && (String::from_utf8_lossy(&document.header).contains("new file mode")
            || String::from_utf8_lossy(&document.header).contains("deleted file mode"))
    {
        return Err(GitError::UnsupportedDiff(
            "Partial new/deleted file patch is ambiguous".into(),
        ));
    }
    let mut patch = document.header;
    patch.extend_from_slice(&hunk.raw);
    let mut args = vec!["apply", "--whitespace=nowarn"];
    if action != PatchAction::Discard {
        args.push("--cached");
    }
    if action != PatchAction::Stage {
        args.push("--reverse");
    }
    let mut check = args.clone();
    check.push("--check");
    check.push("-");
    runner.run(
        &repo.worktree_path,
        Some(&repo.id),
        check,
        Some(&patch),
        true,
    )?;
    args.push("-");
    runner.run(
        &repo.worktree_path,
        Some(&repo.id),
        args,
        Some(&patch),
        false,
    )?;
    Ok(())
}
