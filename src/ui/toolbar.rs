use crate::{
    app::{actions::ActionId, controller::Controller},
    git::file_operations::FileAction,
    persistence::model::ToolbarItem,
};
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, controller: &mut Controller) -> Option<ActionId> {
    let mut application_action = None;
    ui.horizontal(|ui| {
        for item in controller.preferences.toolbar_layout.clone() {
            let ToolbarItem::Action(action) = item else {
                ui.separator();
                continue;
            };
            let has_remote = !controller.loading
                && controller
                    .snapshot
                    .as_ref()
                    .is_some_and(|s| !s.remotes.is_empty());
            let ready = !controller.loading && controller.snapshot.is_some();
            if let Some(intent) = action.advanced() {
                if ui
                    .add_enabled(ready, egui::Button::new(action.label()))
                    .clicked()
                {
                    controller.begin_advanced(intent);
                }
                continue;
            }
            if let Some(intent) = action.reference() {
                if ui
                    .add_enabled(ready, egui::Button::new(action.label()))
                    .clicked()
                {
                    controller.begin_ref(intent);
                }
                continue;
            }
            match action {
                ActionId::Open | ActionId::Init | ActionId::Clone => {
                    if ui.button(action.label()).clicked() {
                        application_action = Some(action);
                    }
                    continue;
                }
                ActionId::Continue | ActionId::Skip | ActionId::Abort => {
                    use crate::git::advanced::{AdvancedAction, RecoveryAction};
                    let state = controller
                        .snapshot
                        .as_ref()
                        .map(|snapshot| snapshot.active_operation.clone());
                    let recovery = match action {
                        ActionId::Continue => RecoveryAction::Continue,
                        ActionId::Skip => RecoveryAction::Skip,
                        _ => RecoveryAction::Abort,
                    };
                    let enabled = ready
                        && state.as_ref().is_some_and(|state| match recovery {
                            RecoveryAction::Continue => state.can_continue(),
                            RecoveryAction::Skip => state.can_skip(),
                            RecoveryAction::Abort => state.can_abort(),
                        });
                    if ui
                        .add_enabled(enabled, egui::Button::new(action.label()))
                        .clicked()
                        && let Some(expected) = state
                    {
                        controller.begin_advanced(AdvancedAction::Recover {
                            expected,
                            action: recovery,
                        });
                    }
                    continue;
                }
                ActionId::Refresh => {
                    if ui.button(action.label()).clicked() {
                        controller.refresh();
                    }
                    continue;
                }
                ActionId::Log => {
                    if ui
                        .add_enabled(
                            controller.snapshot.is_some(),
                            egui::Button::new(action.label()),
                        )
                        .clicked()
                    {
                        controller.log_snapshot = controller.snapshot.clone();
                        controller.log_file_filter = None;
                        controller.log_open = true;
                        controller.log_revision += 1;
                    }
                    continue;
                }
                ActionId::Fetch | ActionId::FetchAll | ActionId::CommitAndPush => {
                    let enabled = has_remote
                        && (action != ActionId::CommitAndPush || controller.can_commit());
                    if ui
                        .add_enabled(enabled, egui::Button::new(action.label()))
                        .clicked()
                    {
                        match action {
                            ActionId::Fetch => {
                                controller.begin_remote(crate::app::controller::RemoteMode::Fetch)
                            }
                            ActionId::FetchAll => controller.fetch_all(),
                            _ => controller
                                .begin_remote(crate::app::controller::RemoteMode::CommitAndPush),
                        }
                    }
                    continue;
                }
                _ => {}
            }
            if action == ActionId::Pull {
                let enabled = !controller.loading
                    && controller
                        .snapshot
                        .as_ref()
                        .is_some_and(|s| !s.remotes.is_empty());
                if ui.add_enabled(enabled, egui::Button::new("Pull")).clicked() {
                    controller.begin_remote(crate::app::controller::RemoteMode::Pull);
                }
                ui.menu_button("▾", |ui| {
                    if ui
                        .add_enabled(enabled, egui::Button::new("Fetch"))
                        .clicked()
                    {
                        controller.begin_remote(crate::app::controller::RemoteMode::Fetch);
                        ui.close();
                    }
                    if ui
                        .add_enabled(enabled, egui::Button::new("Fetch All"))
                        .clicked()
                    {
                        controller.fetch_all();
                        ui.close();
                    }
                });
                continue;
            }
            if action == ActionId::Push {
                if ui
                    .add_enabled(
                        !controller.loading
                            && controller
                                .snapshot
                                .as_ref()
                                .is_some_and(|s| !s.remotes.is_empty()),
                        egui::Button::new("Push"),
                    )
                    .clicked()
                {
                    controller.begin_remote(crate::app::controller::RemoteMode::Push);
                }
                continue;
            }
            if action == ActionId::Commit {
                if ui
                    .add_enabled(controller.can_commit(), egui::Button::new("Commit"))
                    .clicked()
                {
                    controller.commit();
                }
                continue;
            }
            if action == ActionId::SaveStash {
                if ui
                    .add_enabled(
                        !controller.loading
                            && controller
                                .snapshot
                                .as_ref()
                                .is_some_and(|s| !s.files.is_empty()),
                        egui::Button::new("Save Stash"),
                    )
                    .clicked()
                {
                    controller.begin_stash(crate::git::stash::StashAction::Save {
                        message: String::new(),
                        include_untracked: false,
                    });
                }
                continue;
            }
            if action == ActionId::ApplyStash {
                let first = controller
                    .snapshot
                    .as_ref()
                    .and_then(|s| s.stashes.first().map(|stash| stash.oid.clone()));
                if ui
                    .add_enabled(
                        !controller.loading && first.is_some(),
                        egui::Button::new("Apply Stash"),
                    )
                    .clicked()
                    && let Some(oid) = first
                {
                    controller.begin_stash(crate::git::stash::StashAction::Apply { oid });
                }
                continue;
            }
            let file_action = match action {
                ActionId::Stage => Some(FileAction::Stage),
                ActionId::Unstage => Some(FileAction::Unstage),
                ActionId::Discard => Some(FileAction::Discard),
                _ => None,
            };
            let enabled = file_action
                .is_some_and(|a| !controller.loading && !controller.eligible_files(a).is_empty());
            if ui
                .add_enabled(enabled, egui::Button::new(action.label()))
                .clicked()
                && let Some(kind) = file_action
            {
                controller.file_action(kind);
            }
        }
    });
    application_action
}

pub fn edit(
    ctx: &egui::Context,
    draft: &mut Option<Vec<ToolbarItem>>,
    controller: &mut Controller,
) {
    let Some(items) = draft.as_mut() else {
        return;
    };
    let mut open = true;
    let mut save = false;
    let mut cancel = false;
    egui::Window::new("Customize toolbar").open(&mut open).show(ctx, |ui| {
        let mut movement = None;
        let mut remove = None;
        let len = items.len();
        egui::ScrollArea::vertical().max_height(400.0).show(ui, |ui| {
            for (index, item) in items.iter().enumerate() {
                ui.push_id(index, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(match item { ToolbarItem::Action(action) => action.label(), ToolbarItem::Separator(_) => "Separator" });
                        if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() { movement = Some((index, index - 1)); }
                        if ui.add_enabled(index + 1 < len, egui::Button::new("↓")).clicked() { movement = Some((index, index + 1)); }
                        if ui.button("Remove").clicked() { remove = Some(index); }
                    });
                });
            }
        });
        if let Some((from,to)) = movement { items.swap(from,to); }
        if let Some(index) = remove { items.remove(index); }
        ui.horizontal(|ui| {
            ui.menu_button("Add action", |ui| {
                for &action in ActionId::ALL {
                    let exists = items.iter().any(|item| matches!(item, ToolbarItem::Action(existing) if *existing == action));
                    if ui.add_enabled(!exists, egui::Button::new(action.label())).clicked() { items.push(ToolbarItem::Action(action)); ui.close(); }
                }
            });
            if ui.button("Add separator").clicked() {
                let id = items.iter().filter_map(|item| match item { ToolbarItem::Separator(id) => Some(*id), _ => None }).max().unwrap_or(0).saturating_add(1);
                items.push(ToolbarItem::Separator(id));
            }
        });
        ui.separator();
        ui.horizontal(|ui| {
            if ui.button("Reset").clicked() { *items = crate::persistence::model::default_toolbar(); }
            if ui.button("Save").clicked() { save = true; }
            if ui.button("Cancel").clicked() { cancel = true; }
        });
    });
    if save {
        controller.preferences.toolbar_layout = items.clone();
        controller.save_preferences();
    }
    if save || cancel || !open {
        *draft = None;
    }
}
