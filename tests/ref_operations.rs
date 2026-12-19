mod fixtures;
use codelore::git::{
    ref_operations::{RefAction, execute},
    repository::discover,
};
#[test]
fn branch_create_switch_and_protected_current_delete() {
    let f = fixtures::fixture();
    std::fs::write(f.repo.join("a"), "a").unwrap();
    fixtures::git(&f.runner, &f.repo, &["add", "."]).unwrap();
    fixtures::git(&f.runner, &f.repo, &["commit", "-m", "base"]).unwrap();
    let repo = discover(&f.runner, &f.repo).unwrap();
    execute(
        &f.runner,
        &repo,
        &RefAction::CreateBranch {
            name: "work".into(),
            start: "HEAD".into(),
        },
    )
    .unwrap();
    execute(
        &f.runner,
        &repo,
        &RefAction::SwitchBranch {
            name: "work".into(),
        },
    )
    .unwrap();
    assert!(
        execute(
            &f.runner,
            &repo,
            &RefAction::DeleteBranch {
                name: "work".into()
            }
        )
        .is_err()
    );
    execute(
        &f.runner,
        &repo,
        &RefAction::SwitchBranch {
            name: "main".into(),
        },
    )
    .unwrap();
    execute(
        &f.runner,
        &repo,
        &RefAction::DeleteBranch {
            name: "work".into(),
        },
    )
    .unwrap();
}
