use crate::{
    app::{
        messages::{Query, QueryPayload, Request},
        output::OutputLog,
        store::RepositoryStore,
        workers::Worker,
    },
    domain::{
        diff::{Comparison, DiffDocument, PatchAction, PatchIntent},
        files::{FileEntry, FileGroup, FileRowId, TablePreferences},
        ids::{RepoPath, RepositoryId, RequestId, SnapshotVersion},
        operation::OutputEntry,
        repository::RepositorySnapshot,
    },
    git::{
        executable::GitExecutable,
        file_operations::FileAction,
        runner::{CancellationToken, GitRunner},
    },
    persistence::{model::PreferencesDocument, store::PreferencesStore},
    platform::watcher,
};
use crossbeam_channel::{Receiver, Sender, bounded};
use std::{
    path::PathBuf,
    sync::Arc,
    time::{Duration, Instant},
};

pub struct Controller {
    pub preferences: PreferencesDocument,
    pub snapshot: Option<Arc<RepositorySnapshot>>,
    pub active: Option<RepositoryId>,
    pub selected_file: Option<RepoPath>,
    pub selected_rows: Vec<FileRowId>,
    pub file_search: String,
    pub diff: Option<DiffDocument>,
    pub diff_error: Option<String>,
    pub diff_loading: bool,
    pub comparison: Comparison,
    pub split_diff: bool,
    pub pending_discard: Option<PendingDiscard>,
    pub file_picker: Option<FilePicker>,
    pub remote_dialog: Option<RemoteDialog>,
    pub ref_dialog: Option<RefDialog>,
    pub stash_dialog: Option<StashDialog>,
    pub advanced_dialog: Option<AdvancedDialog>,
    pub conflict_snapshot: Option<Arc<RepositorySnapshot>>,
    pub conflict_path: Option<RepoPath>,
    pub conflict_revision: u64,
    pub credential_prompt: Option<crate::platform::credentials::CredentialPrompt>,
    pub credential_input: String,
    credential_rx: Receiver<crate::platform::credentials::CredentialPrompt>,
    credential_tx: Sender<crate::platform::credentials::CredentialPrompt>,
    rows_cache: Option<(
        RepositoryId,
        SnapshotVersion,
        String,
        TablePreferences,
        Arc<crate::app::files_view::FileRows>,
    )>,
    latest_diff: RequestId,
    diff_cancellation: Option<CancellationToken>,
    pub selected_commit: Option<crate::domain::ids::ObjectId>,
    pub loading: bool,
    pub error: Option<String>,
    pub executable: Option<GitExecutable>,
    pub output: Arc<std::sync::Mutex<OutputLog>>,
    pub log_open: bool,
    pub log_snapshot: Option<Arc<RepositorySnapshot>>,
    pub log_revision: u64,
    pub log_file_filter: Option<RepoPath>,
    store: RepositoryStore,
    worker: Option<Worker>,
    output_rx: Receiver<OutputEntry>,
    output_tx: Sender<OutputEntry>,
    wake: Arc<dyn Fn() + Send + Sync>,
    preferences_tx: Option<Sender<PreferencesDocument>>,
    preferences_thread: Option<std::thread::JoinHandle<()>>,
    sequence: u64,
    latest: RequestId,
    current_read: Option<CancellationToken>,
    current_request: Option<CancellationToken>,
    pub output_active_only: bool,
    watch: Option<notify::RecommendedWatcher>,
    watch_rx: Receiver<()>,
    watch_tx: Sender<()>,
    refresh_at: Option<Instant>,
}

pub enum PendingDiscard {
    Files {
        repo_id: RepositoryId,
        version: SnapshotVersion,
        entries: Vec<FileEntry>,
        action: FileAction,
    },
    Hunk(PatchIntent),
}
pub struct FilePicker {
    pub action: FileAction,
    pub repo_id: RepositoryId,
    pub version: SnapshotVersion,
    pub entries: Vec<(FileEntry, bool)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteMode {
    Pull,
    Fetch,
    Push,
    CommitAndPush,
}
pub struct RemoteDialog {
    pub repo_id: RepositoryId,
    pub version: SnapshotVersion,
    pub mode: RemoteMode,
    pub remote: String,
    pub branch: String,
    pub set_upstream: bool,
    pub strategy: crate::domain::repository::PullStrategy,
}
pub struct RefDialog {
    pub repo_id: RepositoryId,
    pub version: SnapshotVersion,
    pub action: crate::git::ref_operations::RefAction,
}
pub struct StashDialog {
    pub repo_id: RepositoryId,
    pub version: SnapshotVersion,
    pub action: crate::git::stash::StashAction,
}
pub struct AdvancedDialog {
    pub repo_id: RepositoryId,
    pub version: SnapshotVersion,
    pub action: crate::git::advanced::AdvancedAction,
}

impl Controller {
    pub fn new(wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self::with_store(wake, PreferencesStore::system())
    }

    pub fn with_store(
        wake: Arc<dyn Fn() + Send + Sync>,
        pref_store: Option<PreferencesStore>,
    ) -> Self {
        let (preferences, error) = pref_store
            .as_ref()
            .map(PreferencesStore::load)
            .unwrap_or_default();
        let (preferences_tx, preferences_thread) = pref_store
            .map(|store| {
                let (tx, rx) = crossbeam_channel::unbounded::<PreferencesDocument>();
                let thread = std::thread::spawn(move || {
                    while let Ok(mut doc) = rx.recv() {
                        std::thread::sleep(Duration::from_millis(150));
                        while let Ok(latest) = rx.try_recv() {
                            doc = latest;
                        }
                        if let Err(error) = store.save(&doc) {
                            eprintln!("Preferences save failed: {error}");
                        }
                    }
                });
                (Some(tx), Some(thread))
            })
            .unwrap_or_default();
        let (output_tx, output_rx) = bounded(1024);
        let (watch_tx, watch_rx) = bounded(1);
        let (credential_tx, credential_rx) = bounded(4);
        let mut this = Self {
            preferences,
            snapshot: None,
            active: None,
            selected_file: None,
            selected_rows: Vec::new(),
            file_search: String::new(),
            diff: None,
            diff_error: None,
            diff_loading: false,
            comparison: Comparison::IndexToWorktree,
            split_diff: false,
            pending_discard: None,
            file_picker: None,
            remote_dialog: None,
            ref_dialog: None,
            stash_dialog: None,
            advanced_dialog: None,
            conflict_snapshot: None,
            conflict_path: None,
            conflict_revision: 0,
            credential_prompt: None,
            credential_input: String::new(),
            credential_rx,
            credential_tx,
            rows_cache: None,
            latest_diff: RequestId(0),
            diff_cancellation: None,
            selected_commit: None,
            loading: false,
            error,
            executable: None,
            output: Arc::new(std::sync::Mutex::new(OutputLog::default())),
            log_open: false,
            log_snapshot: None,
            log_revision: 0,
            log_file_filter: None,
            store: RepositoryStore::default(),
            worker: None,
            output_rx,
            output_tx,
            wake,
            preferences_tx,
            preferences_thread,
            sequence: 0,
            latest: RequestId(0),
            current_read: None,
            current_request: None,
            output_active_only: false,
            watch: None,
            watch_rx,
            watch_tx,
            refresh_at: None,
        };
        this.set_git(this.preferences.git_executable.clone());
        if let Some(id) = this.preferences.last_active_repository_id.clone() {
            this.select_repository(&id);
        }
        this
    }

    pub fn set_git(&mut self, path: Option<PathBuf>) {
        match GitExecutable::discover(path.as_deref()) {
            Ok(git) => {
                self.worker = Some(Worker::start(
                    GitRunner::new(git.clone(), self.output_tx.clone()).with_credentials(
                        crate::platform::credentials::CredentialBroker::new(
                            self.credential_tx.clone(),
                            self.wake.clone(),
                        ),
                    ),
                    self.wake.clone(),
                ));
                self.executable = Some(git);
                self.preferences.git_executable = path;
                self.error = None;
                self.save_preferences();
            }
            Err(error) => {
                self.error = Some(error.to_string());
                self.worker = None;
                self.executable = None;
            }
        }
    }

    pub fn save_preferences(&self) {
        if let Some(tx) = &self.preferences_tx {
            let _ = tx.send(self.preferences.clone());
        }
    }
    pub fn history_runner(&self) -> Option<GitRunner> {
        self.executable
            .clone()
            .map(|git| GitRunner::new(git, self.output_tx.clone()))
    }

    pub fn open_conflict(&mut self, path: RepoPath) {
        if self.loading || self.conflict_snapshot.is_some() {
            return;
        }
        if let Some(snapshot) = self.snapshot.as_ref()
            && snapshot
                .files
                .iter()
                .any(|f| f.path == path && f.index == crate::domain::files::FileState::Conflict)
        {
            self.conflict_snapshot = Some(snapshot.clone());
            self.conflict_path = Some(path);
            self.conflict_revision += 1;
        }
    }
    pub fn submit(&mut self, query: Query) {
        let mutation_repo = match &query {
            Query::FileAction { repo, .. }
            | Query::Patch { repo, .. }
            | Query::Commit { repo, .. }
            | Query::Remote { repo, .. }
            | Query::Ref { repo, .. }
            | Query::Stash { repo, .. }
            | Query::Advanced { repo, .. } => Some(&repo.id),
            _ => None,
        };
        if mutation_repo.is_some()
            && self.conflict_snapshot.as_ref().map(|s| &s.repo.id) == mutation_repo
        {
            self.error = Some("Close the conflict editor before another Git mutation".into());
            return;
        }
        let Some(worker) = &self.worker else {
            self.error = Some("Choose a supported Git executable first".into());
            return;
        };
        let is_read = matches!(&query, Query::Refresh(_));
        let cancellation = CancellationToken::default();
        self.sequence += 1;
        let id = RequestId(self.sequence);
        match worker.requests.try_send(Request {
            id,
            version: SnapshotVersion(self.sequence),
            query,
            cancellation: cancellation.clone(),
        }) {
            Ok(()) => {
                if let Some(token) = self.current_read.take() {
                    token.cancel();
                }
                if is_read {
                    self.current_read = Some(cancellation.clone());
                }
                self.current_request = Some(cancellation);
                self.latest = id;
                self.loading = true;
                self.error = None;
            }
            Err(_) => {
                self.error = Some("Git worker queue is busy. Try again.".into());
            }
        }
    }

    pub fn select_repository(&mut self, id: &RepositoryId) {
        let Some(repo) = self
            .preferences
            .repositories
            .iter()
            .find(|repo| &repo.id == id)
            .cloned()
        else {
            return;
        };
        let changed = self.active.as_ref() != Some(id);
        self.active = Some(id.clone());
        self.preferences.last_active_repository_id = Some(id.clone());
        self.snapshot = self.store.get(id);
        if changed {
            self.selected_file = None;
            self.selected_rows.clear();
            self.diff = None;
            self.diff_error = None;
            self.cancel_diff();
            self.selected_commit = None;
            self.watch = None;
        }
        self.save_preferences();
        self.submit(Query::Refresh(repo));
    }

    pub fn remove_repository(&mut self, id: &RepositoryId) {
        self.preferences.repositories.retain(|repo| &repo.id != id);
        self.store.remove(id);
        if self.active.as_ref() == Some(id) {
            self.active = None;
            self.snapshot = None;
            self.selected_file = None;
            self.selected_rows.clear();
            self.diff = None;
            self.cancel_diff();
            self.watch = None;
            self.preferences.last_active_repository_id = None;
            self.sequence += 1;
            self.latest = RequestId(self.sequence);
            self.loading = false;
        }
        self.save_preferences();
    }

    pub fn cancel_current(&mut self) {
        if let Some(token) = &self.current_request {
            token.cancel();
        }
    }
    pub fn refresh(&mut self) {
        if self.loading {
            self.refresh_at = Some(Instant::now() + Duration::from_millis(300));
            return;
        }
        if let Some(repo) = self
            .active
            .as_ref()
            .and_then(|id| {
                self.preferences
                    .repositories
                    .iter()
                    .find(|repo| &repo.id == id)
            })
            .cloned()
        {
            self.submit(Query::Refresh(repo));
        }
    }

    pub fn poll(&mut self) {
        if self.credential_prompt.is_none()
            && let Ok(prompt) = self.credential_rx.try_recv()
        {
            self.credential_input.clear();
            self.credential_prompt = Some(prompt);
        }
        let results: Vec<_> = self
            .worker
            .as_ref()
            .map(|worker| worker.results.try_iter().collect())
            .unwrap_or_default();
        for result in results {
            if let Some((id, message)) = &result.committed_draft {
                let key = id.0.display().to_string();
                if self.preferences.commit_drafts.get(&key) == Some(message) {
                    self.preferences.commit_drafts.remove(&key);
                    self.preferences.draft_modified_at.remove(&key);
                    self.save_preferences();
                }
            }
            if result.is_diff {
                if result.id == self.latest_diff {
                    self.diff_loading = false;
                    match result.result {
                        Ok(QueryPayload::Diff(doc))
                            if self.active.as_ref() == Some(&doc.key.repo_id)
                                && self.selected_file.as_ref() == Some(&doc.key.path) =>
                        {
                            self.diff = Some(*doc);
                            self.diff_error = None;
                        }
                        Err(error) => {
                            self.diff_error = Some(error.to_string());
                        }
                        _ => {}
                    }
                }
                continue;
            }
            let current = result.id == self.latest;
            if let Ok(QueryPayload::Snapshot {
                snapshot,
                mutation_error,
            }) = result.result.as_ref()
                && (current
                    || result.add_to_list
                    || self
                        .preferences
                        .repositories
                        .iter()
                        .any(|repo| repo.id == snapshot.repo.id))
            {
                let snapshot = self.store.insert(snapshot.as_ref().clone());
                let id = snapshot.repo.id.clone();
                if let Some(repo) = self
                    .preferences
                    .repositories
                    .iter_mut()
                    .find(|repo| repo.id == id)
                {
                    *repo = snapshot.repo.clone();
                } else {
                    self.preferences.repositories.push(snapshot.repo.clone());
                }
                if !current {
                    self.save_preferences();
                    continue;
                }
                if self.active.as_ref() != Some(&id) {
                    self.selected_file = None;
                    self.selected_rows.clear();
                    self.diff = None;
                    self.cancel_diff();
                    self.selected_commit = None;
                    self.watch = None;
                }
                self.active = Some(id.clone());
                self.preferences.last_active_repository_id = Some(id);
                if self
                    .selected_file
                    .as_ref()
                    .is_some_and(|path| !snapshot.catalog.contains(path))
                {
                    self.selected_file = None;
                }
                if self.watch.is_none() {
                    self.watch = watcher::watch_with_wake(
                        &snapshot.repo.worktree_path,
                        &snapshot.repo.git_dir,
                        &snapshot.repo.common_git_dir,
                        self.watch_tx.clone(),
                        self.wake.clone(),
                    )
                    .ok();
                }
                self.snapshot = Some(snapshot);
                self.selected_rows.retain(|row| {
                    self.snapshot
                        .as_ref()
                        .is_some_and(|s| s.catalog.contains(&row.identity.path))
                });
                if self.selected_file.is_some() {
                    self.request_diff();
                } else {
                    self.diff = None;
                }
                if let Some(error) = mutation_error {
                    self.error = Some(error.to_string());
                }
                self.save_preferences();
            }
            if current {
                self.loading = false;
                if let Err(error) = result.result {
                    if let Some(id) = &self.active
                        && let Some(repo) = self
                            .preferences
                            .repositories
                            .iter_mut()
                            .find(|repo| &repo.id == id)
                        && matches!(error, crate::domain::errors::GitError::InvalidRepo(_))
                    {
                        repo.availability =
                            crate::domain::repository::RepositoryAvailability::Unavailable;
                        self.watch = None;
                        self.save_preferences();
                    }
                    self.error = Some(error.to_string());
                }
            }
        }
        if let Ok(mut output) = self.output.lock() {
            for event in self.output_rx.try_iter() {
                output.push(event);
            }
        }
        if self.watch_rx.try_recv().is_ok() {
            self.refresh_at = Some(Instant::now() + Duration::from_millis(300));
        }
        if self.refresh_at.is_some_and(|at| at <= Instant::now()) && !self.loading {
            self.refresh_at = None;
            self.refresh();
        }
    }

    pub fn repaint_delay(&self) -> Option<Duration> {
        if self.loading || self.diff_loading {
            return Some(Duration::from_millis(60));
        }
        self.refresh_at
            .map(|at| at.saturating_duration_since(Instant::now()))
    }

    pub fn file_rows(&mut self) -> Option<Arc<crate::app::files_view::FileRows>> {
        let snapshot = self.snapshot.as_ref()?;
        let prefs = &self.preferences.main_table;
        if let Some((id, version, query, previous, rows)) = &self.rows_cache
            && id == &snapshot.repo.id
            && *version == snapshot.version
            && query == &self.file_search
            && previous == prefs
        {
            return Some(rows.clone());
        }
        let rows = Arc::new(crate::app::files_view::build_rows(
            snapshot,
            &self.file_search,
            prefs,
        ));
        self.rows_cache = Some((
            snapshot.repo.id.clone(),
            snapshot.version,
            self.file_search.clone(),
            prefs.clone(),
            rows.clone(),
        ));
        Some(rows)
    }
    pub fn select_file_row(&mut self, row: FileRowId, multi: bool) {
        if !multi {
            self.selected_rows.clear();
        }
        if let Some(index) = self.selected_rows.iter().position(|r| r == &row) {
            if multi {
                self.selected_rows.remove(index);
            }
        } else {
            self.selected_rows.push(row.clone());
        }
        self.selected_file = Some(row.identity.path.clone());
        self.comparison = match row.group {
            FileGroup::Staged => Comparison::HeadToIndex,
            _ => Comparison::IndexToWorktree,
        };
        if row.group == FileGroup::Combined
            && self.snapshot.as_ref().is_some_and(|s| {
                s.files
                    .iter()
                    .any(|f| f.path == row.identity.path && f.staged() && !f.unstaged())
            })
        {
            self.comparison = Comparison::HeadToIndex;
        }
        self.request_diff();
    }
    fn cancel_diff(&mut self) {
        if let Some(token) = self.diff_cancellation.take() {
            token.cancel();
        }
        self.diff_loading = false;
    }
    pub fn request_diff(&mut self) {
        self.cancel_diff();
        self.diff = None;
        self.diff_error = None;
        let (Some(worker), Some(snapshot), Some(path)) =
            (&self.worker, &self.snapshot, &self.selected_file)
        else {
            return;
        };
        let path = path.clone();
        self.sequence += 1;
        let id = RequestId(self.sequence);
        let cancellation = CancellationToken::default();
        if worker
            .requests
            .try_send(Request {
                id,
                version: snapshot.version,
                query: Query::Diff {
                    repo: snapshot.repo.clone(),
                    path,
                    comparison: self.comparison.clone(),
                    version: snapshot.version,
                },
                cancellation: cancellation.clone(),
            })
            .is_ok()
        {
            self.latest_diff = id;
            self.diff_cancellation = Some(cancellation);
            self.diff_loading = true;
        } else {
            self.diff_error = Some("Git queue is busy".into());
        }
    }
    pub fn applicable_files(&self, action: FileAction) -> Vec<FileEntry> {
        let Some(snapshot) = self.snapshot.as_ref() else {
            return Vec::new();
        };
        self.selected_rows
            .iter()
            .filter(|r| r.identity.repo_id == snapshot.repo.id)
            .filter(|r| match action {
                FileAction::Stage | FileAction::Discard | FileAction::DeleteUntracked => {
                    r.group != FileGroup::Staged
                }
                FileAction::Unstage => r.group != FileGroup::Unstaged,
                FileAction::DiscardAll => true,
            })
            .filter_map(|r| snapshot.files.iter().find(|f| f.path == r.identity.path))
            .filter(|f| match action {
                FileAction::Stage => {
                    f.unstaged() && f.index != crate::domain::files::FileState::Conflict
                }
                FileAction::Unstage => f.staged(),
                FileAction::Discard => {
                    f.tracked
                        && f.unstaged()
                        && f.index != crate::domain::files::FileState::Conflict
                }
                FileAction::DeleteUntracked => !f.tracked,
                FileAction::DiscardAll => {
                    f.tracked
                        && f.index != crate::domain::files::FileState::Conflict
                        && (f.staged() || f.unstaged())
                }
            })
            .cloned()
            .collect()
    }
    pub fn file_action(&mut self, action: FileAction) {
        if self.loading {
            return;
        }
        let entries = self.applicable_files(action);
        let Some(snapshot) = self.snapshot.clone() else {
            return;
        };
        if entries.is_empty() {
            let entries = self
                .eligible_files(action)
                .into_iter()
                .map(|file| (file, false))
                .collect::<Vec<_>>();
            if entries.is_empty() {
                self.error = Some("No applicable files".into());
                return;
            }
            self.file_picker = Some(FilePicker {
                action,
                repo_id: snapshot.repo.id.clone(),
                version: snapshot.version,
                entries,
            });
            return;
        }
        self.execute_file_selection(snapshot, entries, action);
    }
    pub fn eligible_files(&self, action: FileAction) -> Vec<FileEntry> {
        self.snapshot
            .as_ref()
            .map(|s| {
                s.files
                    .iter()
                    .filter(|f| match action {
                        FileAction::Stage => {
                            f.unstaged() && f.index != crate::domain::files::FileState::Conflict
                        }
                        FileAction::Unstage => f.staged(),
                        FileAction::Discard => {
                            f.tracked
                                && f.unstaged()
                                && f.index != crate::domain::files::FileState::Conflict
                        }
                        FileAction::DeleteUntracked => !f.tracked,
                        FileAction::DiscardAll => {
                            f.tracked
                                && f.index != crate::domain::files::FileState::Conflict
                                && (f.staged() || f.unstaged())
                        }
                    })
                    .cloned()
                    .collect()
            })
            .unwrap_or_default()
    }
    pub fn accept_file_picker(&mut self) {
        let (Some(picker), Some(snapshot)) = (self.file_picker.take(), self.snapshot.clone())
        else {
            return;
        };
        if picker.repo_id != snapshot.repo.id || picker.version != snapshot.version {
            self.error = Some("Selection changed; open the file picker again".into());
            return;
        }
        let entries = picker
            .entries
            .into_iter()
            .filter_map(|(entry, selected)| selected.then_some(entry))
            .collect::<Vec<_>>();
        if !entries.is_empty() {
            self.execute_file_selection(snapshot, entries, picker.action);
        }
    }
    fn execute_file_selection(
        &mut self,
        snapshot: Arc<RepositorySnapshot>,
        entries: Vec<FileEntry>,
        action: FileAction,
    ) {
        if matches!(
            action,
            FileAction::Discard | FileAction::DiscardAll | FileAction::DeleteUntracked
        ) {
            self.pending_discard = Some(PendingDiscard::Files {
                repo_id: snapshot.repo.id.clone(),
                version: snapshot.version,
                entries,
                action,
            });
        } else {
            self.submit(Query::FileAction {
                repo: snapshot.repo.clone(),
                entries,
                action,
            });
        }
    }
    pub fn patch_action(&mut self, hunk_id: usize, action: PatchAction) {
        if self.loading {
            return;
        }
        let (Some(snapshot), Some(diff)) = (self.snapshot.clone(), self.diff.as_ref()) else {
            return;
        };
        if diff.unsupported.is_some() {
            return;
        }
        let intent = PatchIntent {
            key: diff.key.clone(),
            hunk_id,
            action,
        };
        if action == PatchAction::Discard {
            self.pending_discard = Some(PendingDiscard::Hunk(intent));
        } else {
            self.submit(Query::Patch {
                repo: snapshot.repo.clone(),
                intent,
            });
        }
    }
    pub fn confirm_discard(&mut self) {
        let (Some(intent), Some(snapshot)) = (self.pending_discard.take(), self.snapshot.clone())
        else {
            return;
        };
        match intent {
            PendingDiscard::Files {
                repo_id,
                version,
                entries,
                action,
            } if repo_id == snapshot.repo.id && version == snapshot.version => {
                self.submit(Query::FileAction {
                    repo: snapshot.repo.clone(),
                    entries,
                    action,
                })
            }
            PendingDiscard::Hunk(intent)
                if intent.key.repo_id == snapshot.repo.id
                    && intent.key.source_revision == snapshot.version =>
            {
                self.submit(Query::Patch {
                    repo: snapshot.repo.clone(),
                    intent,
                })
            }
            _ => self.error = Some("Selection changed; review the discard again".into()),
        }
    }

    pub fn commit_message(&self) -> String {
        self.snapshot
            .as_ref()
            .and_then(|s| {
                self.preferences
                    .commit_drafts
                    .get(&s.repo.id.0.display().to_string())
            })
            .cloned()
            .unwrap_or_default()
    }
    pub fn can_commit(&self) -> bool {
        !self.loading
            && self.snapshot.as_ref().is_some_and(|s| {
                s.files.iter().any(|f| f.staged())
                    && !s
                        .files
                        .iter()
                        .any(|f| f.index == crate::domain::files::FileState::Conflict)
            })
            && !self.commit_message().trim().is_empty()
    }
    pub fn commit(&mut self) {
        if !self.can_commit() {
            self.error = Some("Stage changes and enter a commit message first".into());
            return;
        }
        if let Some(snapshot) = self.snapshot.clone() {
            self.submit(Query::Commit {
                repo: snapshot.repo.clone(),
                message: self.commit_message(),
                push: None,
            });
        }
    }
    pub fn begin_remote(&mut self, mode: RemoteMode) {
        if self.loading {
            return;
        }
        let Some(snapshot) = self.snapshot.as_ref() else {
            return;
        };
        if snapshot.remotes.is_empty() {
            self.error = Some("No remote configured in this repository".into());
            return;
        }
        if mode == RemoteMode::CommitAndPush && !self.can_commit() {
            self.error = Some("Stage changes and enter a commit message first".into());
            return;
        }
        let upstream = snapshot.upstream.as_deref().and_then(|name| {
            snapshot
                .remotes
                .iter()
                .filter_map(|remote| {
                    name.strip_prefix(&(remote.clone() + "/"))
                        .map(|branch| (remote.clone(), branch.to_owned()))
                })
                .max_by_key(|(remote, _)| remote.len())
        });
        let configured = upstream.is_some();
        let (remote, branch) = upstream.unwrap_or_else(|| {
            (
                snapshot
                    .repo
                    .preferred_remote
                    .clone()
                    .filter(|r| snapshot.remotes.contains(r))
                    .unwrap_or_else(|| snapshot.remotes[0].clone()),
                snapshot.head.label().into(),
            )
        });
        self.remote_dialog = Some(RemoteDialog {
            repo_id: snapshot.repo.id.clone(),
            version: snapshot.version,
            mode,
            remote,
            branch,
            set_upstream: !configured,
            strategy: snapshot.repo.pull_strategy,
        });
    }
    pub fn fetch_all(&mut self) {
        if !self.loading
            && let Some(snapshot) = self.snapshot.clone()
        {
            self.submit(Query::Remote {
                repo: snapshot.repo.clone(),
                action: crate::git::remote::RemoteAction::FetchAll,
            });
        }
    }
    pub fn answer_credential(&mut self, submit: bool) {
        if let Some(prompt) = self.credential_prompt.take() {
            let answer = if submit {
                Some(std::mem::take(&mut self.credential_input))
            } else {
                self.credential_input.clear();
                None
            };
            let _ = prompt.reply.try_send(answer);
        }
    }
    pub fn confirm_remote(&mut self) {
        let (Some(dialog), Some(snapshot)) = (self.remote_dialog.take(), self.snapshot.clone())
        else {
            return;
        };
        if dialog.repo_id != snapshot.repo.id || dialog.version != snapshot.version {
            self.error = Some("Repository changed; choose the remote again".into());
            return;
        }
        use crate::git::remote::RemoteAction;
        let action = match dialog.mode {
            RemoteMode::Fetch => RemoteAction::Fetch {
                remote: dialog.remote,
            },
            RemoteMode::Pull => RemoteAction::Pull {
                remote: dialog.remote,
                branch: dialog.branch,
                strategy: dialog.strategy,
            },
            RemoteMode::Push | RemoteMode::CommitAndPush => RemoteAction::Push {
                remote: dialog.remote,
                branch: dialog.branch,
                set_upstream: dialog.set_upstream,
            },
        };
        if dialog.mode == RemoteMode::CommitAndPush {
            if self.can_commit() {
                self.submit(Query::Commit {
                    repo: snapshot.repo.clone(),
                    message: self.commit_message(),
                    push: Some(action),
                });
            }
        } else {
            self.submit(Query::Remote {
                repo: snapshot.repo.clone(),
                action,
            });
        }
    }
    pub fn begin_ref(&mut self, action: crate::git::ref_operations::RefAction) {
        if !self.loading
            && let Some(snapshot) = self.snapshot.as_ref()
        {
            self.ref_dialog = Some(RefDialog {
                repo_id: snapshot.repo.id.clone(),
                version: snapshot.version,
                action,
            });
        }
    }
    pub fn confirm_ref(&mut self) {
        let (Some(dialog), Some(snapshot)) = (self.ref_dialog.take(), self.snapshot.clone()) else {
            return;
        };
        if dialog.repo_id != snapshot.repo.id || dialog.version != snapshot.version {
            self.error = Some("Repository changed; choose the ref again".into());
            return;
        }
        self.submit(Query::Ref {
            repo: snapshot.repo.clone(),
            action: dialog.action,
        });
    }
    pub fn begin_stash(&mut self, action: crate::git::stash::StashAction) {
        if !self.loading
            && let Some(s) = self.snapshot.as_ref()
        {
            self.stash_dialog = Some(StashDialog {
                repo_id: s.repo.id.clone(),
                version: s.version,
                action,
            });
        }
    }
    pub fn confirm_stash(&mut self) {
        let (Some(dialog), Some(s)) = (self.stash_dialog.take(), self.snapshot.clone()) else {
            return;
        };
        if dialog.repo_id == s.repo.id && dialog.version == s.version {
            self.submit(Query::Stash {
                repo: s.repo.clone(),
                action: dialog.action,
            });
        } else {
            self.error = Some("Repository changed; review stash action again".into());
        }
    }
    pub fn begin_advanced(&mut self, action: crate::git::advanced::AdvancedAction) {
        if !self.loading
            && let Some(s) = self.snapshot.as_ref()
        {
            self.advanced_dialog = Some(AdvancedDialog {
                repo_id: s.repo.id.clone(),
                version: s.version,
                action,
            });
        }
    }
    pub fn confirm_advanced(&mut self) {
        let (Some(dialog), Some(s)) = (self.advanced_dialog.take(), self.snapshot.clone()) else {
            return;
        };
        if dialog.repo_id == s.repo.id && dialog.version == s.version {
            self.submit(Query::Advanced {
                repo: s.repo.clone(),
                action: dialog.action,
            });
        } else {
            self.error = Some("Repository changed; review operation again".into());
        }
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        self.save_preferences();
        self.preferences_tx.take();
        if let Some(thread) = self.preferences_thread.take() {
            let _ = thread.join();
        }
    }
}
