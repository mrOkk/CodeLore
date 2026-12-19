mod fixtures;
use std::time::Duration;

#[test]
fn working_tree_watch_wakes_on_external_change() {
    let fixture = fixtures::fixture();
    let repo = codelore::git::repository::discover(&fixture.runner, &fixture.repo).unwrap();
    let (tx, rx) = crossbeam_channel::bounded(1);
    let _watcher = codelore::platform::watcher::watch(
        &repo.worktree_path,
        &repo.git_dir,
        &repo.common_git_dir,
        tx,
    )
    .unwrap();
    std::fs::write(fixture.repo.join("changed externally.txt"), "change").unwrap();
    rx.recv_timeout(Duration::from_secs(8))
        .expect("working tree event");
}
