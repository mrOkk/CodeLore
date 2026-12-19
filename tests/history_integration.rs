mod fixtures;
use codelore::{
    domain::{
        diff::Comparison,
        ids::{RepoPath, SnapshotVersion},
    },
    git::{
        diff::read_diff, historical_files::changed_files, history::read_history,
        repository::discover,
    },
};

#[test]
fn root_history_and_historical_file_diff() {
    let f = fixtures::fixture();
    let r = &f.runner;
    let p = &f.repo;
    std::fs::write(p.join("root.txt"), "root content\n").unwrap();
    fixtures::git(r, p, &["add", "."]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "root"]).unwrap();
    let repo = discover(r, p).unwrap();
    let history = read_history(r, &repo, &[], None, 200, 0).unwrap();
    let oid = history[0].oid.clone();
    let files = changed_files(r, &repo, &oid, None).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path.display().to_string(), "root.txt");
    let diff = read_diff(
        r,
        &repo,
        &RepoPath::new("root.txt".into()).unwrap(),
        Comparison::ParentToCommit {
            parent: None,
            commit: oid,
        },
        SnapshotVersion(1),
    )
    .unwrap();
    assert!(!diff.hunks.is_empty());
}
