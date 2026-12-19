mod fixtures;
use codelore::git::{
    commit::commit,
    remote::{RemoteAction, execute},
    repository::discover,
};
#[test]
fn local_bare_remote_push_and_fetch() {
    let f = fixtures::fixture();
    let remote = fixtures::bare_remote(&f);
    let repo = discover(&f.runner, &f.repo).unwrap();
    fixtures::git(
        &f.runner,
        &f.repo,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    )
    .unwrap();
    std::fs::write(f.repo.join("a.txt"), "content").unwrap();
    fixtures::git(&f.runner, &f.repo, &["add", "a.txt"]).unwrap();
    let oid = commit(&f.runner, &repo, "first").unwrap();
    execute(
        &f.runner,
        &repo,
        &RemoteAction::Push {
            remote: "origin".into(),
            branch: "main".into(),
            set_upstream: true,
        },
    )
    .unwrap();
    execute(
        &f.runner,
        &repo,
        &RemoteAction::Fetch {
            remote: "origin".into(),
        },
    )
    .unwrap();
    let target = fixtures::git(&f.runner, &remote, &["rev-parse", "refs/heads/main"]).unwrap();
    assert_eq!(String::from_utf8_lossy(&target).trim(), oid.as_str());
}
