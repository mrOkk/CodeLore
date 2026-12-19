mod fixtures;
use codelore::{domain::errors::GitError, git::runner::CancellationToken};
use std::time::{Duration, Instant};
#[test]
fn cancellation_terminates_controlled_git_process() {
    let fixture = fixtures::fixture();
    let token = CancellationToken::default();
    let runner = fixture.runner.with_cancellation(token.clone());
    let start = Instant::now();
    let handle = std::thread::spawn(move || {
        runner.query(
            &fixture.repo,
            None,
            ["-c", "alias.codelore-wait=!sleep 12", "codelore-wait"],
        )
    });
    std::thread::sleep(Duration::from_millis(300));
    token.cancel();
    assert_eq!(handle.join().unwrap().unwrap_err(), GitError::Cancelled);
    assert!(start.elapsed() < Duration::from_secs(5));
}
