use crate::{
    domain::{
        errors::GitError,
        repository::{ActiveOperation, RepositoryRecord},
    },
    git::{parsers::oid, repository::refresh, runner::GitRunner},
};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetMode {
    Soft,
    Mixed,
    Hard,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryAction {
    Continue,
    Skip,
    Abort,
}
#[derive(Clone, Debug)]
pub enum AdvancedAction {
    Merge {
        target: String,
        ff_only: bool,
    },
    Rebase {
        target: String,
    },
    CherryPick {
        targets: Vec<String>,
        mainline: Option<u32>,
    },
    Revert {
        target: String,
        mainline: Option<u32>,
    },
    Reset {
        target: String,
        mode: ResetMode,
    },
    Recover {
        expected: ActiveOperation,
        action: RecoveryAction,
    },
}
pub fn execute(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    action: &AdvancedAction,
) -> Result<(), GitError> {
    let cwd = &repo.worktree_path;
    let id = Some(&repo.id);
    let resolve = |target: &str| -> Result<String, GitError> {
        if target.starts_with('-') || target.trim().is_empty() {
            return Err(GitError::InvalidTarget("Choose a commit or branch".into()));
        }
        let expression = format!("{target}^{{commit}}");
        let bytes = runner.query(
            cwd,
            id,
            ["rev-parse", "--verify", "--end-of-options", &expression],
        )?;
        Ok(oid(String::from_utf8_lossy(&bytes).trim().as_bytes())?
            .as_str()
            .into())
    };
    let state =
        refresh(runner, repo.clone(), crate::domain::ids::SnapshotVersion(0))?.active_operation;
    let mut args: Vec<String> = match action {
        AdvancedAction::Merge { target, ff_only } => {
            let mut args = vec!["merge".into(), "--no-edit".into()];
            if *ff_only {
                args.push("--ff-only".into());
            }
            args.push(resolve(target)?);
            args
        }
        AdvancedAction::Rebase { target } => vec!["rebase".into(), resolve(target)?],
        AdvancedAction::CherryPick { targets, mainline } => {
            if targets.is_empty() {
                return Err(GitError::InvalidTarget("Choose commits".into()));
            }
            let mut args = vec!["cherry-pick".into()];
            if let Some(n) = mainline {
                if *n == 0 {
                    return Err(GitError::InvalidTarget("Mainline starts at 1".into()));
                }
                args.extend(["-m".into(), n.to_string()]);
            }
            for target in targets {
                args.push(resolve(target)?);
            }
            args
        }
        AdvancedAction::Revert { target, mainline } => {
            let mut args = vec!["revert".into(), "--no-edit".into()];
            if let Some(n) = mainline {
                if *n == 0 {
                    return Err(GitError::InvalidTarget("Mainline starts at 1".into()));
                }
                args.extend(["-m".into(), n.to_string()]);
            }
            args.push(resolve(target)?);
            args
        }
        AdvancedAction::Reset { target, mode } => vec![
            "reset".into(),
            match mode {
                ResetMode::Soft => "--soft",
                ResetMode::Mixed => "--mixed",
                ResetMode::Hard => "--hard",
            }
            .into(),
            resolve(target)?,
        ],
        AdvancedAction::Recover { expected, action } => {
            if *expected != state {
                return Err(GitError::StaleSelection);
            }
            let operation = match state {
                ActiveOperation::Merging => "merge",
                ActiveOperation::Rebasing => "rebase",
                ActiveOperation::CherryPicking => "cherry-pick",
                ActiveOperation::Reverting => "revert",
                _ => return Err(GitError::InvalidTarget("No operation to continue".into())),
            };
            let flag = match action {
                RecoveryAction::Continue if state.can_continue() => "--continue",
                RecoveryAction::Skip if state.can_skip() => "--skip",
                RecoveryAction::Abort if state.can_abort() => "--abort",
                _ => {
                    return Err(GitError::InvalidTarget(
                        "Recovery action is unavailable".into(),
                    ));
                }
            };
            vec![operation.into(), flag.into()]
        }
    };
    if !matches!(action, AdvancedAction::Recover { .. }) && state != ActiveOperation::Idle {
        return Err(GitError::OperationInProgress);
    }
    if matches!(
        action,
        AdvancedAction::Recover {
            action: RecoveryAction::Continue,
            ..
        }
    ) {
        args.insert(0, "core.editor=true".into());
        args.insert(0, "-c".into());
    }
    runner.run(cwd, id, args, None, false)?;
    Ok(())
}
