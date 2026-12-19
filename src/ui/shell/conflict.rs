use crate::{
    app::conflict_document::{Side, blocks, take_fragment},
    domain::{
        conflict::{ConflictSession, ConflictSource},
        files::FileState,
        ids::RepoPath,
        repository::RepositorySnapshot,
    },
    git::{
        conflict::{load, mark_resolved, save},
        runner::GitRunner,
    },
};
use crossbeam_channel::{Receiver, Sender, bounded};
use eframe::egui::{self, Ui};
use std::{sync::Arc, time::Duration};

enum Job {
    Load(RepoPath),
    Save(ConflictSession, Option<Vec<u8>>),
    Mark(ConflictSession, bool),
}
enum Event {
    Loaded(ConflictSession),
    Saved(ConflictSession),
    Marked(RepoPath),
    Error(String),
}
pub struct ConflictView {
    pub paths: Vec<RepoPath>,
    pub selected: RepoPath,
    session: Option<ConflictSession>,
    result: Option<Vec<u8>>,
    text: String,
    is_text: bool,
    dirty: bool,
    saved: bool,
    busy: bool,
    error: Option<String>,
    block_index: usize,
    allow_markers: bool,
    pending: Option<RepoPath>,
    tx: Sender<Job>,
    rx: Receiver<Event>,
    pub changed: bool,
    pub close_requested: bool,
}
impl ConflictView {
    pub fn new(snapshot: Arc<RepositorySnapshot>, selected: RepoPath, runner: GitRunner) -> Self {
        let paths = snapshot
            .files
            .iter()
            .filter(|f| f.index == FileState::Conflict)
            .map(|f| f.path.clone())
            .collect();
        let repo = snapshot.repo.clone();
        let (tx, input) = bounded::<Job>(4);
        let (output, rx) = bounded(4);
        std::thread::spawn(move || {
            while let Ok(job) = input.recv() {
                let result = match job {
                    Job::Load(path) => load(&runner, &repo, &path).map(Event::Loaded),
                    Job::Save(session, result) => {
                        save(&runner, &repo, &session, result.as_deref()).map(Event::Saved)
                    }
                    Job::Mark(session, allow) => mark_resolved(&runner, &repo, &session, allow)
                        .map(|_| Event::Marked(session.path)),
                };
                if output
                    .send(result.unwrap_or_else(|e| Event::Error(e.to_string())))
                    .is_err()
                {
                    break;
                }
            }
        });
        let mut view = Self {
            paths,
            selected: selected.clone(),
            session: None,
            result: None,
            text: String::new(),
            is_text: true,
            dirty: false,
            saved: false,
            busy: false,
            error: None,
            block_index: 0,
            allow_markers: false,
            pending: None,
            tx,
            rx,
            changed: false,
            close_requested: false,
        };
        view.load_path(selected);
        view
    }
    fn send(&mut self, job: Job) {
        if self.tx.try_send(job).is_ok() {
            self.busy = true;
            self.error = None;
        } else {
            self.error = Some("Conflict worker busy".into());
        }
    }
    fn load_path(&mut self, path: RepoPath) {
        self.selected = path.clone();
        self.session = None;
        self.saved = false;
        self.dirty = false;
        self.block_index = 0;
        self.send(Job::Load(path));
    }
    fn set_result(&mut self, result: Option<Vec<u8>>) {
        self.is_text = result
            .as_ref()
            .is_none_or(|b| !b.contains(&0) && std::str::from_utf8(b).is_ok());
        self.text = result
            .as_ref()
            .filter(|_| self.is_text)
            .map(|b| String::from_utf8_lossy(b).into())
            .unwrap_or_default();
        self.result = result;
    }
    fn poll(&mut self) {
        let events = self.rx.try_iter().collect::<Vec<_>>();
        for event in events {
            self.busy = false;
            match event {
                Event::Loaded(session) => {
                    self.set_result(session.result.clone());
                    self.session = Some(session);
                    self.dirty = false;
                    self.saved = false;
                }
                Event::Saved(session) => {
                    self.set_result(session.result.clone());
                    self.session = Some(session);
                    self.dirty = false;
                    self.saved = true;
                    self.changed = true;
                    if let Some(path) = self.pending.take() {
                        self.load_path(path);
                    }
                }
                Event::Marked(path) => {
                    self.paths.retain(|p| p != &path);
                    self.changed = true;
                    self.session = None;
                    self.saved = false;
                    self.dirty = false;
                    if let Some(next) = self.paths.first().cloned() {
                        self.load_path(next);
                    }
                }
                Event::Error(error) => self.error = Some(error),
            }
        }
    }
    fn choose(&mut self, side: Side) {
        if let Some(session) = &self.session {
            let result = match side {
                Side::Ours => &session.ours,
                Side::Theirs => &session.theirs,
            }
            .as_ref()
            .map(|s| s.bytes.clone());
            self.set_result(result);
            self.dirty = true;
            self.saved = false;
            self.block_index = 0;
        }
    }
    pub fn is_busy(&self) -> bool {
        self.busy
    }
    pub fn has_unsaved(&self) -> bool {
        self.dirty || self.busy
    }
    pub fn show(&mut self, ui: &mut Ui) {
        self.poll();
        if self.busy {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(50));
        }
        if let Some(error) = &self.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        let mut selected = None;
        ui.horizontal(|ui| {
            ui.strong(format!("{} unresolved file(s)", self.paths.len()));
            egui::ComboBox::from_id_salt("conflict-file")
                .selected_text(self.selected.display().to_string())
                .show_ui(ui, |ui| {
                    for path in &self.paths {
                        if ui
                            .selectable_label(path == &self.selected, path.display().to_string())
                            .clicked()
                        {
                            selected = Some(path.clone());
                        }
                    }
                });
        });
        if let Some(path) = selected
            && path != self.selected
            && !self.busy
        {
            if self.dirty {
                self.pending = Some(path);
            } else {
                self.load_path(path);
            }
        }
        if self.pending.is_some() && self.dirty {
            ui.horizontal(|ui| {
                ui.label("Unsaved Result");
                if ui.button("Save and switch").clicked()
                    && let Some(session) = self.session.clone()
                {
                    self.send(Job::Save(session, self.result.clone()));
                }
                if ui.button("Discard draft and switch").clicked()
                    && let Some(path) = self.pending.take()
                {
                    self.load_path(path);
                }
                if ui.button("Cancel switch").clicked() {
                    self.pending = None;
                }
            });
        }
        if self.session.is_none() {
            if self.paths.is_empty() {
                ui.label("All conflicts are resolved. Continue the Git operation in Main.");
            }
            return;
        };
        let mut take = None;
        let mut save = false;
        let mut mark = false;
        ui.horizontal(|ui| {
            if ui
                .add_enabled(!self.busy, egui::Button::new("Take Ours (whole file)"))
                .clicked()
            {
                take = Some(Side::Ours);
            }
            if ui
                .add_enabled(!self.busy, egui::Button::new("Take Theirs (whole file)"))
                .clicked()
            {
                take = Some(Side::Theirs);
            }
            if ui
                .add_enabled(!self.busy && self.dirty, egui::Button::new("Save Result"))
                .clicked()
            {
                save = true;
            }
            ui.checkbox(&mut self.allow_markers, "Allow remaining markers");
            if ui
                .add_enabled(
                    !self.busy && self.saved && !self.dirty,
                    egui::Button::new("Mark Resolved"),
                )
                .clicked()
            {
                mark = true;
            }
        });
        if save && let Some(session) = self.session.clone() {
            self.send(Job::Save(session, self.result.clone()));
        }
        if mark && let Some(session) = self.session.clone() {
            self.send(Job::Mark(session, self.allow_markers));
        }
        if let Some(side) = take {
            self.choose(side);
        }
        if self.is_text {
            let count = blocks(&self.text).len();
            ui.horizontal(|ui| {
                ui.label(format!("{count} conflict block(s)"));
                if count > 0 {
                    self.block_index = self.block_index.min(count - 1);
                    ui.add(egui::DragValue::new(&mut self.block_index).range(0..=count - 1));
                    for (label, side) in [
                        ("Take Ours block", Side::Ours),
                        ("Take Theirs block", Side::Theirs),
                    ] {
                        if ui
                            .add_enabled(!self.busy, egui::Button::new(label))
                            .clicked()
                            && let Some(text) = take_fragment(&self.text, self.block_index, side)
                        {
                            self.text = text;
                            self.result = Some(self.text.as_bytes().to_vec());
                            self.dirty = true;
                            self.saved = false;
                        }
                    }
                }
            });
        }
        ui.separator();
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let ours = source_text(session.ours.as_ref());
        let theirs = source_text(session.theirs.as_ref());
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.columns(3, |columns| {
                columns[0].heading("Ours · stage 2");
                columns[0].monospace(ours);
                columns[1].heading("Result");
                if self.is_text && self.result.is_some() {
                    if columns[1]
                        .add_enabled(
                            !self.busy,
                            egui::TextEdit::multiline(&mut self.text)
                                .font(egui::TextStyle::Monospace)
                                .desired_width(f32::INFINITY)
                                .desired_rows(25),
                        )
                        .changed()
                    {
                        self.result = Some(self.text.as_bytes().to_vec());
                        self.dirty = true;
                        self.saved = false;
                    }
                } else {
                    columns[1].weak(if self.result.is_none() {
                        "File will be deleted"
                    } else {
                        "Binary file — choose a whole side"
                    });
                }
                columns[2].heading("Theirs · stage 3");
                columns[2].monospace(theirs);
            });
        });
    }
}
fn source_text(source: Option<&ConflictSource>) -> String {
    match source {
        Some(source) if !source.bytes.contains(&0) => String::from_utf8_lossy(&source.bytes).into(),
        Some(_) => "Binary file".into(),
        None => "File absent on this side".into(),
    }
}
