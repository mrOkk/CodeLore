mod fixtures;
use codelore::{
    app::files_view::build_rows,
    domain::{
        files::{FileGroup, TablePreferences},
        ids::SnapshotVersion,
    },
    git::repository::{discover, refresh},
};
#[test]
fn split_partial_paths_and_hidden_count_use_unique_paths() {
    let f = fixtures::fixture();
    let p = &f.repo;
    std::fs::write(p.join("a.txt"), "before").unwrap();
    std::fs::write(p.join("clean.txt"), "clean").unwrap();
    fixtures::git(&f.runner, p, &["add", "."]).unwrap();
    fixtures::git(&f.runner, p, &["commit", "-m", "base"]).unwrap();
    std::fs::write(p.join("a.txt"), "staged").unwrap();
    fixtures::git(&f.runner, p, &["add", "a.txt"]).unwrap();
    std::fs::write(p.join("a.txt"), "unstaged").unwrap();
    let repo = discover(&f.runner, p).unwrap();
    let snap = refresh(&f.runner, repo, SnapshotVersion(1)).unwrap();
    let pref = TablePreferences {
        grouping_enabled: true,
        ..Default::default()
    };
    let result = build_rows(&snap, "", &pref);
    assert_eq!(result.hidden_count, 1);
    assert_eq!(result.rows.len(), 2);
    assert_eq!(result.rows[0].id.group, FileGroup::Staged);
    assert_eq!(result.rows[1].id.group, FileGroup::Unstaged);
    let result = build_rows(&snap, "CLEAN", &pref);
    assert_eq!(result.hidden_count, 1);
    assert_eq!(result.rows[0].id.group, FileGroup::Clean);
}
