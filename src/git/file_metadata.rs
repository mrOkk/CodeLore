use crate::{
    domain::{files::FileEntry, repository::RepositoryRecord},
    git::runner::GitRunner,
};

pub fn enrich(runner: &GitRunner, repo: &RepositoryRecord, files: &mut [FileEntry]) {
    for file in files.iter_mut() {
        if let Ok(meta) = std::fs::symlink_metadata(repo.worktree_path.join(file.path.as_path())) {
            file.size = Some(meta.len());
            file.changed_at = meta.modified().ok();
        }
    }
    if files.is_empty() {
        return;
    }
    let mut input = Vec::new();
    for file in files.iter() {
        input.extend_from_slice(file.path.as_path().to_string_lossy().as_bytes());
        input.push(0);
    }
    if let Ok(output) = runner.run(
        &repo.worktree_path,
        Some(&repo.id),
        ["check-attr", "-z", "--stdin", "filter"],
        Some(&input),
        true,
    ) {
        let parts: Vec<_> = output.split(|b| *b == 0).collect();
        for (file, chunk) in files.iter_mut().zip(parts.as_chunks::<3>().0) {
            if chunk[0] == file.path.as_path().to_string_lossy().as_bytes() {
                file.lfs_status = Some(chunk[2] == b"lfs");
            }
        }
    }
}
