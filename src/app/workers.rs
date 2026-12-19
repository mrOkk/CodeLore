use crate::{
    app::messages::{Query, QueryPayload, QueryResult, Request},
    git::{operations, repository, runner::GitRunner},
};
use crossbeam_channel::{Receiver, Sender, bounded};
use std::{
    collections::{HashSet, VecDeque},
    path::PathBuf,
    sync::Arc,
    thread,
};

pub struct Worker {
    pub requests: Sender<Request>,
    pub results: Receiver<QueryResult>,
}

impl Worker {
    pub fn start(runner: GitRunner, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        let (requests, input) = bounded::<Request>(16);
        let (output, results) = bounded(16);
        thread::spawn(move || {
            let (finished, done) = bounded::<PathBuf>(4);
            let mut pending = VecDeque::<Request>::new();
            let mut active = HashSet::<PathBuf>::new();
            let mut disconnected = false;
            loop {
                while active.len() < 4 {
                    let Some(index) = pending
                        .iter()
                        .position(|request| !active.contains(&scope(&request.query)))
                    else {
                        break;
                    };
                    let request = pending.remove(index).unwrap();
                    let key = scope(&request.query);
                    active.insert(key.clone());
                    let runner = runner.with_cancellation(request.cancellation.clone());
                    let output = output.clone();
                    let finished = finished.clone();
                    let wake = wake.clone();
                    thread::spawn(move || {
                        let add_to_list = matches!(
                            &request.query,
                            Query::Open(_) | Query::Init { .. } | Query::Clone { .. }
                        );
                        let is_diff = matches!(&request.query, Query::Diff { .. });
                        let refresh_runner = runner.with_cancellation(Default::default());
                        let mut committed_draft = None;
                        let result = match request.query {
                            Query::Diff {
                                repo,
                                path,
                                comparison,
                                version,
                            } => crate::git::diff::read_diff(
                                &runner, &repo, &path, comparison, version,
                            )
                            .map(|document| QueryPayload::Diff(Box::new(document))),
                            Query::FileAction {
                                repo,
                                entries,
                                action,
                            } => {
                                let mutation_error = crate::git::file_operations::apply_files(
                                    &runner, &repo, &entries, action,
                                )
                                .err();
                                repository::refresh(&refresh_runner, repo, request.version).map(
                                    |snapshot| QueryPayload::Snapshot {
                                        snapshot: Box::new(snapshot),
                                        mutation_error,
                                    },
                                )
                            }
                            Query::Patch { repo, intent } => {
                                let mutation_error = crate::git::patch::apply_hunk(
                                    &runner,
                                    &repo,
                                    &intent.key,
                                    intent.hunk_id,
                                    intent.action,
                                )
                                .err();
                                repository::refresh(&refresh_runner, repo, request.version).map(
                                    |snapshot| QueryPayload::Snapshot {
                                        snapshot: Box::new(snapshot),
                                        mutation_error,
                                    },
                                )
                            }
                            Query::Commit {
                                repo,
                                message,
                                push,
                            } => {
                                let result = crate::git::commit::commit(&runner, &repo, &message);
                                let mutation_error = match result {
                                    Ok(_) => {
                                        committed_draft = Some((repo.id.clone(), message));
                                        push.and_then(|action| {
                                            crate::git::remote::execute(&runner, &repo, &action)
                                                .err()
                                        })
                                    }
                                    Err(error) => Some(error),
                                };
                                repository::refresh(&refresh_runner, repo, request.version).map(
                                    |snapshot| QueryPayload::Snapshot {
                                        snapshot: Box::new(snapshot),
                                        mutation_error,
                                    },
                                )
                            }
                            Query::Remote { mut repo, action } => {
                                if let crate::git::remote::RemoteAction::Pull {
                                    strategy,
                                    remote,
                                    ..
                                } = &action
                                {
                                    repo.pull_strategy = *strategy;
                                    repo.preferred_remote = Some(remote.clone());
                                }
                                let mutation_error =
                                    crate::git::remote::execute(&runner, &repo, &action).err();
                                repository::refresh(&refresh_runner, repo, request.version).map(
                                    |snapshot| QueryPayload::Snapshot {
                                        snapshot: Box::new(snapshot),
                                        mutation_error,
                                    },
                                )
                            }
                            Query::Ref { repo, action } => {
                                let mutation_error =
                                    crate::git::ref_operations::execute(&runner, &repo, &action)
                                        .err();
                                repository::refresh(&refresh_runner, repo, request.version).map(
                                    |snapshot| QueryPayload::Snapshot {
                                        snapshot: Box::new(snapshot),
                                        mutation_error,
                                    },
                                )
                            }
                            Query::Stash { repo, action } => {
                                let mutation_error =
                                    crate::git::stash::execute(&runner, &repo, &action).err();
                                repository::refresh(&refresh_runner, repo, request.version).map(
                                    |snapshot| QueryPayload::Snapshot {
                                        snapshot: Box::new(snapshot),
                                        mutation_error,
                                    },
                                )
                            }
                            Query::Advanced { repo, action } => {
                                let mutation_error =
                                    crate::git::advanced::execute(&runner, &repo, &action).err();
                                repository::refresh(&refresh_runner, repo, request.version).map(
                                    |snapshot| QueryPayload::Snapshot {
                                        snapshot: Box::new(snapshot),
                                        mutation_error,
                                    },
                                )
                            }
                            query => match query {
                                Query::Open(path) => repository::discover(&runner, &path),
                                Query::Refresh(repo) => {
                                    repository::discover(&runner, &repo.worktree_path).map(
                                        |mut refreshed| {
                                            refreshed.pull_strategy = repo.pull_strategy;
                                            refreshed.preferred_remote = repo.preferred_remote;
                                            refreshed
                                        },
                                    )
                                }
                                Query::Init { path, branch } => {
                                    operations::init(&runner, &path, &branch)
                                }
                                Query::Clone {
                                    source,
                                    destination,
                                } => operations::clone(&runner, &source, &destination),
                                _ => unreachable!(),
                            }
                            .and_then(|repo| repository::refresh(&runner, repo, request.version))
                            .map(|snapshot| QueryPayload::Snapshot {
                                snapshot: Box::new(snapshot),
                                mutation_error: None,
                            }),
                        };
                        let _ = output.send(QueryResult {
                            id: request.id,
                            result,
                            add_to_list,
                            is_diff,
                            committed_draft,
                        });
                        wake();
                        let _ = finished.send(key);
                    });
                }
                if disconnected && pending.is_empty() && active.is_empty() {
                    break;
                }
                if disconnected || pending.len() >= 16 {
                    if let Ok(key) = done.recv() {
                        active.remove(&key);
                    } else {
                        break;
                    }
                } else {
                    crossbeam_channel::select! {
                        recv(input) -> message => match message {Ok(request)=>pending.push_back(request),Err(_)=>disconnected=true},
                        recv(done) -> message => if let Ok(key)=message {active.remove(&key);},
                    }
                }
            }
        });
        Self { requests, results }
    }
}

fn scope(query: &Query) -> PathBuf {
    match query {
        Query::Refresh(repo)
        | Query::Diff { repo, .. }
        | Query::FileAction { repo, .. }
        | Query::Patch { repo, .. }
        | Query::Commit { repo, .. }
        | Query::Remote { repo, .. }
        | Query::Ref { repo, .. }
        | Query::Stash { repo, .. }
        | Query::Advanced { repo, .. } => repo.common_git_dir.clone(),
        // Opening and creating repositories share an ordered discovery queue.
        Query::Open(_) | Query::Init { .. } | Query::Clone { .. } => {
            PathBuf::from("CodeLore-discovery-queue")
        }
    }
}
