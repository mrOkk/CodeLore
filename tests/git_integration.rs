mod fixtures;
use codelore::{
    domain::{files::FileState, ids::SnapshotVersion, repository::Head},
    git::repository::{discover, refresh},
};

#[test]
fn opens_empty_and_reads_partial_staging_and_journal() {
    let fixture = fixtures::fixture();
    let runner = &fixture.runner;
    let path = &fixture.repo;
    let repo = discover(runner, path).unwrap();
    let empty = refresh(runner, repo.clone(), SnapshotVersion(1)).unwrap();
    assert!(matches!(empty.head, Head::Unborn(_)));
    std::fs::write(path.join("clean.txt"), "clean").unwrap();
    std::fs::write(path.join("sample.txt"), "first\nsecond\n").unwrap();
    fixtures::git(runner, path, &["add", "."]).unwrap();
    fixtures::git(runner, path, &["commit", "-m", "first"]).unwrap();
    std::fs::write(path.join("sample.txt"), "stage\nsecond\n").unwrap();
    fixtures::git(runner, path, &["add", "--", "sample.txt"]).unwrap();
    std::fs::write(path.join("sample.txt"), "stage\nworking\n").unwrap();
    std::fs::write(path.join("новый файл.txt"), "untracked").unwrap();
    let state = refresh(runner, repo, SnapshotVersion(2)).unwrap();
    assert_eq!(state.journal.len(), 1);
    assert_eq!(state.journal[0].subject, "first");
    assert_eq!(state.files.len(), 2);
    assert_eq!(state.hidden_count(), 1);
    let partial = state
        .files
        .iter()
        .find(|file| file.path.display().to_string() == "sample.txt")
        .unwrap();
    assert_eq!(partial.index, FileState::Modified);
    assert_eq!(partial.worktree, FileState::Modified);
    assert_eq!(partial.stage_label(), "Partial");
    assert!(
        state
            .files
            .iter()
            .any(|file| file.worktree == FileState::Untracked)
    );
}

#[test]
fn detached_annotated_tag_multiple_remotes_and_missing_path() {
    let fixture = fixtures::fixture();
    let runner = &fixture.runner;
    let path = &fixture.repo;
    std::fs::write(path.join("a.txt"), "a").unwrap();
    fixtures::git(runner, path, &["add", "--", "a.txt"]).unwrap();
    fixtures::git(runner, path, &["commit", "-m", "one"]).unwrap();
    fixtures::git(runner, path, &["tag", "-a", "v1", "-m", "tag"]).unwrap();
    fixtures::git(runner, path, &["switch", "--detach", "HEAD"]).unwrap();
    fixtures::git(
        runner,
        path,
        &[
            "remote",
            "add",
            "origin",
            "https://user:secret@example.invalid/repo",
        ],
    )
    .unwrap();
    fixtures::git(runner, path, &["remote", "add", "other", "../other"]).unwrap();
    let repo = discover(runner, path).unwrap();
    let snapshot = refresh(runner, repo, SnapshotVersion(1)).unwrap();
    assert!(matches!(snapshot.head, Head::Detached(_)));
    assert_eq!(snapshot.remotes.len(), 2);
    assert!(snapshot.remote_details.iter().all(|r| {
        r.redacted_url
            .as_ref()
            .is_some_and(|url| !url.contains("secret"))
    }));
    assert!(
        snapshot
            .refs
            .iter()
            .any(|r| r.name == "v1" && r.peeled_oid.is_some())
    );
    assert!(discover(runner, &path.join("absent")).is_err());
}

#[test]
fn status_rename_with_spaces_and_tag() {
    let fixture = fixtures::fixture();
    let r = &fixture.runner;
    let p = &fixture.repo;
    std::fs::write(p.join("old name.txt"), "data").unwrap();
    fixtures::git(r, p, &["add", "."]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "base"]).unwrap();
    fixtures::git(r, p, &["tag", "v1"]).unwrap();
    fixtures::git(r, p, &["mv", "--", "old name.txt", "new name.txt"]).unwrap();
    let state = refresh(r, discover(r, p).unwrap(), SnapshotVersion(1)).unwrap();
    assert_eq!(state.files[0].index, FileState::Renamed);
    assert_eq!(
        state.files[0]
            .previous_path
            .as_ref()
            .unwrap()
            .display()
            .to_string(),
        "old name.txt"
    );
    assert!(state.refs.iter().any(|item| item.name == "v1"));
}

#[test]
fn init_and_clone_local_remote() {
    let fixture = fixtures::fixture();
    let remote = fixtures::bare_remote(&fixture);
    let new_repo = fixture.temp.path().join("new repository");
    std::fs::create_dir(&new_repo).unwrap();
    let init = codelore::git::operations::init(&fixture.runner, &new_repo, "main").unwrap();
    assert!(matches!(
        refresh(&fixture.runner, init, SnapshotVersion(1))
            .unwrap()
            .head,
        Head::Unborn(_)
    ));
    let destination = fixture.temp.path().join("cloned repository");
    let clone =
        codelore::git::operations::clone(&fixture.runner, remote.to_str().unwrap(), &destination)
            .unwrap();
    assert!(clone.worktree_path.is_dir());
    assert!(refresh(&fixture.runner, clone, SnapshotVersion(1)).is_ok());
}
