#![allow(dead_code)]
use codelore::{
    domain::errors::GitError,
    git::{executable::GitExecutable, runner::GitRunner},
};
use std::{
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::TempDir;

pub struct Fixture {
    pub temp: TempDir,
    pub repo: PathBuf,
    pub runner: GitRunner,
}

pub fn fixture() -> Fixture {
    let temp = tempfile::tempdir().unwrap();
    let repo = temp.path().join("test repository");
    std::fs::create_dir(&repo).unwrap();
    let executable = GitExecutable::discover(None).unwrap();
    let (tx, _rx) = crossbeam_channel::bounded(100);
    let runner = GitRunner::new(executable, tx);
    git(&runner, &repo, &["init", "--initial-branch=main"]).unwrap();
    git(&runner, &repo, &["config", "user.name", "CodeLore Fixture"]).unwrap();
    git(
        &runner,
        &repo,
        &["config", "user.email", "fixture@example.invalid"],
    )
    .unwrap();
    git(&runner, &repo, &["config", "commit.gpgsign", "false"]).unwrap();
    git(&runner, &repo, &["config", "core.autocrlf", "false"]).unwrap();
    Fixture { temp, repo, runner }
}

pub fn git(runner: &GitRunner, path: &Path, args: &[&str]) -> Result<Vec<u8>, GitError> {
    runner.run(path, None, args, None, false)
}

pub fn actual_git() -> String {
    String::from_utf8_lossy(
        &Command::new("git")
            .arg("--version")
            .output()
            .unwrap()
            .stdout,
    )
    .to_string()
}

pub fn bare_remote(fixture: &Fixture) -> PathBuf {
    let path = fixture.temp.path().join("remote.git");
    std::fs::create_dir(&path).unwrap();
    git(
        &fixture.runner,
        &path,
        &["init", "--bare", "--initial-branch=main"],
    )
    .unwrap();
    path
}
