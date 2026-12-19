mod fixtures;
use codelore::{
    domain::{
        diff::{Comparison, PatchAction},
        ids::{RepoPath, SnapshotVersion},
    },
    git::{
        diff::read_diff,
        file_operations::{FileAction, apply_files},
        patch::apply_hunk,
        repository::{discover, refresh},
    },
};

#[test]
fn stage_unstage_and_discard_are_scoped_and_hunks_reject_stale() {
    let f = fixtures::fixture();
    let r = &f.runner;
    let p = &f.repo;
    let original = (0..30).map(|i| format!("line {i}\n")).collect::<String>();
    std::fs::write(p.join("sample.txt"), &original).unwrap();
    std::fs::write(p.join("other.txt"), "old\n").unwrap();
    fixtures::git(r, p, &["add", "."]).unwrap();
    fixtures::git(r, p, &["commit", "-m", "base"]).unwrap();
    let edited = original
        .replace("line 1\n", "changed first\n")
        .replace("line 25\n", "changed second\n");
    std::fs::write(p.join("sample.txt"), &edited).unwrap();
    std::fs::write(p.join("other.txt"), "untouched\n").unwrap();
    let repo = discover(r, p).unwrap();
    let path = RepoPath::new("sample.txt".into()).unwrap();
    let version = SnapshotVersion(1);
    let document = read_diff(r, &repo, &path, Comparison::IndexToWorktree, version).unwrap();
    assert_eq!(document.hunks.len(), 2);
    apply_hunk(
        r,
        &repo,
        &document.key,
        document.hunks[0].id,
        PatchAction::Stage,
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(p.join("sample.txt")).unwrap(),
        edited
    );
    assert_eq!(
        std::fs::read_to_string(p.join("other.txt")).unwrap(),
        "untouched\n"
    );
    assert!(
        apply_hunk(
            r,
            &repo,
            &document.key,
            document.hunks[1].id,
            PatchAction::Discard
        )
        .is_err()
    );
    let fresh = read_diff(r, &repo, &path, Comparison::IndexToWorktree, version).unwrap();
    assert_eq!(fresh.hunks.len(), 1);
    apply_hunk(
        r,
        &repo,
        &fresh.key,
        fresh.hunks[0].id,
        PatchAction::Discard,
    )
    .unwrap();
    let snap = refresh(r, repo.clone(), version).unwrap();
    let entry = snap.files.iter().find(|f| f.path == path).unwrap().clone();
    apply_files(r, &repo, &[entry], FileAction::Unstage).unwrap();
    assert!(
        fixtures::git(r, p, &["diff", "--cached"])
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        std::fs::read_to_string(p.join("other.txt")).unwrap(),
        "untouched\n"
    );
}

#[test]
fn unborn_added_file_can_unstage_without_removing_worktree() {
    let f = fixtures::fixture();
    let p = &f.repo;
    std::fs::write(p.join("new.txt"), "new\n").unwrap();
    let repo = discover(&f.runner, p).unwrap();
    let snap = refresh(&f.runner, repo.clone(), SnapshotVersion(1)).unwrap();
    apply_files(&f.runner, &repo, &snap.files, FileAction::Stage).unwrap();
    let snap = refresh(&f.runner, repo.clone(), SnapshotVersion(2)).unwrap();
    apply_files(&f.runner, &repo, &snap.files, FileAction::Unstage).unwrap();
    assert_eq!(std::fs::read_to_string(p.join("new.txt")).unwrap(), "new\n");
    assert!(
        fixtures::git(&f.runner, p, &["ls-files"])
            .unwrap()
            .is_empty()
    );
}

#[test]
fn untracked_text_hunk_stages_and_binary_falls_back() {
    let f = fixtures::fixture();
    let repo = discover(&f.runner, &f.repo).unwrap();
    let path = RepoPath::new("new file.txt".into()).unwrap();
    std::fs::write(f.repo.join(path.as_path()), "one\ntwo\n").unwrap();
    let d = read_diff(
        &f.runner,
        &repo,
        &path,
        Comparison::IndexToWorktree,
        SnapshotVersion(1),
    )
    .unwrap();
    assert_eq!(d.hunks.len(), 1);
    apply_hunk(&f.runner, &repo, &d.key, 0, PatchAction::Stage).unwrap();
    assert!(
        fixtures::git(&f.runner, &f.repo, &["ls-files"])
            .unwrap()
            .windows(12)
            .any(|w| w == b"new file.txt")
    );
    let binary = RepoPath::new("file.bin".into()).unwrap();
    std::fs::write(f.repo.join(binary.as_path()), [0, 1, 0, 255]).unwrap();
    let d = read_diff(
        &f.runner,
        &repo,
        &binary,
        Comparison::IndexToWorktree,
        SnapshotVersion(2),
    )
    .unwrap();
    assert!(d.unsupported.is_some());
}

#[test]
fn destructive_file_actions_require_fresh_scope() {
    let f = fixtures::fixture();
    let repo = discover(&f.runner, &f.repo).unwrap();
    let p = f.repo.join("new.txt");
    std::fs::write(&p, "old").unwrap();
    let snap = refresh(&f.runner, repo.clone(), SnapshotVersion(1)).unwrap();
    std::fs::write(&p, "changed subsequently").unwrap();
    assert!(apply_files(&f.runner, &repo, &snap.files, FileAction::DeleteUntracked).is_err());
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "changed subsequently");
    let snap = refresh(&f.runner, repo.clone(), SnapshotVersion(2)).unwrap();
    apply_files(&f.runner, &repo, &snap.files, FileAction::DeleteUntracked).unwrap();
    assert!(!p.exists());
}

#[test]
fn side_by_side_alignment_pairs_replacements_and_preserves_line_numbers() {
    let (_, hunks, _) = codelore::git::diff_parser::parse(
        b"diff --git a/a b/a\n@@ -1,3 +1,4 @@\n context\n-old\n+new\n+extra\n tail\n",
    );
    let hunk = &hunks[0];
    assert_eq!(hunk.alignment.len(), 4);
    let replacement = &hunk.alignment[1];
    assert_eq!(hunk.lines[replacement.old.unwrap()].text, "old");
    assert_eq!(hunk.lines[replacement.new.unwrap()].text, "new");
    assert_eq!(hunk.alignment[2].old, None);
    assert_eq!(hunk.lines[hunk.alignment[2].new.unwrap()].new, Some(3));
}
