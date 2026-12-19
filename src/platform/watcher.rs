use crossbeam_channel::Sender;
use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use std::path::Path;
use std::sync::Arc;

pub fn watch(
    root: &Path,
    git_dir: &Path,
    common_dir: &Path,
    signal: Sender<()>,
) -> notify::Result<RecommendedWatcher> {
    watch_with_wake(root, git_dir, common_dir, signal, Arc::new(|| {}))
}

pub fn watch_with_wake(
    root: &Path,
    git_dir: &Path,
    common_dir: &Path,
    signal: Sender<()>,
    wake: Arc<dyn Fn() + Send + Sync>,
) -> notify::Result<RecommendedWatcher> {
    let mut watcher = notify::recommended_watcher(move |event| {
        if let Ok(event) = event {
            let event: notify::Event = event;
            if !matches!(event.kind, notify::EventKind::Access(_)) {
                let _ = signal.try_send(());
                wake();
            }
        } else {
            let _ = signal.try_send(());
            wake();
        }
    })?;
    watcher.watch(root, RecursiveMode::Recursive)?;
    if !git_dir.starts_with(root) {
        watcher.watch(git_dir, RecursiveMode::Recursive)?;
    }
    if !common_dir.starts_with(root) && common_dir != git_dir {
        watcher.watch(common_dir, RecursiveMode::Recursive)?;
    }
    Ok(watcher)
}
