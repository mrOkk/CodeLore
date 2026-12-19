use codelore::git::executable::GitExecutable;

#[test]
fn discovers_supported_git_and_rejects_missing_path() {
    assert!(GitExecutable::discover(None).is_ok());
    assert!(GitExecutable::validate(std::path::Path::new("missing-git.exe")).is_err());
}
