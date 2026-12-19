mod fixtures;
use codelore::{
    domain::ids::SnapshotVersion,
    git::{
        advanced::{AdvancedAction, ResetMode, execute},
        repository::{discover, refresh},
    },
};
#[test]
fn fast_forward_and_soft_reset_keep_index_and_worktree() {
    let f = fixtures::fixture();
    let r = &f.runner;
    let p = &f.repo;
    std::fs::write(p.join("a"), "base").unwrap();
    fixtures::git(r, p, &["add", "."]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "base"]).unwrap();
    let repo = discover(r, p).unwrap();
    let old = String::from_utf8(fixtures::git(r, p, &["rev-parse", "HEAD"]).unwrap()).unwrap();
    fixtures::git(r, p, &["switch", "-c", "feature"]).unwrap();
    std::fs::write(p.join("a"), "changed").unwrap();
    fixtures::git(r, p, &["commit", "-am", "feature"]).unwrap();
    fixtures::git(r, p, &["switch", "main"]).unwrap();
    execute(
        r,
        &repo,
        &AdvancedAction::Merge {
            target: "feature".into(),
            ff_only: true,
        },
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(p.join("a")).unwrap(), "changed");
    execute(
        r,
        &repo,
        &AdvancedAction::Reset {
            target: old.trim().into(),
            mode: ResetMode::Soft,
        },
    )
    .unwrap();
    let state = refresh(r, repo, SnapshotVersion(1)).unwrap();
    assert!(state.files[0].staged());
    assert!(!state.files[0].unstaged());
}

#[test]
fn rebase_cherry_pick_revert_and_reset_modes_preserve_expected_axes() {
    let f = fixtures::fixture();
    let r = &f.runner;
    let p = &f.repo;
    std::fs::write(p.join("base"), "base\n").unwrap();
    fixtures::git(r, p, &["add", "base"]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "base"]).unwrap();
    let repo = discover(r, p).unwrap();
    fixtures::git(r, p, &["switch", "-c", "feature"]).unwrap();
    std::fs::write(p.join("feature"), "feature\n").unwrap();
    fixtures::git(r, p, &["add", "feature"]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "feature"]).unwrap();
    fixtures::git(r, p, &["switch", "main"]).unwrap();
    std::fs::write(p.join("main"), "main\n").unwrap();
    fixtures::git(r, p, &["add", "main"]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "main"]).unwrap();
    fixtures::git(r, p, &["switch", "feature"]).unwrap();
    execute(
        r,
        &repo,
        &AdvancedAction::Rebase {
            target: "main".into(),
        },
    )
    .unwrap();
    assert!(p.join("main").exists());
    fixtures::git(r, p, &["switch", "main"]).unwrap();
    execute(
        r,
        &repo,
        &AdvancedAction::CherryPick {
            targets: vec!["feature".into()],
            mainline: None,
        },
    )
    .unwrap();
    assert!(p.join("feature").exists());
    execute(
        r,
        &repo,
        &AdvancedAction::Revert {
            target: "HEAD".into(),
            mainline: None,
        },
    )
    .unwrap();
    assert!(!p.join("feature").exists());
    execute(
        r,
        &repo,
        &AdvancedAction::Reset {
            target: "HEAD~1".into(),
            mode: ResetMode::Mixed,
        },
    )
    .unwrap();
    let state = refresh(r, repo.clone(), SnapshotVersion(1)).unwrap();
    assert!(state.files.iter().any(
        |file| file.path.as_path() == std::path::Path::new("feature")
            && file.unstaged()
            && !file.staged()
    ));
    execute(
        r,
        &repo,
        &AdvancedAction::Reset {
            target: "HEAD".into(),
            mode: ResetMode::Hard,
        },
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(p.join("feature")).unwrap(),
        "feature\n"
    );
    assert!(
        refresh(r, repo, SnapshotVersion(2))
            .unwrap()
            .files
            .is_empty()
    );
}
