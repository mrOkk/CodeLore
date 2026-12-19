mod fixtures;
#[path = "fixtures/performance.rs"]
mod performance;
use codelore::{
    domain::ids::SnapshotVersion,
    git::repository::{discover, refresh},
};
use std::time::Instant;

#[test]
#[ignore = "Generates a 20,000-file, 50,000-commit benchmark repository"]
fn benchmark_repository_status() {
    let fixture = fixtures::fixture();
    let root = &fixture.repo;
    let runner = &fixture.runner;
    performance::generate(&fixture);
    let mut samples = Vec::new();
    for index in 1..=20 {
        let started = Instant::now();
        let repo = discover(runner, root).unwrap();
        let snapshot = refresh(runner, repo, SnapshotVersion(index)).unwrap();
        assert_eq!(snapshot.files.len(), performance::CHANGED);
        assert_eq!(snapshot.catalog.len(), performance::TRACKED);
        assert_eq!(snapshot.refs.len(), performance::BRANCHES);
        let elapsed = started.elapsed().as_millis();
        println!("Status {index}: {elapsed} ms");
        samples.push(elapsed);
    }
    samples.sort_unstable();
    println!("Status p95: {} ms", samples[18]);
    let repo = discover(runner, root).unwrap();
    let snapshot = refresh(runner, repo.clone(), SnapshotVersion(21)).unwrap();
    let preferences = codelore::domain::files::TablePreferences::default();
    let mut search = Vec::new();
    for index in 0..100 {
        let query = if index % 2 == 0 { "file" } else { "" };
        let started = Instant::now();
        let rows = codelore::app::files_view::build_rows(&snapshot, query, &preferences);
        assert_eq!(rows.rows.len(), if query.is_empty() { 200 } else { 20_000 });
        search.push(started.elapsed().as_micros());
    }
    search.sort_unstable();
    println!("Search model p95: {:.2} ms", search[94] as f64 / 1000.0);
    let mut graph = Vec::new();
    for _ in 0..20 {
        let started = Instant::now();
        let commits =
            codelore::git::history::read_history(runner, &repo, &[], None, 200, 0).unwrap();
        assert_eq!(commits.len(), 200);
        let mut builder = codelore::history_graph::lanes::LaneBuilder::default();
        assert_eq!(builder.append(&commits).len(), 200);
        graph.push(started.elapsed().as_millis());
    }
    graph.sort_unstable();
    println!("Graph first page p95: {} ms", graph[18]);
    let path = codelore::domain::ids::RepoPath::new("files/file-00000.txt".into()).unwrap();
    std::fs::write(root.join(path.as_path()), "abcdefghij\n".repeat(9500)).unwrap();
    let mut diffs = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        let doc = codelore::git::diff::read_diff(
            runner,
            &repo,
            &path,
            codelore::domain::diff::Comparison::IndexToWorktree,
            SnapshotVersion(21),
        )
        .unwrap();
        assert!(doc.size >= 100 * 1024);
        diffs.push(start.elapsed().as_millis());
    }
    diffs.sort_unstable();
    println!("100 KiB diff p95: {} ms", diffs[18]);
}
