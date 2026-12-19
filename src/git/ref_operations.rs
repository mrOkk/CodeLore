use crate::{
    domain::{errors::GitError, ids::RefName, repository::RepositoryRecord},
    git::{parsers::oid, runner::GitRunner},
};

#[derive(Clone, Debug)]
pub enum RefAction {
    CreateBranch { name: String, start: String },
    SwitchBranch { name: String },
    DeleteBranch { name: String },
    CreateTag { name: String, start: String },
    DeleteTag { name: String },
    CheckoutDetached { target: String },
    TrackBranch { remote_ref: String, name: String },
    DeleteRemoteRef { remote: String, full_ref: String },
}
pub fn execute(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    action: &RefAction,
) -> Result<(), GitError> {
    let cwd = &repo.worktree_path;
    let id = Some(&repo.id);
    let name = |prefix: &str, name: &str| -> Result<(), GitError> {
        if name.starts_with('-') {
            return Err(GitError::InvalidTarget("Invalid ref name".into()));
        }
        let full = RefName::new(format!("{prefix}{name}")).map_err(GitError::InvalidTarget)?;
        runner.query(cwd, id, ["check-ref-format", full.as_str()])?;
        Ok(())
    };
    let resolve = |target: &str| -> Result<String, GitError> {
        if target.starts_with('-') {
            return Err(GitError::InvalidTarget("Invalid commit target".into()));
        }
        let expression = format!("{target}^{{commit}}");
        let bytes = runner.query(
            cwd,
            id,
            ["rev-parse", "--verify", "--end-of-options", &expression],
        )?;
        Ok(oid(String::from_utf8_lossy(&bytes).trim().as_bytes())?
            .as_str()
            .to_owned())
    };
    let args = match action {
        RefAction::CreateBranch { name: n, start } => {
            name("refs/heads/", n)?;
            vec!["branch".into(), "--".into(), n.clone(), resolve(start)?]
        }
        RefAction::SwitchBranch { name: n } => {
            name("refs/heads/", n)?;
            vec!["switch".into(), "--".into(), n.clone()]
        }
        RefAction::DeleteBranch { name: n } => {
            name("refs/heads/", n)?;
            vec!["branch".into(), "-d".into(), "--".into(), n.clone()]
        }
        RefAction::CreateTag { name: n, start } => {
            name("refs/tags/", n)?;
            vec!["tag".into(), "--".into(), n.clone(), resolve(start)?]
        }
        RefAction::DeleteTag { name: n } => {
            name("refs/tags/", n)?;
            vec!["tag".into(), "-d".into(), "--".into(), n.clone()]
        }
        RefAction::CheckoutDetached { target } => {
            vec!["switch".into(), "--detach".into(), resolve(target)?]
        }
        RefAction::TrackBranch {
            remote_ref,
            name: n,
        } => {
            name("refs/heads/", n)?;
            let remote = RefName::new(remote_ref.clone()).map_err(GitError::InvalidTarget)?;
            if !remote.as_str().starts_with("refs/remotes/") {
                return Err(GitError::InvalidTarget("Choose a remote branch".into()));
            }
            vec![
                "switch".into(),
                "--track".into(),
                "-c".into(),
                n.clone(),
                remote_ref.clone(),
            ]
        }
        RefAction::DeleteRemoteRef { remote, full_ref } => {
            let names = runner.query(cwd, id, ["remote"])?;
            if remote.starts_with('-')
                || !String::from_utf8_lossy(&names).lines().any(|n| n == remote)
            {
                return Err(GitError::InvalidTarget("Unknown remote".into()));
            }
            let target = RefName::new(full_ref.clone()).map_err(GitError::InvalidTarget)?;
            if !target.as_str().starts_with("refs/heads/")
                && !target.as_str().starts_with("refs/tags/")
            {
                return Err(GitError::InvalidTarget("Choose branch or tag".into()));
            }
            vec![
                "push".into(),
                "--delete".into(),
                "--".into(),
                remote.clone(),
                full_ref.clone(),
            ]
        }
    };
    runner.run(cwd, id, args, None, false)?;
    Ok(())
}
