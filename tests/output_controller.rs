use codelore::{
    app::output::OutputLog,
    domain::{
        ids::{OperationId, RepositoryId},
        operation::{OperationStatus, OutputEntry, OutputStream},
    },
};
use std::time::SystemTime;

#[test]
fn output_clear_repository_keeps_other_events_and_redacts_secrets() {
    let repo = RepositoryId("a".into());
    let other = RepositoryId("b".into());
    let mut log = OutputLog::default();
    for (id, repo_id) in [(1, &repo), (2, &other)] {
        log.push(OutputEntry {
            operation_id: OperationId(id),
            repo_id: Some(repo_id.clone()),
            timestamp: SystemTime::now(),
            command: "git fetch https://user:secret@example.com".into(),
            detail: "Exit 1".into(),
            status: OperationStatus::Failed,
            stream: OutputStream::Status,
            completion: true,
        });
    }
    assert!(log.entries().all(|entry| !entry.command.contains("secret")));
    log.clear_repository(&repo);
    assert_eq!(log.entries().count(), 1);
    assert_eq!(log.entries().next().unwrap().repo_id.as_ref(), Some(&other));
    log.clear();
    assert_eq!(log.entries().count(), 0);
}
