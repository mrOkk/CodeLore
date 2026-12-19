mod fixtures;
use codelore::{
    app::{
        messages::{Query, QueryPayload, Request},
        workers::Worker,
    },
    domain::ids::{RequestId, SnapshotVersion},
    git::{repository::discover, runner::CancellationToken},
};
use std::{sync::Arc, time::Duration};

#[test]
fn worker_reports_independent_repositories_and_cancelled_request() {
    let first = fixtures::fixture();
    let second = fixtures::fixture();
    let a = discover(&first.runner, &first.repo).unwrap();
    let b = discover(&second.runner, &second.repo).unwrap();
    let worker = Worker::start(first.runner.clone(), Arc::new(|| {}));
    let cancelled = CancellationToken::default();
    cancelled.cancel();
    for (id, repo, token) in [
        (1, a.clone(), cancelled),
        (2, b.clone(), CancellationToken::default()),
        (3, a.clone(), CancellationToken::default()),
    ] {
        worker
            .requests
            .send(Request {
                id: RequestId(id),
                version: SnapshotVersion(id),
                query: Query::Refresh(repo),
                cancellation: token,
            })
            .unwrap();
    }
    let mut visited = std::collections::HashSet::new();
    for _ in 0..3 {
        let result = worker
            .results
            .recv_timeout(Duration::from_secs(15))
            .unwrap();
        if result.id == RequestId(1) {
            assert!(result.result.is_err());
        } else if let Ok(QueryPayload::Snapshot { snapshot, .. }) = result.result {
            visited.insert(snapshot.repo.id);
        } else {
            panic!("Expected snapshot");
        }
    }
    assert!(visited.contains(&a.id) && visited.contains(&b.id));
}
