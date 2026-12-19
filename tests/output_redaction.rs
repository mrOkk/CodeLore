use codelore::git::redaction::redact;

#[test]
fn strips_secrets_from_urls_and_authorization() {
    assert_eq!(
        redact("https://tester:secret@example.org/project"),
        "https://[redacted]@example.org/project"
    );
    assert!(!redact("Authorization: Basic test-secret").contains("test-secret"));
    assert!(!redact("access_token=test-secret").contains("test-secret"));
}
