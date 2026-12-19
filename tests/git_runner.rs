mod fixtures;

#[test]
fn passes_literal_path_and_reports_failures() {
    let fixture = fixtures::fixture();
    let path = fixture.repo.join("file [literal].txt");
    std::fs::write(&path, "literal").unwrap();
    fixtures::git(
        &fixture.runner,
        &fixture.repo,
        &["add", "--", "file [literal].txt"],
    )
    .unwrap();
    let result = fixture
        .runner
        .query(&fixture.repo, None, ["ls-files", "-z"])
        .unwrap();
    assert_eq!(&result, b"file [literal].txt\0");
    assert!(
        fixture
            .runner
            .query(&fixture.repo, None, ["not-a-git-command"])
            .is_err()
    );
}

#[test]
fn binary_stdout_is_not_transcoded_or_logged_as_text() {
    let fixture = fixtures::fixture();
    let bytes = [0, 255, 128, 10, 3];
    let oid = fixture
        .runner
        .run(
            &fixture.repo,
            None,
            ["hash-object", "-w", "--stdin"],
            Some(&bytes),
            false,
        )
        .unwrap();
    let oid = String::from_utf8_lossy(&oid);
    let loaded = fixture
        .runner
        .query(&fixture.repo, None, ["cat-file", "blob", oid.trim()])
        .unwrap();
    assert_eq!(loaded, bytes);
}
