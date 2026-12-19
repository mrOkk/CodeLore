mod fixtures;
use codelore::{
    domain::ids::SnapshotVersion,
    git::{
        repository::{discover, refresh},
        stash::{StashAction, execute},
    },
};
#[test]
fn stash_apply_keeps_entry_and_drop_verifies_oid() {
    let f = fixtures::fixture();
    let repo = discover(&f.runner, &f.repo).unwrap();
    std::fs::write(f.repo.join("a"), "base").unwrap();
    fixtures::git(&f.runner, &f.repo, &["add", "."]).unwrap();
    fixtures::git(&f.runner, &f.repo, &["commit", "-m", "base"]).unwrap();
    std::fs::write(f.repo.join("a"), "changed").unwrap();
    std::fs::write(f.repo.join("untracked"), "new").unwrap();
    execute(
        &f.runner,
        &repo,
        &StashAction::Save {
            message: "fixture".into(),
            include_untracked: true,
        },
    )
    .unwrap();
    let snap = refresh(&f.runner, repo.clone(), SnapshotVersion(1)).unwrap();
    assert!(
        snap.files.is_empty(),
        "Stash save must clear tracked and untracked changes"
    );
    let stash = snap.stashes[0].clone();
    execute(
        &f.runner,
        &repo,
        &StashAction::Apply {
            oid: stash.oid.clone(),
        },
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(f.repo.join("a")).unwrap(),
        "changed"
    );
    assert!(f.repo.join("untracked").exists());
    assert_eq!(
        refresh(&f.runner, repo.clone(), SnapshotVersion(2))
            .unwrap()
            .stashes
            .len(),
        1
    );
    execute(&f.runner, &repo, &StashAction::Drop { oid: stash.oid }).unwrap();
    assert!(
        refresh(&f.runner, repo, SnapshotVersion(3))
            .unwrap()
            .stashes
            .is_empty()
    );
}
