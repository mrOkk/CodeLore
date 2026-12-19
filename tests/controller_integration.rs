use codelore::domain::ids::{ObjectId, RefName, RepoPath};

#[test]
fn rejects_absolute_or_escaping_paths_and_invalid_object_ids() {
    assert!(RepoPath::new("../secret".into()).is_err());
    assert!(RepoPath::new("folder/../secret".into()).is_err());
    assert!(RepoPath::new("src/файл с пробелами.rs".into()).is_ok());
    assert!(ObjectId::new("g".repeat(40)).is_err());
    assert!(ObjectId::new("b".repeat(40)).is_ok());
    assert!(ObjectId::new("A".repeat(64)).is_ok());
    assert!(RefName::new("refs/heads/feature/x".into()).is_ok());
    assert!(RefName::new("refs/heads/../main".into()).is_err());
    assert!(RefName::new("--force".into()).is_err());
}
