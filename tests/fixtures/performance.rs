use super::fixtures::{self, Fixture};
use std::fmt::Write;

pub const TRACKED: usize = 20_000;
pub const CHANGED: usize = 200;
pub const BRANCHES: usize = 50;
pub const COMMITS: usize = 50_000;
const SEED_UNIX_TIME: usize = 1_700_000_000;

pub fn generate(fixture: &Fixture) {
    let root = &fixture.repo;
    let runner = &fixture.runner;
    let manifest = serde_json::json!({ "seed_unix_time": SEED_UNIX_TIME, "tracked": TRACKED, "changed": CHANGED, "branches": BRANCHES, "commits": COMMITS });
    std::fs::write(
        fixture.temp.path().join("benchmark-manifest.json"),
        serde_json::to_vec_pretty(&manifest).unwrap(),
    )
    .unwrap();
    let mut stream = String::from(
        "blob\nmark :1\ndata 2\nx\n\ncommit refs/heads/main\ncommitter CodeLore Test <fixture@example.invalid> 1700000000 +0000\ndata 4\nbase\n",
    );
    for index in 0..TRACKED {
        writeln!(&mut stream, "M 100644 :1 files/file-{index:05}.txt").unwrap();
    }
    stream.push('\n');
    for index in 1..COMMITS {
        writeln!(&mut stream,"commit refs/heads/main\ncommitter CodeLore Test <fixture@example.invalid> {} +0000\ndata 4\nnext\n",SEED_UNIX_TIME+index).unwrap();
    }
    stream.push_str("done\n");
    runner
        .run(
            root,
            None,
            ["fast-import", "--quiet"],
            Some(stream.as_bytes()),
            false,
        )
        .unwrap();
    fixtures::git(runner, root, &["reset", "--hard", "main"]).unwrap();
    for index in 1..BRANCHES {
        fixtures::git(runner, root, &["branch", &format!("branch-{index:02}")]).unwrap();
    }
    for index in 0..CHANGED {
        std::fs::write(
            root.join(format!("files/file-{index:05}.txt")),
            "modified\n",
        )
        .unwrap();
    }
}
