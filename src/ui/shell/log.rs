use crate::{
    domain::{
        diff::{Comparison, DiffDocument, LineKind},
        files::{FileState, HistoricalFile},
        history::CommitRecord,
        ids::{ObjectId, RepoPath},
        repository::{Head, RepositorySnapshot},
    },
    git::{
        diff::read_diff,
        historical_files,
        history::read_history,
        runner::{CancellationToken, GitRunner},
    },
    history_graph::lanes::{LaneBuilder, LaneRow},
    ui::docking::{ModuleId, default_log_layout},
};
use crossbeam_channel::{Receiver, Sender, bounded};
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Ui, Vec2};
use egui_dock::{DockArea, DockState, TabViewer};
use std::{collections::HashSet, sync::Arc, time::Duration};

enum LogQuery {
    History {
        roots: Vec<ObjectId>,
        path: Option<RepoPath>,
        offset: usize,
    },
    Files {
        commit: ObjectId,
        parent: Option<ObjectId>,
    },
    Diff {
        path: RepoPath,
        commit: ObjectId,
        parent: Option<ObjectId>,
    },
}
enum LogResult {
    History(Vec<CommitRecord>),
    Files(Vec<HistoricalFile>, Vec<RepoPath>),
    Diff(Box<DiffDocument>),
}
struct Job {
    generation: u64,
    query: LogQuery,
    cancel: CancellationToken,
}
struct Event {
    generation: u64,
    result: Result<LogResult, crate::domain::errors::GitError>,
}

pub struct LogView {
    pub snapshot: Arc<RepositorySnapshot>,
    pub layout: DockState<ModuleId>,
    state: LogState,
    pub(crate) output: Option<Arc<std::sync::Mutex<crate::app::output::OutputLog>>>,
}
struct LogState {
    snapshot: Arc<RepositorySnapshot>,
    selected: Option<ObjectId>,
    parent: Option<ObjectId>,
    commits: Vec<CommitRecord>,
    lanes: Vec<LaneRow>,
    builder: LaneBuilder,
    roots: HashSet<ObjectId>,
    file_filter: Option<RepoPath>,
    files: Vec<HistoricalFile>,
    catalog: Vec<RepoPath>,
    file_query: String,
    selected_path: Option<RepoPath>,
    diff: Option<Box<DiffDocument>>,
    error: Option<String>,
    tx: Option<Sender<Job>>,
    rx: Receiver<Event>,
    generation: u64,
    history_id: u64,
    files_id: u64,
    diff_id: u64,
    history_cancel: CancellationToken,
    files_cancel: CancellationToken,
    diff_cancel: CancellationToken,
    loading_history: bool,
    loading_files: bool,
    loading_diff: bool,
    complete: bool,
}
impl LogView {
    pub fn new(
        snapshot: Arc<RepositorySnapshot>,
        layout: Option<DockState<ModuleId>>,
        selected: Option<ObjectId>,
        runner: Option<GitRunner>,
        file_filter: Option<RepoPath>,
    ) -> Self {
        let (tx, input) = bounded::<Job>(12);
        let (output, rx) = bounded::<Event>(12);
        let has_runner = runner.is_some();
        if let Some(runner) = runner {
            let repo = snapshot.repo.clone();
            let version = snapshot.version;
            std::thread::spawn(move || {
                while let Ok(job) = input.recv() {
                    let runner = runner.with_cancellation(job.cancel);
                    let result = match job.query {
                        LogQuery::History {
                            roots,
                            path,
                            offset,
                        } => read_history(&runner, &repo, &roots, path.as_ref(), 200, offset)
                            .map(LogResult::History),
                        LogQuery::Files { commit, parent } => historical_files::changed_files(
                            &runner,
                            &repo,
                            &commit,
                            parent.as_ref(),
                        )
                        .and_then(|files| {
                            historical_files::catalog(&runner, &repo, &commit)
                                .map(|catalog| LogResult::Files(files, catalog))
                        }),
                        LogQuery::Diff {
                            path,
                            commit,
                            parent,
                        } => read_diff(
                            &runner,
                            &repo,
                            &path,
                            Comparison::ParentToCommit { parent, commit },
                            version,
                        )
                        .map(|d| LogResult::Diff(Box::new(d))),
                    };
                    if output
                        .send(Event {
                            generation: job.generation,
                            result,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            });
        }
        let head = match &snapshot.head {
            Head::Branch { oid, .. } | Head::Detached(oid) => Some(oid.clone()),
            Head::Unborn(_) => None,
        };
        let roots = head.into_iter().collect();
        let selected = selected.or_else(|| snapshot.journal.first().map(|c| c.oid.clone()));
        let mut builder = LaneBuilder::default();
        let commits = snapshot.journal.clone();
        let lanes = builder.append(&commits);
        let parent = selected
            .as_ref()
            .and_then(|oid| commits.iter().find(|c| &c.oid == oid))
            .and_then(|c| c.parents.first().cloned());
        let mut state = LogState {
            snapshot: snapshot.clone(),
            selected,
            parent,
            commits,
            lanes,
            builder,
            roots,
            file_filter,
            files: Vec::new(),
            catalog: Vec::new(),
            file_query: String::new(),
            selected_path: None,
            diff: None,
            error: None,
            tx: has_runner.then_some(tx),
            rx,
            generation: 0,
            history_id: 0,
            files_id: 0,
            diff_id: 0,
            history_cancel: CancellationToken::default(),
            files_cancel: CancellationToken::default(),
            diff_cancel: CancellationToken::default(),
            loading_history: false,
            loading_files: false,
            loading_diff: false,
            complete: false,
        };
        if state.file_filter.is_some() {
            state.load_history(true);
        } else {
            state.load_files();
        }
        Self {
            snapshot,
            layout: layout.unwrap_or_else(default_log_layout),
            state,
            output: None,
        }
    }
    pub(crate) fn show_module(&mut self, ui: &mut Ui, module: &mut ModuleId) {
        self.state.poll();
        LogTabs {
            state: &mut self.state,
            output: self.output.as_ref(),
        }
        .ui(ui, module);
        if self.state.loading_history || self.state.loading_files || self.state.loading_diff {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
        }
    }
    pub(crate) fn select_commit(&mut self, oid: ObjectId) {
        self.state.select(oid);
    }
    pub fn show(&mut self, ui: &mut Ui) {
        self.state.poll();
        ui.horizontal(|ui| {
            crate::ui::docking::module_menu(
                ui,
                &mut self.layout,
                &[
                    ModuleId::Graph,
                    ModuleId::CommitInfo,
                    ModuleId::Files,
                    ModuleId::Changes,
                    ModuleId::Output,
                ],
            );
            if ui.button("Reset layout").clicked() {
                self.layout = default_log_layout();
            }
            ui.strong(&self.snapshot.repo.display_name);
            ui.label(format!("/ {}", self.snapshot.head.label()));
            if let Some(path) = self.state.file_filter.as_ref() {
                ui.monospace(path.display().to_string());
                if ui.button("All files").clicked() {
                    self.state.file_filter = None;
                    self.state.load_history(true);
                }
            }
        });
        if let Some(error) = &self.state.error {
            ui.colored_label(Color32::LIGHT_RED, error);
        }
        ui.separator();
        DockArea::new(&mut self.layout).show_inside(
            ui,
            &mut LogTabs {
                state: &mut self.state,
                output: self.output.as_ref(),
            },
        );
        if self.state.loading_history || self.state.loading_files || self.state.loading_diff {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
        }
    }
}
impl LogState {
    fn send(&mut self, query: LogQuery, cancel: CancellationToken) -> u64 {
        self.generation += 1;
        let generation = self.generation;
        if self.tx.as_ref().is_none_or(|tx| {
            tx.try_send(Job {
                generation,
                query,
                cancel,
            })
            .is_err()
        }) {
            self.error = Some("History worker unavailable or busy".into());
            return 0;
        }
        generation
    }
    fn load_history(&mut self, reset: bool) {
        self.history_cancel.cancel();
        self.history_cancel = CancellationToken::default();
        if reset {
            self.commits.clear();
            self.lanes.clear();
            self.builder = LaneBuilder::default();
            self.complete = false;
        }
        if self.roots.is_empty() {
            self.complete = true;
            return;
        }
        let mut roots = self.roots.iter().cloned().collect::<Vec<_>>();
        roots.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        self.history_id = self.send(
            LogQuery::History {
                roots,
                path: self.file_filter.clone(),
                offset: self.commits.len(),
            },
            self.history_cancel.clone(),
        );
        self.loading_history = self.history_id != 0;
    }
    fn select(&mut self, oid: ObjectId) {
        self.selected = Some(oid.clone());
        self.parent = self
            .commits
            .iter()
            .find(|c| c.oid == oid)
            .and_then(|c| c.parents.first().cloned());
        self.load_files();
    }
    fn load_files(&mut self) {
        self.files_cancel.cancel();
        self.diff_cancel.cancel();
        self.files_cancel = CancellationToken::default();
        self.files.clear();
        self.catalog.clear();
        self.diff = None;
        self.selected_path = None;
        self.loading_diff = false;
        self.diff_id = 0;
        if let Some(commit) = self.selected.clone() {
            self.files_id = self.send(
                LogQuery::Files {
                    commit,
                    parent: self.parent.clone(),
                },
                self.files_cancel.clone(),
            );
            self.loading_files = self.files_id != 0;
        }
    }
    fn load_diff(&mut self, path: RepoPath) {
        self.diff_cancel.cancel();
        self.diff_cancel = CancellationToken::default();
        self.selected_path = Some(path.clone());
        self.diff = None;
        if let Some(commit) = self.selected.clone() {
            self.diff_id = self.send(
                LogQuery::Diff {
                    path,
                    commit,
                    parent: self.parent.clone(),
                },
                self.diff_cancel.clone(),
            );
            self.loading_diff = self.diff_id != 0;
        }
    }
    fn poll(&mut self) {
        let events = self.rx.try_iter().collect::<Vec<_>>();
        for event in events {
            if event.generation == self.history_id {
                self.loading_history = false;
                match event.result {
                    Ok(LogResult::History(mut commits)) => {
                        self.complete = commits.len() < 200;
                        let seen = self
                            .commits
                            .iter()
                            .map(|c| c.oid.clone())
                            .collect::<HashSet<_>>();
                        commits.retain(|c| !seen.contains(&c.oid));
                        self.lanes.extend(self.builder.append(&commits));
                        self.commits.extend(commits);
                        if self
                            .selected
                            .as_ref()
                            .is_none_or(|oid| !self.commits.iter().any(|c| &c.oid == oid))
                            && let Some(commit) = self.commits.first()
                        {
                            self.select(commit.oid.clone());
                        }
                    }
                    Err(error) => self.error = Some(error.to_string()),
                    _ => {}
                }
            } else if event.generation == self.files_id {
                self.loading_files = false;
                match event.result {
                    Ok(LogResult::Files(files, catalog)) => {
                        self.files = files;
                        self.catalog = catalog;
                    }
                    Err(error) => self.error = Some(error.to_string()),
                    _ => {}
                }
            } else if event.generation == self.diff_id {
                self.loading_diff = false;
                match event.result {
                    Ok(LogResult::Diff(doc)) => self.diff = Some(doc),
                    Err(error) => self.error = Some(error.to_string()),
                    _ => {}
                }
            }
        }
    }
}
impl Drop for LogState {
    fn drop(&mut self) {
        self.history_cancel.cancel();
        self.files_cancel.cancel();
        self.diff_cancel.cancel();
    }
}
struct LogTabs<'a> {
    state: &'a mut LogState,
    output: Option<&'a Arc<std::sync::Mutex<crate::app::output::OutputLog>>>,
}
impl TabViewer for LogTabs<'_> {
    type Tab = ModuleId;
    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        egui::Id::unique(("log", *tab))
    }
    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        tab.title().into()
    }
    fn ui(&mut self, ui: &mut Ui, tab: &mut ModuleId) {
        let state = &mut self.state;
        match tab {
            ModuleId::Graph => {
                let mut reload = false;
                let mut selection = None;
                ui.horizontal_top(|ui|{ui.vertical(|ui|{ui.set_width(150.0);ui.strong("Branches");egui::ScrollArea::vertical().id_salt("branches").show(ui,|ui|{for reference in state.snapshot.refs.iter().filter(|r|r.kind!=crate::domain::repository::RefKind::Tag){let pinned=matches!(&state.snapshot.head,Head::Branch{oid,..} | Head::Detached(oid) if oid==&reference.oid);let mut checked=state.roots.contains(&reference.oid);if ui.add_enabled(!pinned,egui::Checkbox::new(&mut checked,&reference.name)).changed(){if checked{state.roots.insert(reference.oid.clone());}else{state.roots.remove(&reference.oid);}reload=true;}}});});ui.separator();ui.vertical(|ui|{
                ui.horizontal(|ui|{ui.label(format!("{} commits",state.commits.len()));if state.loading_history{ui.spinner();}else if !state.complete&&ui.button("Load more").clicked(){state.load_history(false);}});
                egui::ScrollArea::both().id_salt("commit-graph").show_rows(ui,24.0,state.commits.len(),|ui,range|{for i in range{let commit=&state.commits[i];let row=&state.lanes[i];ui.horizontal(|ui|{draw_lane(ui,row);if ui.selectable_label(state.selected.as_ref()==Some(&commit.oid),format!("{}  {}",commit.oid.short(),commit.subject)).clicked(){selection=Some(commit.oid.clone());}ui.weak(&commit.author);for reference in state.snapshot.refs.iter().filter(|r|r.oid==commit.oid){ui.label(&reference.name);}});}});
            });});
                if reload {
                    state.load_history(true);
                }
                if let Some(oid) = selection {
                    state.select(oid);
                }
            }
            ModuleId::CommitInfo => {
                if let Some(commit) = state
                    .commits
                    .iter()
                    .find(|c| state.selected.as_ref() == Some(&c.oid))
                    .cloned()
                {
                    ui.monospace(commit.oid.as_str());
                    if ui.button("Copy hash").clicked() {
                        ui.ctx().copy_text(commit.oid.as_str().into());
                    }
                    ui.label(format!("By {} <{}>", commit.author, commit.email));
                    ui.label(&commit.date);
                    ui.separator();
                    ui.label(&commit.message);
                    let mut navigate = None;
                    let mut change_parent = false;
                    for parent in &commit.parents {
                        ui.horizontal(|ui| {
                            if ui
                                .radio_value(
                                    &mut state.parent,
                                    Some(parent.clone()),
                                    format!("Parent {}", parent.short()),
                                )
                                .changed()
                            {
                                change_parent = true;
                            }
                            if ui.link("Open").clicked() {
                                navigate = Some(parent.clone());
                            }
                        });
                    }
                    for child in state
                        .commits
                        .iter()
                        .filter(|c| c.parents.contains(&commit.oid))
                    {
                        if ui.link(format!("Child {}", child.oid.short())).clicked() {
                            navigate = Some(child.oid.clone());
                        }
                    }
                    if !state.complete {
                        ui.weak("Child links are limited to loaded history");
                    }
                    if change_parent {
                        state.load_files();
                    }
                    if let Some(oid) = navigate {
                        if state.commits.iter().any(|c| c.oid == oid) {
                            state.select(oid);
                        } else {
                            state.error = Some("Load more history to inspect this parent".into());
                        }
                    }
                } else {
                    ui.weak("Select a commit");
                }
            }
            ModuleId::Files => {
                ui.text_edit_singleline(&mut state.file_query);
                if state.loading_files {
                    ui.spinner();
                }
                let query = state.file_query.to_lowercase();
                let mut paths = state
                    .files
                    .iter()
                    .filter(|f| f.path.display().to_string().to_lowercase().contains(&query))
                    .map(|f| (f.path.clone(), f.status))
                    .collect::<Vec<_>>();
                if !query.is_empty() {
                    let changed = state.files.iter().map(|f| &f.path).collect::<HashSet<_>>();
                    paths.extend(
                        state
                            .catalog
                            .iter()
                            .filter(|p| {
                                !changed.contains(p)
                                    && p.display().to_string().to_lowercase().contains(&query)
                            })
                            .map(|p| (p.clone(), FileState::Clean)),
                    );
                }
                let mut selected = None;
                egui::ScrollArea::vertical().show_rows(ui, 24.0, paths.len(), |ui, range| {
                    for i in range {
                        let (path, status) = &paths[i];
                        if ui
                            .selectable_label(
                                state.selected_path.as_ref() == Some(path),
                                format!("{}  {}", status.label(), path.display()),
                            )
                            .clicked()
                        {
                            selected = Some(path.clone());
                        }
                    }
                });
                if let Some(path) = selected {
                    state.load_diff(path);
                }
            }
            ModuleId::Changes => {
                if state.loading_diff {
                    ui.spinner();
                } else if let Some(diff) = state.diff.as_ref() {
                    if let Some(reason) = &diff.unsupported {
                        ui.weak(reason);
                    }
                    let mut offsets = Vec::new();
                    let mut count = 0;
                    for h in &diff.hunks {
                        offsets.push(count);
                        count += h.lines.len() + 1;
                    }
                    egui::ScrollArea::both().show_rows(ui, 21.0, count, |ui, range| {
                        for index in range {
                            let i = offsets.partition_point(|start| *start <= index) - 1;
                            let offset = index - offsets[i];
                            let h = &diff.hunks[i];
                            if offset == 0 {
                                ui.strong(&h.header);
                            } else {
                                let line = &h.lines[offset - 1];
                                let color = match line.kind {
                                    LineKind::Added => Color32::LIGHT_GREEN,
                                    LineKind::Removed => Color32::LIGHT_RED,
                                    _ => ui.visuals().text_color(),
                                };
                                ui.label(egui::RichText::new(&line.text).monospace().color(color));
                            }
                        }
                    });
                } else {
                    ui.weak("Select a historical file");
                }
            }
            ModuleId::Output => {
                if let Some(output) = self.output
                    && let Ok(mut output) = output.lock()
                {
                    crate::ui::modules::output::show_log(
                        ui,
                        &mut output,
                        Some(&state.snapshot.repo.id),
                    );
                    ui.ctx().request_repaint_after(Duration::from_millis(250));
                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                }
            }
            _ => {}
        }
    }
}
fn draw_lane(ui: &mut Ui, row: &LaneRow) {
    let width = (row.before.len().max(row.after.len()).max(1) as f32 * 14.0 + 5.0).min(260.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 24.0), Sense::hover());
    let painter = ui.painter();
    let palette = [
        Color32::from_rgb(90, 180, 235),
        Color32::from_rgb(235, 163, 91),
        Color32::from_rgb(123, 209, 160),
        Color32::from_rgb(196, 143, 232),
    ];
    let point = |lane: usize, y: f32| Pos2::new(rect.left() + 8.0 + lane as f32 * 14.0, y);
    for (index, before) in row.before.iter().enumerate() {
        if before.is_some() {
            let end = if index == row.lane {
                rect.center().y
            } else {
                rect.bottom()
            };
            painter.line_segment(
                [point(index, rect.top()), point(index, end)],
                Stroke::new(1.5, palette[index % 4]),
            );
        }
    }
    for edge in &row.edges {
        painter.line_segment(
            [
                point(edge.from, rect.center().y),
                point(edge.to, rect.bottom()),
            ],
            Stroke::new(1.5, palette[edge.to % 4]),
        );
    }
    painter.circle_filled(point(row.lane, rect.center().y), 4.0, palette[row.lane % 4]);
}
