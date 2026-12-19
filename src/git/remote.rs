use super::runner::GitRunner;
use crate::domain::{
    errors::GitError,
    ids::RefName,
    repository::{PullStrategy, RepositoryRecord},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RemoteAction {
    Fetch {
        remote: String,
    },
    FetchAll,
    Pull {
        remote: String,
        branch: String,
        strategy: PullStrategy,
    },
    Push {
        remote: String,
        branch: String,
        set_upstream: bool,
    },
}

pub fn execute(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    action: &RemoteAction,
) -> Result<(), GitError> {
    let cwd = &repo.worktree_path;
    let id = Some(&repo.id);
    let remotes = runner.query(cwd, id, ["remote"])?;
    let remotes = String::from_utf8_lossy(&remotes);
    let names: Vec<_> = remotes.lines().collect();
    let validate_remote = |remote: &str| {
        if !remote.starts_with('-') && names.contains(&remote) {
            Ok(())
        } else {
            Err(GitError::InvalidTarget("Choose a configured remote".into()))
        }
    };
    let validate_branch = |branch: &str| {
        RefName::new(format!("refs/heads/{branch}")).map_err(GitError::InvalidTarget)
    };
    match action {
        RemoteAction::Fetch { remote } => {
            validate_remote(remote)?;
            runner.run(cwd, id, ["fetch", "--", remote], None, false)?;
        }
        RemoteAction::FetchAll => {
            let mut failures = Vec::new();
            for remote in names {
                if let Err(error) = runner.run(cwd, id, ["fetch", "--", remote], None, false) {
                    failures.push(format!("{remote}: {error}"));
                }
            }
            if !failures.is_empty() {
                return Err(GitError::NetworkFailure(failures.join("\n")));
            }
        }
        RemoteAction::Pull {
            remote,
            branch,
            strategy,
        } => {
            validate_remote(remote)?;
            validate_branch(branch)?;
            let current = runner.query(cwd, id, ["symbolic-ref", "--quiet", "HEAD"])?;
            if !String::from_utf8_lossy(&current).starts_with("refs/heads/") {
                return Err(GitError::InvalidTarget(
                    "Pull requires a checked-out branch".into(),
                ));
            }
            let mode = if *strategy == PullStrategy::Merge {
                "--no-rebase"
            } else {
                "--rebase"
            };
            runner.run(cwd, id, ["pull", mode, "--", remote, branch], None, false)?;
        }
        RemoteAction::Push {
            remote,
            branch,
            set_upstream,
        } => {
            validate_remote(remote)?;
            let target = validate_branch(branch)?;
            let current = runner.query(cwd, id, ["symbolic-ref", "--quiet", "HEAD"])?;
            let source = RefName::new(String::from_utf8_lossy(&current).trim().into())
                .map_err(GitError::InvalidTarget)?;
            if !source.as_str().starts_with("refs/heads/") {
                return Err(GitError::InvalidTarget(
                    "Push requires a local branch".into(),
                ));
            }
            let spec = format!("{}:{}", source.as_str(), target.as_str());
            let mut args = vec!["push"];
            if *set_upstream {
                args.push("--set-upstream");
            }
            args.extend(["--", remote, &spec]);
            runner.run(cwd, id, args, None, false)?;
        }
    }
    Ok(())
}
