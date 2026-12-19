use crate::{
    domain::{errors::GitError, ids::ObjectId, repository::RepositoryRecord},
    git::{parsers::oid, runner::GitRunner},
};
#[derive(Clone, Debug)]
pub enum StashAction {
    Save {
        message: String,
        include_untracked: bool,
    },
    Apply {
        oid: ObjectId,
    },
    Drop {
        oid: ObjectId,
    },
}
pub fn execute(
    runner: &GitRunner,
    repo: &RepositoryRecord,
    action: &StashAction,
) -> Result<(), GitError> {
    let cwd = &repo.worktree_path;
    let id = Some(&repo.id);
    match action {
        StashAction::Save {
            message,
            include_untracked,
        } => {
            let mut args = vec!["stash", "push"];
            if *include_untracked {
                args.push("--include-untracked");
            }
            if !message.trim().is_empty() {
                args.extend(["--message", message]);
            }
            runner.run(cwd, id, args, None, false)?;
        }
        StashAction::Apply { oid: target } | StashAction::Drop { oid: target } => {
            let bytes = runner.query(cwd, id, ["stash", "list", "--format=%H%x00%gd"])?;
            let mut selectors = Vec::new();
            for line in bytes.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
                let mut fields = line.split(|b| *b == 0);
                if fields.next().map(oid).transpose()?.as_ref() == Some(target)
                    && let Some(selector) = fields.next()
                {
                    selectors.push(String::from_utf8_lossy(selector).to_string());
                }
            }
            if selectors.len() != 1 {
                return Err(GitError::StaleSelection);
            }
            match action {
                StashAction::Apply { .. } => {
                    runner.run(cwd, id, ["stash", "apply", target.as_str()], None, false)?;
                }
                _ => {
                    runner.run(cwd, id, ["stash", "drop", &selectors[0]], None, false)?;
                }
            }
        }
    }
    Ok(())
}
