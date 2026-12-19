use crate::app::controller::Controller;
use eframe::egui::Ui;
use egui_extras::{Column, TableBuilder};

pub fn show(ui: &mut Ui, controller: &mut Controller) {
    let Some(snapshot) = controller.snapshot.clone() else {
        ui.weak("No repository selected");
        return;
    };
    ui.label(format!("History · {}", snapshot.head.label()));
    TableBuilder::new(ui)
        .striped(true)
        .resizable(true)
        .column(Column::initial(78.0))
        .column(Column::remainder().clip(true))
        .column(Column::initial(105.0).clip(true))
        .column(Column::initial(100.0).clip(true))
        .header(24.0, |mut header| {
            for title in ["Hash", "Message", "Author", "Date"] {
                header.col(|ui| {
                    ui.strong(title);
                });
            }
        })
        .body(|body| {
            body.rows(24.0, snapshot.journal.len(), |mut row| {
                let commit = &snapshot.journal[row.index()];
                let selected = controller.selected_commit.as_ref() == Some(&commit.oid);
                row.set_selected(selected);
                row.col(|ui| {
                    if ui.selectable_label(selected, commit.oid.short()).clicked() {
                        controller.selected_commit = Some(commit.oid.clone());
                    }
                });
                row.col(|ui| {
                    let response = ui.selectable_label(selected, &commit.subject);
                    if response.clicked() {
                        controller.selected_commit = Some(commit.oid.clone());
                    }
                    if response.double_clicked() {
                        controller.log_open = true;
                        controller.log_snapshot = Some(snapshot.clone());
                        controller.log_file_filter = None;
                        controller.log_revision += 1;
                    }
                });
                row.col(|ui| {
                    ui.label(&commit.author);
                });
                row.col(|ui| {
                    ui.label(commit.date.get(..10).unwrap_or(&commit.date));
                });
            })
        });
}
