mod fixtures;
use codelore::{
    app::{controller::Controller, messages::Query},
    persistence::store::PreferencesStore,
};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

fn wait(controller: &mut Controller) {
    let end = Instant::now() + Duration::from_secs(15);
    while controller.loading && Instant::now() < end {
        controller.poll();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(!controller.loading, "Timed out");
    assert!(controller.error.is_none(), "{:?}", controller.error);
}

#[test]
fn two_repositories_select_refresh_and_reopen() {
    let first = fixtures::fixture();
    let second = fixtures::fixture();
    let prefs = tempfile::tempdir().unwrap();
    let store = PreferencesStore::new(prefs.path().join("prefs.json"));
    let mut controller = Controller::with_store(Arc::new(|| {}), Some(store.clone()));
    controller.submit(Query::Open(first.repo.clone()));
    wait(&mut controller);
    let first_id = controller.active.clone().unwrap();
    controller.submit(Query::Open(second.repo.clone()));
    wait(&mut controller);
    assert_ne!(controller.active.as_ref().unwrap(), &first_id);
    assert_eq!(controller.preferences.repositories.len(), 2);
    controller.select_repository(&first_id);
    wait(&mut controller);
    std::fs::write(first.repo.join("external.txt"), "changed").unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while controller.snapshot.as_ref().unwrap().files.is_empty() && Instant::now() < deadline {
        controller.poll();
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(controller.snapshot.as_ref().unwrap().files.len(), 1);
    drop(controller);
    let mut reopened = Controller::with_store(Arc::new(|| {}), Some(store));
    wait(&mut reopened);
    assert_eq!(reopened.active.as_ref(), Some(&first_id));
    assert_eq!(reopened.preferences.repositories.len(), 2);
}

#[test]
fn two_queued_open_requests_preserve_both_repository_records() {
    let first = fixtures::fixture();
    let second = fixtures::fixture();
    let mut controller = Controller::with_store(Arc::new(|| {}), None);
    controller.submit(Query::Open(first.repo.clone()));
    controller.submit(Query::Open(second.repo.clone()));
    wait(&mut controller);
    assert_eq!(controller.preferences.repositories.len(), 2);
    assert_eq!(
        controller.snapshot.as_ref().unwrap().repo.worktree_path,
        second.repo.canonicalize().unwrap()
    );
}
