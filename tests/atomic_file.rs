#[test]
fn replacement_preserves_readonly_original_on_refusal() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("file.txt");
    std::fs::write(&path, "old").unwrap();
    let original = path.metadata().unwrap().permissions();
    let mut permissions = original.clone();
    permissions.set_readonly(true);
    std::fs::set_permissions(&path, permissions).unwrap();
    assert!(codelore::platform::files::atomic_write(&path, b"new").is_err());
    assert_eq!(std::fs::read(&path).unwrap(), b"old");
    std::fs::set_permissions(&path, original).unwrap();
}
