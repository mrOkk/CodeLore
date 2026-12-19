use crate::{
    app::{controller::Controller, files_view::column_text},
    domain::files::{FileColumn, FileGroup},
    git::file_operations::FileAction,
};
use eframe::egui::{self, Ui};
use egui_extras::{Column, TableBuilder};

pub fn show(ui: &mut Ui, controller: &mut Controller) {
    if controller.snapshot.is_none() {
        ui.label(if controller.loading {
            "Loading files…"
        } else {
            "No repository selected"
        });
        return;
    }
    let mut preferences_changed = false;
    ui.horizontal(|ui| {
        ui.add(
            egui::TextEdit::singleline(&mut controller.file_search)
                .hint_text("Filter by name")
                .desired_width(120.0),
        );
        preferences_changed |= ui
            .checkbox(
                &mut controller.preferences.main_table.grouping_enabled,
                "Split",
            )
            .changed();
        ui.menu_button("Columns", |ui| {
            let columns = &mut controller.preferences.main_table.columns;
            let len = columns.len();
            let mut movement = None;
            for (index, column) in columns.iter_mut().enumerate() {
                ui.push_id(column.id, |ui| {
                    ui.horizontal(|ui| {
                        preferences_changed |= ui
                            .checkbox(&mut column.visible, column.id.label())
                            .changed();
                        if ui.add_enabled(index > 0, egui::Button::new("↑")).clicked() {
                            movement = Some((index, index - 1));
                        }
                        if ui
                            .add_enabled(index + 1 < len, egui::Button::new("↓"))
                            .clicked()
                        {
                            movement = Some((index, index + 1));
                        }
                    });
                });
            }
            if let Some((from, to)) = movement {
                columns.swap(from, to);
                preferences_changed = true;
            }
        });
    });
    if preferences_changed {
        controller.preferences.main_table.validate();
        controller.save_preferences();
    }
    let Some(rows) = controller.file_rows() else {
        return;
    };
    ui.horizontal(|ui| {
        ui.label(format!("{} rows", rows.rows.len()));
        ui.separator();
        ui.weak(format!("{} hidden", rows.hidden_count));
    });
    ui.separator();
    let columns = controller
        .preferences
        .main_table
        .columns
        .iter()
        .filter(|c| c.visible)
        .cloned()
        .collect::<Vec<_>>();
    let mut selected = None;
    let mut action = None;
    let mut clicked_column = None;
    let mut history_path = None;
    let mut conflict_path = None;
    let mut widths = Vec::new();
    let column_ids = columns.iter().map(|column| column.id).collect::<Vec<_>>();
    let mut table = TableBuilder::new(ui)
        .id_salt(("main-files", column_ids))
        .striped(true)
        .resizable(true);
    for column in &columns {
        table = table.column(Column::initial(column.width).clip(true));
    }
    table
        .header(24.0, |mut header| {
            for column in &columns {
                header.col(|ui| {
                    let sort = &controller.preferences.main_table;
                    let label = format!(
                        "{}{}",
                        column.id.label(),
                        if sort.sort == column.id {
                            if sort.ascending { " ↑" } else { " ↓" }
                        } else {
                            ""
                        }
                    );
                    if ui.button(label).clicked() {
                        clicked_column = Some(column.id);
                    }
                });
            }
        })
        .body(|body| {
            widths.extend_from_slice(body.widths());
            body.rows(24.0, rows.rows.len(), |mut row| {
                let file = &rows.rows[row.index()];
                let active = controller.selected_rows.contains(&file.id);
                let group_start =
                    row.index() > 0 && rows.rows[row.index() - 1].id.group != file.id.group;
                row.set_selected(active);
                for (index, column) in columns.iter().enumerate() {
                    row.col(|ui| {
                        if group_start {
                            let rect = ui.max_rect();
                            ui.painter().line_segment(
                                [rect.left_top(), rect.right_top()],
                                ui.visuals().widgets.noninteractive.fg_stroke,
                            );
                        }
                        let mut text = column_text(&file.file, column.id);
                        if column.id == FileColumn::Stage && file.id.group != FileGroup::Combined {
                            text = match file.id.group {
                                FileGroup::Staged => "Staged",
                                FileGroup::Unstaged => "Unstaged",
                                FileGroup::Clean => "Clean",
                                _ => &text,
                            }
                            .to_owned();
                        }
                        if index == 0 {
                            let response = ui
                                .selectable_label(active, text)
                                .on_hover_text(file.file.path.display().to_string());
                            if response.clicked() {
                                selected = Some((
                                    file.id.clone(),
                                    ui.input(|i| i.modifiers.ctrl || i.modifiers.shift),
                                ));
                            }
                            response.context_menu(|ui| {
                                if file.file.index == crate::domain::files::FileState::Conflict
                                    && ui.button("Resolve conflict…").clicked()
                                {
                                    conflict_path = Some(file.file.path.clone());
                                    ui.close();
                                }
                                if ui.button("File history…").clicked() {
                                    history_path = Some(file.file.path.clone());
                                    ui.close();
                                }
                                for (name, kind) in [
                                    ("Stage", FileAction::Stage),
                                    ("Unstage", FileAction::Unstage),
                                    ("Discard worktree changes…", FileAction::Discard),
                                    ("Delete untracked file…", FileAction::DeleteUntracked),
                                    (
                                        "Discard staged and working changes…",
                                        FileAction::DiscardAll,
                                    ),
                                ] {
                                    if ui.button(name).clicked() {
                                        selected = Some((file.id.clone(), false));
                                        action = Some(kind);
                                        ui.close();
                                    }
                                }
                            });
                        } else {
                            ui.label(text);
                        }
                    });
                }
            })
        });
    let mut width_changed = false;
    for (column, width) in columns.iter().zip(widths) {
        if let Some(pref) = controller
            .preferences
            .main_table
            .columns
            .iter_mut()
            .find(|pref| pref.id == column.id)
            && width.is_finite()
            && (pref.width - width).abs() > 1.0
        {
            pref.width = width.clamp(40.0, 800.0);
            width_changed = true;
        }
    }
    if width_changed {
        controller.save_preferences();
    }
    if let Some(column) = clicked_column {
        let pref = &mut controller.preferences.main_table;
        if pref.sort == column {
            pref.ascending = !pref.ascending;
        } else {
            pref.sort = column;
            pref.ascending = true;
        }
        controller.save_preferences();
    }
    if let Some((id, multi)) = selected {
        controller.select_file_row(id, multi);
    }
    if let Some(action) = action {
        controller.file_action(action);
    }
    if let Some(path) = history_path {
        controller.log_file_filter = Some(path);
        controller.log_snapshot = controller.snapshot.clone();
        controller.log_open = true;
        controller.log_revision += 1;
    }
    if let Some(path) = conflict_path {
        controller.open_conflict(path);
    }
    if rows.rows.is_empty() {
        ui.weak(if controller.file_search.is_empty() {
            "Working tree is clean"
        } else {
            "No matching files"
        });
    }
}
