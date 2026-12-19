mod fixtures;
use codelore::git::{commit::commit, repository::discover};

#[test]
fn commit_only_staged_and_rejects_blank_message() {
    let f = fixtures::fixture();
    let repo = discover(&f.runner, &f.repo).unwrap();
    std::fs::write(f.repo.join("a.txt"), "stage\n").unwrap();
    std::fs::write(f.repo.join("b.txt"), "untracked\n").unwrap();
    fixtures::git(&f.runner, &f.repo, &["add", "--", "a.txt"]).unwrap();
    assert!(commit(&f.runner, &repo, "  ").is_err());
    let oid = commit(&f.runner, &repo, "message\n\nbody").unwrap();
    let tree = fixtures::git(&f.runner, &f.repo, &["ls-tree", "--name-only", "HEAD"]).unwrap();
    assert_eq!(String::from_utf8_lossy(&tree).trim(), "a.txt");
    assert_eq!(oid.as_str().len(), 40);
    assert!(f.repo.join("b.txt").exists());
}
