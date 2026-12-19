use crate::{
    app::{controller::Controller, messages::Query},
    ui::{
        docking::{self, ModuleId},
        theme, toolbar,
    },
};
use eframe::egui;
use egui_dock::DockState;
use std::{
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

enum RepositoryDialog {
    Init,
    Clone,
}

fn show_mainline(ui: &mut egui::Ui, mainline: &mut Option<u32>) {
    let mut enabled = mainline.is_some();
    if ui
        .checkbox(&mut enabled, "Merge commit mainline parent")
        .changed()
    {
        *mainline = enabled.then_some(1);
    }
    if let Some(value) = mainline {
        ui.add(egui::DragValue::new(value).range(1..=64));
    }
}

pub struct MainWindow {
    controller: Controller,
    layout: DockState<ModuleId>,
    last_layout: String,
    toolbar_draft: Option<Vec<crate::persistence::model::ToolbarItem>>,
    log_closed: Arc<AtomicBool>,
    log_view: Option<Arc<Mutex<super::log::LogView>>>,
    log_revision: u64,
    main_history: Option<super::log::LogView>,
    main_history_selection: Option<crate::domain::ids::ObjectId>,
    last_log_layout: String,
    conflict_view: Option<Arc<Mutex<super::conflict::ConflictView>>>,
    conflict_revision: u64,
    conflict_closed: Arc<AtomicBool>,
    conflict_changed: Arc<AtomicBool>,
    dialog: Option<RepositoryDialog>,
    source: String,
    destination: String,
    branch: String,
    started: Instant,
    first_frame: bool,
    was_focused: bool,
}

impl MainWindow {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let started = Instant::now();
        let ctx = cc.egui_ctx.clone();
        let controller = Controller::new(Arc::new(move || ctx.request_repaint()));
        theme::configure(&cc.egui_ctx, controller.preferences.dark_theme);
        let layout = controller
            .preferences
            .main_layout
            .clone()
            .unwrap_or_else(docking::default_main_layout);
        let last_layout = serde_json::to_string(&layout).unwrap_or_default();
        Self {
            controller,
            layout,
            last_layout,
            toolbar_draft: None,
            log_closed: Arc::new(AtomicBool::new(false)),
            log_view: None,
            log_revision: 0,
            main_history: None,
            main_history_selection: None,
            last_log_layout: String::new(),
            conflict_view: None,
            conflict_revision: 0,
            conflict_closed: Arc::new(AtomicBool::new(false)),
            conflict_changed: Arc::new(AtomicBool::new(false)),
            dialog: None,
            source: String::new(),
            destination: String::new(),
            branch: "main".into(),
            started,
            first_frame: true,
            was_focused: false,
        }
    }

    fn menu(&mut self, ui: &mut egui::Ui) {
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("Repository", |ui| {
                if ui.button("Open…").clicked() {
                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                        self.controller.submit(Query::Open(path));
                    }
                    ui.close();
                }
                if ui.button("Initialize…").clicked() {
                    self.dialog = Some(RepositoryDialog::Init);
                    self.destination.clear();
                    ui.close();
                }
                if ui.button("Clone…").clicked() {
                    self.dialog = Some(RepositoryDialog::Clone);
                    self.source.clear();
                    self.destination.clear();
                    ui.close();
                }
            });
            ui.menu_button("Git", |ui| {
                use crate::git::advanced::{AdvancedAction, ResetMode};
                for (title, action) in [
                    (
                        "Merge…",
                        AdvancedAction::Merge {
                            target: String::new(),
                            ff_only: false,
                        },
                    ),
                    (
                        "Rebase…",
                        AdvancedAction::Rebase {
                            target: String::new(),
                        },
                    ),
                    (
                        "Cherry-pick…",
                        AdvancedAction::CherryPick {
                            targets: vec![String::new()],
                            mainline: None,
                        },
                    ),
                    (
                        "Revert commit…",
                        AdvancedAction::Revert {
                            target: String::new(),
                            mainline: None,
                        },
                    ),
                    (
                        "Reset…",
                        AdvancedAction::Reset {
                            target: String::new(),
                            mode: ResetMode::Mixed,
                        },
                    ),
                ] {
                    if ui.button(title).clicked() {
                        self.controller.begin_advanced(action);
                        ui.close();
                    }
                }
            });
            ui.menu_button("View", |ui| {
                if ui.button("Customize toolbar…").clicked() {
                    self.toolbar_draft = Some(self.controller.preferences.toolbar_layout.clone());
                    ui.close();
                }
                docking::module_menu(
                    ui,
                    &mut self.layout,
                    &[
                        ModuleId::Repositories,
                        ModuleId::Files,
                        ModuleId::Changes,
                        ModuleId::Journal,
                        ModuleId::Commit,
                        ModuleId::Output,
                        ModuleId::Graph,
                        ModuleId::CommitInfo,
                    ],
                );
                if ui.button("Reset layout").clicked() {
                    self.layout = docking::default_main_layout();
                    ui.close();
                }
                if ui
                    .button(if self.controller.preferences.dark_theme {
                        "Light theme"
                    } else {
                        "Dark theme"
                    })
                    .clicked()
                {
                    self.controller.preferences.dark_theme =
                        !self.controller.preferences.dark_theme;
                    theme::configure(ui.ctx(), self.controller.preferences.dark_theme);
                    self.controller.save_preferences();
                    ui.close();
                }
            });
            ui.menu_button("Settings", |ui| {
                if ui.button("Select Git executable…").clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .add_filter("Git executable", &["exe"])
                        .pick_file()
                    {
                        self.controller.set_git(Some(path));
                        self.controller.refresh();
                    }
                    ui.close();
                }
                if let Some(git) = &self.controller.executable {
                    ui.weak(format!("Git {}", git.version));
                }
            });
            if let Some(snapshot) = self.controller.snapshot.as_ref() {
                ui.separator();
                ui.strong(&snapshot.repo.display_name);
                ui.label(format!("/ {}", snapshot.head.label()));
            }
        });
    }

    fn repository_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = self.dialog.as_ref() else {
            return;
        };
        let is_clone = matches!(dialog, RepositoryDialog::Clone);
        let mut close = false;
        let mut submit = false;
        egui::Window::new(if is_clone {
            "Clone repository"
        } else {
            "Initialize repository"
        })
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            if is_clone {
                ui.label("Source URL or local path");
                ui.text_edit_singleline(&mut self.source);
            }
            ui.label("Destination folder");
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.destination);
                if ui.button("Browse…").clicked()
                    && let Some(path) = rfd::FileDialog::new().pick_folder()
                {
                    self.destination = path.display().to_string();
                }
            });
            if !is_clone {
                ui.label("Initial branch");
                ui.text_edit_singleline(&mut self.branch);
            }
            ui.horizontal(|ui| {
                if ui.button("Cancel").clicked() {
                    close = true;
                }
                if ui
                    .add_enabled(
                        !self.destination.trim().is_empty()
                            && (!is_clone || !self.source.trim().is_empty()),
                        egui::Button::new(if is_clone { "Clone" } else { "Initialize" }),
                    )
                    .clicked()
                {
                    submit = true;
                    close = true;
                }
            });
        });
        if submit {
            let path = self.destination.trim().into();
            self.controller.submit(if is_clone {
                Query::Clone {
                    source: self.source.clone(),
                    destination: path,
                }
            } else {
                Query::Init {
                    path,
                    branch: self.branch.clone(),
                }
            });
        }
        if close {
            self.dialog = None;
        }
    }
}

impl eframe::App for MainWindow {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.controller.poll();
        let focused = ui.ctx().input(|input| input.focused);
        if focused
            && !self.was_focused
            && self.controller.snapshot.is_some()
            && !self.controller.loading
        {
            self.controller.refresh();
        }
        self.was_focused = focused;
        self.menu(ui);
        ui.separator();
        match toolbar::show(ui, &mut self.controller) {
            Some(crate::app::actions::ActionId::Open) => {
                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                    self.controller.submit(Query::Open(path));
                }
            }
            Some(crate::app::actions::ActionId::Init) => {
                self.dialog = Some(RepositoryDialog::Init);
                self.destination.clear();
            }
            Some(crate::app::actions::ActionId::Clone) => {
                self.dialog = Some(RepositoryDialog::Clone);
                self.destination.clear();
                self.source.clear();
            }
            _ => {}
        }
        if self.controller.loading {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Updating repository…");
                if ui.button("Cancel operation").clicked() {
                    self.controller.cancel_current();
                }
            });
        }
        if let Some(snapshot) = self.controller.snapshot.clone()
            && snapshot.active_operation != crate::domain::repository::ActiveOperation::Idle
        {
            use crate::git::advanced::{AdvancedAction, RecoveryAction};
            ui.horizontal(|ui| {
                ui.colored_label(
                    egui::Color32::YELLOW,
                    format!("Git operation: {:?}", snapshot.active_operation),
                );
                for (label, action, enabled) in [
                    (
                        "Continue",
                        RecoveryAction::Continue,
                        snapshot.active_operation.can_continue(),
                    ),
                    (
                        "Skip",
                        RecoveryAction::Skip,
                        snapshot.active_operation.can_skip(),
                    ),
                    (
                        "Abort",
                        RecoveryAction::Abort,
                        snapshot.active_operation.can_abort(),
                    ),
                ] {
                    if ui
                        .add_enabled(
                            enabled && !self.controller.loading,
                            egui::Button::new(label),
                        )
                        .clicked()
                    {
                        self.controller.begin_advanced(AdvancedAction::Recover {
                            expected: snapshot.active_operation.clone(),
                            action,
                        });
                    }
                }
            });
        }
        if let Some(error) = &self.controller.error {
            ui.colored_label(egui::Color32::LIGHT_RED, error);
        }
        ui.separator();
        let history_visible = self.layout.find_tab(&ModuleId::Graph).is_some()
            || self.layout.find_tab(&ModuleId::CommitInfo).is_some();
        if history_visible && let Some(snapshot) = self.controller.snapshot.clone() {
            let changed = self.main_history.as_ref().is_none_or(|history| {
                history.snapshot.repo.id != snapshot.repo.id
                    || history.snapshot.head != snapshot.head
                    || history.snapshot.refs.len() != snapshot.refs.len()
                    || history
                        .snapshot
                        .refs
                        .iter()
                        .zip(&snapshot.refs)
                        .any(|(left, right)| {
                            left.full_name != right.full_name || left.oid != right.oid
                        })
            });
            if changed {
                self.main_history = Some(super::log::LogView::new(
                    snapshot,
                    None,
                    self.controller.selected_commit.clone(),
                    self.controller.history_runner(),
                    None,
                ));
                self.main_history_selection = self.controller.selected_commit.clone();
            }
            if self.main_history_selection != self.controller.selected_commit {
                self.main_history_selection = self.controller.selected_commit.clone();
                if let (Some(history), Some(oid)) =
                    (&mut self.main_history, &self.main_history_selection)
                {
                    history.select_commit(oid.clone());
                }
            }
        } else {
            self.main_history = None;
        }
        docking::show(
            ui,
            &mut self.layout,
            &mut self.controller,
            self.main_history.as_mut(),
        );
        if let Some(dialog) = self.controller.stash_dialog.as_mut() {
            use crate::git::stash::StashAction;
            let stashes = self
                .controller
                .snapshot
                .as_ref()
                .map(|s| s.stashes.clone())
                .unwrap_or_default();
            let mut confirm = false;
            let mut cancel = false;
            egui::Window::new("Stash")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    match &mut dialog.action {
                        StashAction::Save {
                            message,
                            include_untracked,
                        } => {
                            ui.label("Stash current changes");
                            ui.text_edit_singleline(message);
                            ui.checkbox(include_untracked, "Include untracked files");
                        }
                        StashAction::Apply { oid } => {
                            egui::ComboBox::from_label("Stash to apply")
                                .selected_text(oid.short())
                                .show_ui(ui, |ui| {
                                    for stash in &stashes {
                                        ui.selectable_value(
                                            oid,
                                            stash.oid.clone(),
                                            format!("{} {}", stash.selector, stash.subject),
                                        );
                                    }
                                });
                            ui.weak("The stash entry will remain saved");
                        }
                        StashAction::Drop { oid } => {
                            ui.label(format!("Permanently drop stash {}?", oid.short()));
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                        if ui.button("Confirm").clicked() {
                            confirm = true;
                        }
                    });
                });
            if cancel {
                self.controller.stash_dialog = None;
            }
            if confirm {
                self.controller.confirm_stash();
            }
        }
        if let Some(dialog) = self.controller.advanced_dialog.as_mut() {
            use crate::git::advanced::{AdvancedAction, ResetMode};
            let mut confirm = false;
            let mut cancel = false;
            let mut valid = true;
            egui::Window::new("Git operation")
                .collapsible(false)
                .default_width(420.0)
                .show(ui.ctx(), |ui| {
                    match &mut dialog.action {
                        AdvancedAction::Merge { target, ff_only } => {
                            ui.label("Merge a branch or commit into the checked-out branch");
                            ui.text_edit_singleline(target);
                            ui.checkbox(ff_only, "Fast-forward only");
                            valid = !target.trim().is_empty();
                        }
                        AdvancedAction::Rebase { target } => {
                            ui.label(
                                "Rebase current commits onto a branch or commit; rewrites history",
                            );
                            ui.text_edit_singleline(target);
                            valid = !target.trim().is_empty();
                        }
                        AdvancedAction::CherryPick { targets, mainline } => {
                            ui.label("Cherry-pick commits in order");
                            for target in targets.iter_mut() {
                                ui.text_edit_singleline(target);
                            }
                            if ui.button("Add commit").clicked() {
                                targets.push(String::new());
                            }
                            if targets.len() > 1 && ui.button("Remove last").clicked() {
                                targets.pop();
                            }
                            show_mainline(ui, mainline);
                            valid = targets.iter().all(|target| !target.trim().is_empty());
                        }
                        AdvancedAction::Revert { target, mainline } => {
                            ui.label("Create a new commit reverting this target");
                            ui.text_edit_singleline(target);
                            show_mainline(ui, mainline);
                            valid = !target.trim().is_empty();
                        }
                        AdvancedAction::Reset { target, mode } => {
                            ui.label("Reset current HEAD to branch or commit");
                            ui.text_edit_singleline(target);
                            ui.radio_value(mode, ResetMode::Soft, "Soft — keep index and worktree");
                            ui.radio_value(
                                mode,
                                ResetMode::Mixed,
                                "Mixed — reset index, keep worktree",
                            );
                            ui.radio_value(
                                mode,
                                ResetMode::Hard,
                                "Hard — reset index and worktree (changes lost)",
                            );
                            valid = !target.trim().is_empty();
                        }
                        AdvancedAction::Recover { expected, action } => {
                            ui.label(format!("{action:?} the current {expected:?} operation?"));
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                        if ui
                            .add_enabled(valid, egui::Button::new("Confirm"))
                            .clicked()
                        {
                            confirm = true;
                        }
                    });
                });
            if cancel {
                self.controller.advanced_dialog = None;
            }
            if confirm {
                self.controller.confirm_advanced();
            }
        }
        if let Some(dialog) = self.controller.ref_dialog.as_mut() {
            use crate::git::ref_operations::RefAction;
            let mut confirm = false;
            let mut cancel = false;
            let mut valid = true;
            egui::Window::new("Branch / tag operation")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    match &mut dialog.action {
                        RefAction::CreateBranch { name, start } => {
                            ui.label(format!("Create branch at {start}"));
                            ui.text_edit_singleline(name);
                            valid = !name.trim().is_empty();
                        }
                        RefAction::CreateTag { name, start } => {
                            ui.label(format!("Create tag at {start}"));
                            ui.text_edit_singleline(name);
                            valid = !name.trim().is_empty();
                        }
                        RefAction::TrackBranch { remote_ref, name } => {
                            ui.label(format!("Create tracking branch for {remote_ref}"));
                            ui.text_edit_singleline(name);
                            valid = !name.trim().is_empty();
                        }
                        RefAction::SwitchBranch { name } => {
                            ui.label("Switch to local branch");
                            ui.text_edit_singleline(name);
                            valid = !name.trim().is_empty();
                        }
                        RefAction::DeleteBranch { name } => {
                            ui.label("Delete local branch");
                            ui.text_edit_singleline(name);
                            valid = !name.trim().is_empty();
                        }
                        RefAction::DeleteTag { name } => {
                            ui.label("Delete local tag");
                            ui.text_edit_singleline(name);
                            valid = !name.trim().is_empty();
                        }
                        RefAction::CheckoutDetached { target } => {
                            ui.label(format!("Checkout {target} in detached HEAD state?"));
                        }
                        RefAction::DeleteRemoteRef { remote, full_ref } => {
                            ui.label(format!("Delete {full_ref} from remote {remote}?"));
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                        if ui
                            .add_enabled(valid, egui::Button::new("Confirm"))
                            .clicked()
                        {
                            confirm = true;
                        }
                    });
                });
            if cancel {
                self.controller.ref_dialog = None;
            }
            if confirm {
                self.controller.confirm_ref();
            }
        }
        if let Some(picker) = self.controller.file_picker.as_mut() {
            let mut cancel = false;
            let mut confirm = false;
            egui::Window::new(format!("Select files for {:?}", picker.action))
                .resizable(true)
                .default_width(400.0)
                .show(ui.ctx(), |ui| {
                    egui::ScrollArea::vertical()
                        .max_height(300.0)
                        .show(ui, |ui| {
                            for (entry, selected) in &mut picker.entries {
                                ui.checkbox(selected, entry.path.display().to_string());
                            }
                        });
                    ui.horizontal(|ui| {
                        if ui.button("Select all").clicked() {
                            for (_, selected) in &mut picker.entries {
                                *selected = true;
                            }
                        }
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                        if ui
                            .add_enabled(
                                picker.entries.iter().any(|(_, selected)| *selected),
                                egui::Button::new("Continue"),
                            )
                            .clicked()
                        {
                            confirm = true;
                        }
                    });
                });
            if cancel {
                self.controller.file_picker = None;
            }
            if confirm {
                self.controller.accept_file_picker();
            }
        }
        if let Some(prompt) = &self.controller.credential_prompt {
            let message = prompt.prompt.clone();
            let mut submit = false;
            let mut cancel = false;
            egui::Window::new("Git authentication")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    ui.label(message);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.controller.credential_input)
                            .password(true)
                            .hint_text("Credential"),
                    );
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                        if ui.button("Continue").clicked() {
                            submit = true;
                        }
                    });
                });
            if submit || cancel {
                self.controller.answer_credential(submit);
            }
        }
        if let Some(dialog) = self.controller.remote_dialog.as_mut() {
            use crate::app::controller::RemoteMode;
            use crate::domain::repository::PullStrategy;
            let remotes = self
                .controller
                .snapshot
                .as_ref()
                .map(|s| s.remotes.clone())
                .unwrap_or_default();
            let mut confirm = false;
            let mut cancel = false;
            egui::Window::new(match dialog.mode {
                RemoteMode::Pull => "Pull",
                RemoteMode::Fetch => "Fetch",
                RemoteMode::Push => "Push",
                RemoteMode::CommitAndPush => "Commit & Push",
            })
            .collapsible(false)
            .show(ui.ctx(), |ui| {
                egui::ComboBox::from_label("Remote")
                    .selected_text(&dialog.remote)
                    .show_ui(ui, |ui| {
                        for remote in &remotes {
                            ui.selectable_value(&mut dialog.remote, remote.clone(), remote);
                        }
                    });
                if dialog.mode != RemoteMode::Fetch {
                    ui.horizontal(|ui| {
                        ui.label("Remote branch");
                        ui.text_edit_singleline(&mut dialog.branch);
                    });
                }
                if dialog.mode == RemoteMode::Pull {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut dialog.strategy, PullStrategy::Merge, "Merge");
                        ui.radio_value(&mut dialog.strategy, PullStrategy::Rebase, "Rebase");
                    });
                }
                if matches!(dialog.mode, RemoteMode::Push | RemoteMode::CommitAndPush) {
                    ui.checkbox(&mut dialog.set_upstream, "Set upstream");
                }
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        cancel = true;
                    }
                    if ui
                        .add_enabled(
                            !dialog.remote.is_empty()
                                && (dialog.mode == RemoteMode::Fetch
                                    || !dialog.branch.trim().is_empty()),
                            egui::Button::new("Run"),
                        )
                        .clicked()
                    {
                        confirm = true;
                    }
                });
            });
            if cancel {
                self.controller.remote_dialog = None;
            }
            if confirm {
                self.controller.confirm_remote();
            }
        }
        if self.controller.pending_discard.is_some() {
            let mut confirm = false;
            let mut cancel = false;
            egui::Window::new("Discard local changes?")
                .collapsible(false)
                .show(ui.ctx(), |ui| {
                    match self.controller.pending_discard.as_ref().unwrap() {
                        crate::app::controller::PendingDiscard::Files {
                            entries, action, ..
                        } => {
                            ui.label(match action {
                                crate::git::file_operations::FileAction::DeleteUntracked => {
                                    "Permanently delete these untracked files:"
                                }
                                crate::git::file_operations::FileAction::DiscardAll => {
                                    "Restore both index and working tree from HEAD:"
                                }
                                _ => "Restore these tracked files from the index:",
                            });
                            for file in entries {
                                ui.monospace(file.path.display().to_string());
                            }
                        }
                        crate::app::controller::PendingDiscard::Hunk(intent) => {
                            ui.label("Discard only the selected working-tree hunk:");
                            ui.monospace(intent.key.path.display().to_string());
                        }
                    }
                    ui.horizontal(|ui| {
                        if ui.button("Cancel").clicked() {
                            cancel = true;
                        }
                        if ui.button("Discard changes").clicked() {
                            confirm = true;
                        }
                    });
                });
            if cancel {
                self.controller.pending_discard = None;
            }
            if confirm {
                self.controller.confirm_discard();
            }
        }
        self.repository_dialog(ui.ctx());
        toolbar::edit(ui.ctx(), &mut self.toolbar_draft, &mut self.controller);
        if self.conflict_closed.swap(false, Ordering::Relaxed) {
            self.controller.conflict_snapshot = None;
            self.controller.conflict_path = None;
            self.conflict_view = None;
            self.controller.refresh();
        }
        if self.conflict_changed.swap(false, Ordering::Relaxed) {
            self.controller.refresh();
        }
        if let (Some(snapshot), Some(path)) = (
            self.controller.conflict_snapshot.clone(),
            self.controller.conflict_path.clone(),
        ) {
            if self.conflict_view.is_none()
                || self.conflict_revision != self.controller.conflict_revision
            {
                self.conflict_revision = self.controller.conflict_revision;
                if let Some(runner) = self.controller.history_runner() {
                    self.conflict_view = Some(Arc::new(Mutex::new(
                        super::conflict::ConflictView::new(snapshot.clone(), path, runner),
                    )));
                }
            }
            if let Some(view) = self.conflict_view.clone() {
                let closed = self.conflict_closed.clone();
                let changed = self.conflict_changed.clone();
                ui.ctx().show_viewport_deferred(
                    egui::ViewportId::from_hash_of("codelore-conflict"),
                    egui::ViewportBuilder::default()
                        .with_title(format!(
                            "CodeLore — Resolve — {}",
                            snapshot.repo.display_name
                        ))
                        .with_inner_size([1120.0, 720.0]),
                    move |ctx, _| {
                        let close = ctx.input(|input| input.viewport().close_requested());
                        egui::CentralPanel::default().show(ctx, |ui| {
                            if let Ok(mut view) = view.lock() {
                                if close {
                                    if view.has_unsaved() {
                                        ui.ctx()
                                            .send_viewport_cmd(egui::ViewportCommand::CancelClose);
                                        view.close_requested = true;
                                    } else {
                                        closed.store(true, Ordering::Relaxed);
                                        ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                                    }
                                }
                                if view.close_requested {
                                    ui.horizontal(|ui| {
                                        ui.label("Unsaved conflict result. Close without saving?");
                                        if ui
                                            .add_enabled(
                                                !view.is_busy(),
                                                egui::Button::new("Discard draft and close"),
                                            )
                                            .clicked()
                                        {
                                            closed.store(true, Ordering::Relaxed);
                                            ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                                        }
                                        if ui.button("Keep editing").clicked() {
                                            view.close_requested = false;
                                        }
                                    });
                                }
                                view.show(ui);
                                if view.changed {
                                    view.changed = false;
                                    changed.store(true, Ordering::Relaxed);
                                    ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                                }
                            }
                        });
                    },
                );
            }
        }
        if self.log_closed.swap(false, Ordering::Relaxed) {
            self.controller.log_open = false;
        }
        if let Some(view) = &self.log_view
            && let Ok(view) = view.lock()
        {
            let current = ron::to_string(&view.layout).unwrap_or_default();
            if current != self.last_log_layout {
                self.last_log_layout = current;
                self.controller.preferences.log_layout = Some(view.layout.clone());
                self.controller.save_preferences();
            }
        }
        if self.controller.log_open
            && let Some(snapshot) = self.controller.log_snapshot.clone()
        {
            if self.log_view.is_none() || self.log_revision != self.controller.log_revision {
                self.log_revision = self.controller.log_revision;
                let mut log_view = super::log::LogView::new(
                    snapshot.clone(),
                    self.controller.preferences.log_layout.clone(),
                    self.controller.selected_commit.clone(),
                    self.controller.history_runner(),
                    self.controller.log_file_filter.clone(),
                );
                log_view.output = Some(self.controller.output.clone());
                self.log_view = Some(Arc::new(Mutex::new(log_view)));
            }
            let view = self.log_view.as_ref().unwrap().clone();
            let closed = self.log_closed.clone();
            ui.ctx().show_viewport_deferred(
                egui::ViewportId::from_hash_of("codelore-log"),
                egui::ViewportBuilder::default()
                    .with_title(format!("CodeLore — Log — {}", snapshot.repo.display_name))
                    .with_inner_size([900.0, 600.0]),
                move |ctx, _| {
                    if ctx.input(|input| input.viewport().close_requested()) {
                        closed.store(true, Ordering::Relaxed);
                        ctx.request_repaint_of(egui::ViewportId::ROOT);
                    }
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if let Ok(mut view) = view.lock() {
                            let prior = ron::to_string(&view.layout).unwrap_or_default();
                            view.show(ui);
                            if ron::to_string(&view.layout).unwrap_or_default() != prior {
                                ui.ctx().request_repaint_of(egui::ViewportId::ROOT);
                            }
                        }
                    });
                },
            );
        }
        let current = serde_json::to_string(&self.layout).unwrap_or_default();
        if current != self.last_layout {
            self.last_layout = current;
            self.controller.preferences.main_layout = Some(self.layout.clone());
            self.controller.save_preferences();
        }
        if self.first_frame {
            self.first_frame = false;
            if let Some(path) = std::env::var_os("CODELORE_STARTUP_MARKER") {
                let _ = std::fs::write(path, self.started.elapsed().as_millis().to_string());
            }
        }
        if let Some(delay) = self.controller.repaint_delay() {
            ui.ctx().request_repaint_after(delay);
        }
    }
}
