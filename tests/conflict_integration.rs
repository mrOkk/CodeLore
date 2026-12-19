mod fixtures;
use codelore::{
    domain::ids::RepoPath,
    git::{
        conflict::{load, mark_resolved, save},
        repository::discover,
    },
};
#[test]
fn conflict_save_and_mark_are_separate_and_external_edits_rejected() {
    let f = fixtures::fixture();
    let r = &f.runner;
    let p = &f.repo;
    std::fs::write(p.join("a"), "base\n").unwrap();
    fixtures::git(r, p, &["add", "."]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "base"]).unwrap();
    fixtures::git(r, p, &["switch", "-c", "other"]).unwrap();
    std::fs::write(p.join("a"), "other\n").unwrap();
    fixtures::git(r, p, &["commit", "-am", "other"]).unwrap();
    fixtures::git(r, p, &["switch", "main"]).unwrap();
    std::fs::write(p.join("a"), "main\n").unwrap();
    fixtures::git(r, p, &["commit", "-am", "main"]).unwrap();
    assert!(fixtures::git(r, p, &["merge", "other"]).is_err());
    let repo = discover(r, p).unwrap();
    let path = RepoPath::new("a".into()).unwrap();
    let session = load(r, &repo, &path).unwrap();
    assert_eq!(session.ours.as_ref().unwrap().bytes, b"main\n");
    assert_eq!(session.theirs.as_ref().unwrap().bytes, b"other\n");
    std::fs::write(p.join("a"), "external\n").unwrap();
    assert!(save(r, &repo, &session, Some(b"resolved\n")).is_err());
    let session = load(r, &repo, &path).unwrap();
    let saved = save(r, &repo, &session, Some(b"resolved\n")).unwrap();
    assert!(!fixtures::git(r, p, &["ls-files", "-u"]).unwrap().is_empty());
    mark_resolved(r, &repo, &saved, false).unwrap();
    assert!(fixtures::git(r, p, &["ls-files", "-u"]).unwrap().is_empty());
    assert_eq!(std::fs::read(p.join("a")).unwrap(), b"resolved\n");
}

#[test]
fn modify_delete_conflict_can_choose_deleted_side_and_abort() {
    use codelore::{
        domain::{ids::SnapshotVersion, repository::ActiveOperation},
        git::{
            advanced::{AdvancedAction, RecoveryAction, execute},
            repository::refresh,
        },
    };
    let f = fixtures::fixture();
    let r = &f.runner;
    let p = &f.repo;
    std::fs::write(p.join("a"), "base\n").unwrap();
    fixtures::git(r, p, &["add", "a"]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "base"]).unwrap();
    fixtures::git(r, p, &["switch", "-c", "delete"]).unwrap();
    fixtures::git(r, p, &["rm", "a"]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "delete"]).unwrap();
    fixtures::git(r, p, &["switch", "main"]).unwrap();
    std::fs::write(p.join("a"), "modified\n").unwrap();
    fixtures::git(r, p, &["commit", "-am", "modify"]).unwrap();
    let repo = discover(r, p).unwrap();
    assert!(
        execute(
            r,
            &repo,
            &AdvancedAction::Merge {
                target: "delete".into(),
                ff_only: false
            }
        )
        .is_err()
    );
    assert_eq!(
        refresh(r, repo.clone(), SnapshotVersion(1))
            .unwrap()
            .active_operation,
        ActiveOperation::Merging
    );
    let path = RepoPath::new("a".into()).unwrap();
    let session = load(r, &repo, &path).unwrap();
    assert!(session.theirs.is_none());
    let saved = save(r, &repo, &session, None).unwrap();
    assert!(!p.join("a").exists());
    mark_resolved(r, &repo, &saved, false).unwrap();
    execute(
        r,
        &repo,
        &AdvancedAction::Recover {
            expected: ActiveOperation::Merging,
            action: RecoveryAction::Abort,
        },
    )
    .unwrap();
    assert_eq!(std::fs::read_to_string(p.join("a")).unwrap(), "modified\n");
    assert_eq!(
        refresh(r, repo, SnapshotVersion(2))
            .unwrap()
            .active_operation,
        ActiveOperation::Idle
    );
}
